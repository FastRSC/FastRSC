//! The admin API against Java's: the requests of tests/vectors/admin_api.script, whose replies Java's `AdminApi` gave
//! are frozen in tests/vectors/admin_api.pairs (tests/parity/AdminApiProof.java recorded them), sent to the Rust one on
//! a database seeded alike, each reply's status, Content-Type and body compared byte for byte; and the statements
//! each sends the database, Java's on the server's jar run live beside the Rust one's, compared in order.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod parity_kit;

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use common::Postgres;
use fastrsc_admin::accounts::{self, Accounts, RealmRules};
use fastrsc_admin::admin_api::{AdminApi, Settings};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::Conn;
use fastrsc_server::fault::Fault;

const SECRET: &str = "0123456789abcdef0123456789abcdef-test";
const NOW: i64 = 1_794_618_000_000;
const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/admin_api.script");
const FROZEN: &str = include_str!("vectors/admin_api.pairs");

/// One Postgres and one API at a time: the statements' order across the pool's connections is compared.
static ALONE: Mutex<()> = Mutex::new(());

/// A scenario's deployment, accounts and API, as AdminApiProof.java opens them.
struct Scenario {
    deployment: Deployment,
    api: AdminApi,
    scratch: PathBuf,
    config: Config,
}

/// What runs the script: the Postgres, the clock the accounts read, the scenario open, and the API's policy: every
/// user's logins or staff's alone, and operator sessions on or off (the script's words).
struct Replay<'p> {
    pg: &'p Postgres,
    clock: Arc<AtomicI64>,
    scenario: Option<Scenario>,
    number: u32,
    players: bool,
    operator_sessions: bool,
}

/// The request after a script's `> METHOD target` line.
struct Request {
    method: String,
    target: String,
    headers: Vec<String>,
    auth: Option<String>,
    body: Option<Vec<u8>>,
}

impl Replay<'_> {
    fn run(&mut self, script: &str) -> String {
        let mut w = String::new();
        let mut pending: Option<Request> = None;
        for (at, line) in script.lines().enumerate() {
            if let Some(r) = pending.as_mut() {
                let rest = line.get(2..).unwrap_or("");
                let taken = if line.starts_with("H ") {
                    r.headers.push(rest.to_string());
                    true
                } else if line.starts_with("B ") {
                    r.body = Some(bytes(rest));
                    true
                } else if line.starts_with("Z ") {
                    r.body = Some(vec![0; rest.parse().expect("a byte count")]);
                    true
                } else if line.starts_with("A ") {
                    r.auth = if rest == "-" { None } else { Some(unescape(rest)) };
                    true
                } else {
                    false
                };
                if taken {
                    w.push_str(line);
                    w.push('\n');
                    continue;
                }
                let r = pending.take().expect("a request");
                self.answer(&r, &mut w);
            }
            if line.starts_with("= ") || line.starts_with("< ") {
                continue;
            }
            w.push_str(line);
            w.push('\n');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match word {
                "scenario" => {
                    self.close();
                    self.number += 1;
                    self.open();
                }
                "players" => {
                    self.players = rest == "true";
                    self.restart();
                }
                "operator-sessions" => {
                    self.operator_sessions = rest == "true";
                    self.restart();
                }
                "clock" => self.clock.store(rest.parse().expect("a clock"), Ordering::SeqCst),
                "sql" => self.sql(rest),
                ">" => {
                    let (method, target) = rest.split_once(' ').expect("a method and a target");
                    pending = Some(Request {
                        method: method.to_string(),
                        target: target.to_string(),
                        headers: Vec::new(),
                        auth: Some(format!("Bearer {SECRET}")),
                        body: None,
                    });
                }
                "R" => {
                    let got = self.raw(&bytes(rest));
                    answer(&got, &mut w);
                }
                _ => panic!("script line {}: not a script line: {line}", at + 1),
            }
        }
        if let Some(r) = pending.take() {
            self.answer(&r, &mut w);
        }
        self.close();
        w
    }

    fn open(&mut self) {
        let name = format!("adm_{}", self.number);
        let mut c = Conn::connect(&self.pg.target("postgres", "admin api proof setup")).expect("the server");
        c.set_auto_commit(true).expect("auto-commit");
        c.update(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"), &[]).expect("dropped");
        c.update(&format!("CREATE DATABASE {name}"), &[]).expect("made");
        let config = Config::of(&self.pg.host(), &name, "postgres", None, "admin api proof")
            .with_pool(4)
            .with_timeouts(Duration::from_secs(2), Duration::from_secs(10));
        let db = Database::open_with(config.clone(), &fastrsc_backbone::migrations::all(), &mut |_| {})
            .expect("the database opens");
        let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
        let deployment = Deployment::new(db, bus, Duration::from_secs(30), Duration::from_secs(600));
        deployment.define_realm("radium").expect("radium");
        deployment.define_realm("kimchi").expect("kimchi");
        let scratch = std::env::temp_dir().join(format!("admin-api-proof-{}-{}", std::process::id(), self.number));
        std::fs::create_dir_all(&scratch).expect("the scratch folder");
        self.clock.store(NOW, Ordering::SeqCst);
        self.players = false;
        self.operator_sessions = false;
        let api = self.start(&deployment, &scratch);
        self.scenario = Some(Scenario { deployment, api, scratch, config });
    }

    fn start(&self, deployment: &Deployment, scratch: &Path) -> AdminApi {
        let clock = self.clock.clone();
        let accounts = Accounts::new(
            deployment.clone(),
            vec![("radium".to_string(), RealmRules::DEFAULT), ("kimchi".to_string(), RealmRules::DEFAULT)],
            Box::new(|_| Err(accounts::Error::Thrown(Fault::illegal_state("no importer in this proof")))),
            Arc::new(|_| None),
            scratch.to_path_buf(),
            Arc::new(move || clock.load(Ordering::SeqCst)),
        );
        let mut settings = Settings::with_player_logins(
            SocketAddr::from(([127, 0, 0, 1], 0)),
            SECRET.as_bytes().to_vec(),
            1 << 20,
            scratch.to_path_buf(),
            self.players,
        );
        settings.map = settings.map.with_operator_sessions(self.operator_sessions);
        AdminApi::start(accounts, &settings, Arc::new(|line: &str| eprintln!("api: {line}"))).expect("the API starts")
    }

    fn restart(&mut self) {
        let mut s = self.scenario.take().expect("a scenario");
        s.api.close();
        s.api = self.start(&s.deployment, &s.scratch);
        self.scenario = Some(s);
    }

    fn close(&mut self) {
        if let Some(mut s) = self.scenario.take() {
            s.api.close();
            s.deployment.close();
            let _ = std::fs::remove_dir_all(&s.scratch);
        }
    }

    fn sql(&self, statement: &str) {
        let s = self.scenario.as_ref().expect("a scenario");
        let mut c =
            Conn::connect(&self.pg.target(&s.config.database, "admin api proof sql")).expect("the scenario's database");
        c.set_auto_commit(true).expect("auto-commit");
        c.update(statement, &[]).expect("the script's statement runs");
    }

    fn port(&self) -> u16 {
        self.scenario.as_ref().expect("a scenario").api.address().port()
    }

    fn answer(&self, r: &Request, w: &mut String) {
        let mut h = format!("{} {} HTTP/1.1\r\n", r.method, r.target);
        h.push_str(&format!("Host: 127.0.0.1:{}\r\n", self.port()));
        if let Some(auth) = &r.auth {
            h.push_str(&format!("Authorization: {auth}\r\n"));
        }
        for x in &r.headers {
            h.push_str(x);
            h.push_str("\r\n");
        }
        if let Some(body) = &r.body {
            h.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        h.push_str("Connection: close\r\n\r\n");
        let mut request = h.into_bytes();
        if let Some(body) = &r.body {
            request.extend_from_slice(body);
        }
        answer(&self.raw(&request), w);
    }

    /// The request's bytes sent, the reply read to the connection's end; written while it is read, the server may
    /// answer early.
    fn raw(&self, request: &[u8]) -> Vec<u8> {
        let mut s = TcpStream::connect(("127.0.0.1", self.port())).expect("the API answers");
        s.set_read_timeout(Some(Duration::from_secs(20))).expect("a timeout");
        let mut o = s.try_clone().expect("the socket's writer");
        let request = request.to_vec();
        let writer = std::thread::spawn(move || {
            // The server may answer and close first.
            let _ = o.write_all(&request);
            let _ = o.flush();
        });
        let mut got = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match s.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => got.extend_from_slice(&buf[..n]),
                // A reset after the answer.
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => break,
                Err(e) => panic!("the reply did not read: {e}"),
            }
        }
        writer.join().expect("the writer");
        let _ = s.shutdown(Shutdown::Both);
        got
    }
}

/// Each reply's status, its Content-Type and its body by its length, the interim 100s passed over.
fn answer(reply: &[u8], w: &mut String) {
    // ISO-8859-1: a character a byte.
    let mut text: Vec<char> = reply.iter().map(|&b| b as char).collect();
    if text.is_empty() {
        w.push_str("= none\n");
    }
    while !text.is_empty() {
        let joined: String = text.iter().collect();
        let Some(end_bytes) = joined.find("\r\n\r\n") else {
            w.push_str(&format!("= cut {}\n", escape(&joined)));
            return;
        };
        let end = joined[..end_bytes].chars().count();
        let head_text: String = text[..end].iter().collect();
        let head: Vec<&str> = head_text.split("\r\n").collect();
        let status = head[0].split(' ').nth(1).expect("a status").to_string();
        let mut kind = "-".to_string();
        let mut length = 0usize;
        for line in &head[1..] {
            let colon = line.find(':').expect("a header's colon");
            let name = &line[..colon];
            let value = fastrsc_java::string::strip(&line[colon + 1..]);
            if name.eq_ignore_ascii_case("Content-Type") {
                kind = value.to_string();
            } else if name.eq_ignore_ascii_case("Content-Length") {
                length = value.parse().expect("a length");
            }
        }
        let rest = &text[end + 4..];
        let take = length.min(rest.len());
        let body: Vec<u8> = rest[..take].iter().map(|&c| c as u8).collect();
        text = rest[take..].to_vec();
        if status == "100" {
            continue;
        }
        w.push_str(&format!("= {status} {kind}\n"));
        w.push_str(&format!("< {}\n", escape(&fastrsc_java::string::decode_utf8(&body))));
    }
}

/// `s` on one line: backslash, CR, LF and the other controls escaped as `\\`, `\r`, `\n`, `\xHH`.
fn escape(s: &str) -> String {
    let mut b = String::new();
    for c in s.chars() {
        match c {
            '\\' => b.push_str("\\\\"),
            '\r' => b.push_str("\\r"),
            '\n' => b.push_str("\\n"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => b.push_str(&format!("\\x{:02x}", c as u32)),
            c => b.push(c),
        }
    }
    b
}

/// A script line's bytes: its text in UTF-8, each `\xHH` the byte itself.
fn bytes(s: &str) -> Vec<u8> {
    let mut b = Vec::new();
    let mut run = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && chars.get(i + 1) == Some(&'x') {
            b.extend_from_slice(unescape(&run).as_bytes());
            run.clear();
            let hex: String = chars[i + 2..i + 4].iter().collect();
            b.push(u8::from_str_radix(&hex, 16).expect("hex"));
            i += 4;
        } else if chars[i] == '\\' {
            run.push(chars[i]);
            run.push(chars[i + 1]);
            i += 2;
        } else {
            run.push(chars[i]);
            i += 1;
        }
    }
    b.extend_from_slice(unescape(&run).as_bytes());
    b
}

fn unescape(s: &str) -> String {
    let mut b = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if c != '\\' {
            b.push(c);
            continue;
        }
        let e = chars[i];
        i += 1;
        match e {
            '\\' => b.push('\\'),
            'r' => b.push('\r'),
            'n' => b.push('\n'),
            't' => b.push('\t'),
            'x' => {
                let hex: String = chars[i..i + 2].iter().collect();
                b.push(char::from_u32(u32::from_str_radix(&hex, 16).expect("hex")).expect("a character"));
                i += 2;
            }
            _ => panic!("escape \\{e}"),
        }
    }
    b
}

/// The text by scenario: its header, then each scenario's lines.
fn by_scenario(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for line in text.lines() {
        if line.starts_with("scenario ") {
            out.push(String::new());
        }
        let last = out.last_mut().expect("a part");
        last.push_str(line);
        last.push('\n');
    }
    out
}

/// `got` against the frozen replies, scenario by scenario, the first that differs shown line by line.
fn same_replies(who: &str, got: &str, frozen: &str) {
    let (got, frozen) = (by_scenario(got), by_scenario(frozen));
    for (g, f) in got.iter().zip(&frozen) {
        if g != f {
            let first = g.lines().zip(f.lines()).position(|(a, b)| a != b).unwrap_or(0);
            let context: Vec<String> = f
                .lines()
                .zip(g.lines())
                .skip(first.saturating_sub(3))
                .take(8)
                .map(|(want, have)| format!("  frozen: {want}\n  {who}: {have}"))
                .collect();
            panic!(
                "{} differs from the frozen replies at its line {}:\n{}",
                f.lines().next().unwrap_or(""),
                first + 1,
                context.join("\n")
            );
        }
    }
    assert_eq!(got.len(), frozen.len(), "as many scenarios as the frozen replies");
}

fn replay(pg: &Postgres) -> String {
    let script = std::fs::read_to_string(SCRIPT).expect("the script");
    let mut r = Replay {
        pg,
        clock: Arc::new(AtomicI64::new(NOW)),
        scenario: None,
        number: 0,
        players: false,
        operator_sessions: false,
    };
    r.run(&script)
}

#[test]
fn the_api_answers_as_javas() {
    let Some(bin) = common::pg_bin() else {
        return;
    };
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let pg = Postgres::start(&bin);
    let got = replay(&pg);
    same_replies("rust", &got, FROZEN);
    assert_eq!(got, FROZEN);
}

/// A request's status and body, as [`answer`] writes them.
fn call(r: &Replay<'_>, method: &str, target: &str, body: Option<&str>) -> (String, String) {
    let request = Request {
        method: method.to_string(),
        target: target.to_string(),
        headers: Vec::new(),
        auth: Some(format!("Bearer {SECRET}")),
        body: body.map(|b| b.as_bytes().to_vec()),
    };
    let mut w = String::new();
    r.answer(&request, &mut w);
    let mut lines = w.lines();
    let status = lines.next().and_then(|l| l.strip_prefix("= ")).expect("a status").to_string();
    let reply = lines.next().and_then(|l| l.strip_prefix("< ")).expect("a body").to_string();
    (status, reply)
}

/// An operator session minted through the API, which the frozen replies cannot hold (its id and token are random):
/// 201 with the session, its token, until when and its user's name, in that order; its token resolves to the user's
/// session, the operator's; and the operator's DELETE ends it.
#[test]
fn an_operator_session_is_minted_and_ended_through_the_api() {
    let Some(bin) = common::pg_bin() else {
        return;
    };
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let pg = Postgres::start(&bin);
    let mut r = Replay {
        pg: &pg,
        clock: Arc::new(AtomicI64::new(NOW)),
        scenario: None,
        number: 1,
        players: false,
        operator_sessions: false,
    };
    r.open();
    r.players = true;
    r.operator_sessions = true;
    r.restart();
    let (status, body) = call(&r, "POST", "/v1/users", Some("{\"label\":\"Claude test\"}"));
    assert_eq!("201 application/json", status, "{body}");
    assert!(body.contains("\"test\":true"), "a test login: {body}");
    let (status, body) =
        call(&r, "POST", "/v1/users/label:Claude%20test/sessions", Some("{\"label\":\"Claude\",\"hours\":2}"));
    assert_eq!("201 application/json", status, "{body}");
    let keys: Vec<usize> = ["\"session\":", "\"token\":", "\"expiresAt\":", "\"username\":"]
        .iter()
        .map(|k| body.find(k).unwrap_or_else(|| panic!("{k} in {body}")))
        .collect();
    assert!(keys.windows(2).all(|w| w[0] < w[1]), "the answer's keys in order: {body}");
    let minted = fastrsc_admin::json::read(&body).expect("JSON");
    let session = minted.get("session").and_then(|v| v.as_str()).expect("the session").to_string();
    let token = minted.get("token").and_then(|v| v.as_str()).expect("the token").to_string();
    assert_eq!(32, session.len());
    assert_eq!(Some(NOW + 2 * 3_600_000), minted.get("expiresAt").and_then(|v| v.as_long()));
    assert_eq!(Some("Claude test"), minted.get("username").and_then(|v| v.as_str()));
    let resolve = format!("{{\"token\":\"{token}\"}}");
    let (status, body) = call(&r, "POST", "/v1/map-sessions/resolve", Some(&resolve));
    assert_eq!("200 application/json", status, "{body}");
    assert!(body.contains(&format!("\"session\":\"{session}\"")), "the token resolves to it: {body}");
    let end = format!("/v1/users/%231/sessions/{session}");
    assert_eq!("204 -", call(&r, "DELETE", &end, None).0, "the operator ends it");
    assert_eq!("404 application/json", call(&r, "POST", "/v1/map-sessions/resolve", Some(&resolve)).0, "ended");
    r.close();
}

// ---- the statements ----

/// A statement the server logged: the database, the connection's application name, the text, and its parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Statement {
    database: String,
    application: String,
    text: String,
    parameters: Vec<String>,
}

/// `Parameters: $1 = 'a', $2 = NULL` as each parameter's text: a boolean in one form, whichever format carried it.
fn parameters(detail: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = detail;
    while let Some(at) = rest.find(" = ") {
        rest = &rest[at + 3..];
        if let Some(quoted) = rest.strip_prefix('\'') {
            let mut value = String::new();
            let mut chars = quoted.char_indices();
            let mut end = quoted.len();
            while let Some((i, ch)) = chars.next() {
                if ch == '\'' {
                    if quoted[i + 1..].starts_with('\'') {
                        value.push('\'');
                        chars.next();
                    } else {
                        end = i + 1;
                        break;
                    }
                } else {
                    value.push(ch);
                }
            }
            out.push(match value.as_str() {
                "TRUE" | "true" | "t" => "t".to_string(),
                "FALSE" | "false" | "f" => "f".to_string(),
                _ => value,
            });
            rest = &quoted[end..];
        } else {
            out.push("NULL".to_string());
        }
    }
    out
}

/// The statements in the log's text, in order.
fn statements(log: &str) -> Vec<Statement> {
    let mut records: Vec<(String, String, String)> = Vec::new();
    for line in log.lines() {
        let fields: Vec<&str> = line.splitn(5, '|').collect();
        if fields.len() == 5 && fields[0].is_empty() && fields[1].chars().all(|c| c.is_ascii_digit()) {
            records.push((fields[2].to_string(), fields[3].to_string(), fields[4].trim_start().to_string()));
        } else if let Some(last) = records.last_mut() {
            last.2.push('\n');
            last.2.push_str(line.trim_start_matches('\t'));
        }
    }
    let mut out: Vec<Statement> = Vec::new();
    for (database, application, message) in records {
        if let Some(statement) = message.strip_prefix("LOG:  ") {
            let text = if let Some(simple) = statement.strip_prefix("statement: ") {
                simple
            } else if let Some(executed) = statement.strip_prefix("execute ") {
                executed.split_once(": ").map_or("", |named| named.1)
            } else {
                continue;
            };
            out.push(Statement { database, application, text: text.to_string(), parameters: Vec::new() });
        } else if let Some(detail) = message.strip_prefix("DETAIL:  ")
            && let Some(bound) = detail.strip_prefix("Parameters: ").or_else(|| detail.strip_prefix("parameters: "))
            && let Some(last) = out.last_mut()
        {
            last.parameters = parameters(bound);
        }
    }
    out
}

/// The API's own statements on the scenarios' databases: not the JDBC driver's and its pool's at a connection's
/// start and when one is lent, not the bus's reader, which polls on a timer, and not the proof's own setup and seeding
/// (their connections are named otherwise).
fn ours(s: &Statement) -> bool {
    s.database.starts_with("adm_")
        && s.application == "admin api proof"
        && !s.text.is_empty()
        && s.text != "SHOW TRANSACTION ISOLATION LEVEL"
        && !s.text.starts_with("SET extra_float_digits")
        && !s.text.starts_with("SET application_name")
        && !s.text.contains("FROM pg_catalog.pg_type")
        && !s.text.contains("FROM pg_catalog.pg_enum")
        && !s.text.contains("FROM pg_catalog.pg_attribute")
}

/// `s` with what neither side can repeat masked, and nothing else: a bcrypt hash's salt is random (each a `<bcrypt>`),
/// and a map session's rescope news (`Wire.MAP_SESSION` with `ended` false) carries the wall clock's milliseconds,
/// `System.currentTimeMillis` (AccountRows.java:642) where the proof's clock is not asked, its last 8 body bytes masked.
/// An end's stamp is the accounts' clock and stays compared.
fn normalised(mut s: Statement) -> Statement {
    for p in &mut s.parameters {
        if p.len() == 60 && (p.starts_with("$2y$10$") || p.starts_with("$2a$10$") || p.starts_with("$2b$10$")) {
            *p = "<bcrypt>".to_owned();
        }
    }
    let news = s.text.starts_with("INSERT INTO bus_messages ")
        && s.parameters.get(4).is_some_and(|k| k == "10")
        && s.parameters.get(5).is_some_and(|b| b.len() > 18 && b[..b.len() - 16].ends_with("00"));
    if news {
        let body = &mut s.parameters[5];
        body.truncate(body.len() - 16);
        body.push_str("<wall ms>");
    }
    s
}

/// `statements` without each database's migration, the backbone's `Database.open` (its own parity test holds it): the
/// transaction that takes the migration's advisory lock, from its BEGIN to its COMMIT.
fn unmigrated(statements: Vec<Statement>) -> Vec<Statement> {
    let mut out: Vec<Statement> = Vec::new();
    let mut migrating: Vec<String> = Vec::new();
    for s in statements {
        if migrating.contains(&s.database) {
            if s.text == "COMMIT" {
                migrating.retain(|d| *d != s.database);
            }
            continue;
        }
        if s.text.starts_with("SELECT pg_try_advisory_xact_lock(") {
            if let Some(at) = out.iter().rposition(|o| o.database == s.database)
                && out[at].text == "BEGIN"
            {
                out.remove(at);
            }
            migrating.push(s.database.clone());
            continue;
        }
        out.push(s);
    }
    out
}

fn show(statements: &[Statement]) -> String {
    statements.iter().map(|s| format!("{} {} {:?}\n", s.database, s.text, s.parameters)).collect()
}

#[test]
fn the_api_sends_the_statements_javas_sends() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let pg = Postgres::start(&bin);
    let out = std::env::temp_dir().join(format!("admin-api-java-{}.pairs", std::process::id()));
    let ran = Command::new(common::java())
        .arg("-Duser.timezone=UTC")
        .arg("-cp")
        .arg(parity_kit::deployment_jar(&jar))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/AdminApiProof.java"))
        .arg("run")
        .arg(pg.host())
        .arg(SCRIPT)
        .arg(&out)
        .output()
        .expect("java starts");
    assert!(ran.status.success(), "AdminApiProof failed:\n{}", String::from_utf8_lossy(&ran.stderr));
    let java_pairs = std::fs::read_to_string(&out).expect("Java's replies");
    let _ = std::fs::remove_file(&out);
    same_replies("java", &java_pairs, FROZEN);
    let java_log = pg.statements();
    let got = replay(&pg);
    same_replies("rust", &got, FROZEN);
    let log = pg.statements();
    let java: Vec<Statement> = unmigrated(statements(&java_log).into_iter().filter(ours).map(normalised).collect());
    let rust: Vec<Statement> =
        unmigrated(statements(&log[java_log.len()..]).into_iter().filter(ours).map(normalised).collect());
    println!("statements: {} by Java's API, {} by the Rust one", java.len(), rust.len());
    if java != rust {
        let first = (0..java.len().max(rust.len())).find(|&i| java.get(i) != rust.get(i)).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("admin-api-statements-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        std::fs::write(dir.join("java.statements"), show(&java)).expect("written");
        std::fs::write(dir.join("rust.statements"), show(&rust)).expect("written");
        panic!(
            "the statements differ at {first}: java {:?}\nrust {:?}\n(both in {})",
            java.get(first),
            rust.get(first),
            dir.display()
        );
    }
}
