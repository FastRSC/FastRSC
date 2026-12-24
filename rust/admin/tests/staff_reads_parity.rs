//! StaffReads against Java's own (`fastrsc.backbone.admin.StaffReads`), on one Postgres the test starts: the Java class
//! runs a script of reads on a scratch database (tests/parity/StaffReadsParity.java), the Rust one the same script on a
//! scratch database of its own, each on a deployment of both realms over Postgres's bus, both given the rows of
//! tests/parity/staff_reads_setup.sql once the script's accounts and staff members are made; every read by every group,
//! what is not there and what is malformed, every order of every list a page at a time, and the log searches (a day of
//! 300 chunks, past a fetch, and a search past its timeout). Each call answers the same in a neutral form (Java's
//! records by reflection, Rust's values by their `Debug`), every table's rows end the same, and the two runs sent the
//! database the same statements with the same parameters, in the same order: the values each run draws at random and
//! the database's clock masked alike (tests/parity_kit), and the arrays of a log search's statements as sets, as Java's
//! `Set.copyOf` iterates in an order of each JVM's own.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod parity_kit;

use common::Postgres;
use fastrsc_admin::accounts::{Accounts, Error, MapPolicy, RealmRules};
use fastrsc_admin::log_query::LogQuery;
use fastrsc_admin::login_history_reads::{Filter, Range};
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_admin::staff_reads::{self, LogLine, LogSink, StaffReads};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::{Conn, Target, get};
use fastrsc_server::fault::Fault;
use fastrsc_server::staff::staff_rules::{Capability, StaffRules};
use parity_kit::{Masks, Statement};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

const D: i64 = 23_148;
const DAY: i64 = 86_400;
const T: i64 = D * DAY + DAY / 2;
const NOW: i64 = (T + 3600) * 1000;
const PEER: &str = "192.168.7.9";
const GROUPS: [i32; 7] = [0, 1, 2, 3, 5, 8, 10];
const SETUP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/staff_reads_setup.sql");

fn config(pg: &Postgres, database: &str, name: &str) -> Config {
    Config::of(&pg.host(), database, "postgres", None, name).with_pool(4)
}

// ---- the neutral form (StaffReadsParity.canon) ----

/// A value read from a `Debug` text.
enum Node {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    List(Vec<Node>),
    Map(Vec<(String, Node)>),
    Enum(String),
}

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Num(String),
    Ident(String),
    Punct(char),
}

fn tokens(s: &str) -> Vec<Tok> {
    let c: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch == '"' || ch == '\'' {
            let quote = ch;
            let mut text = String::new();
            i += 1;
            while c[i] != quote {
                if c[i] == '\\' {
                    i += 1;
                    match c[i] {
                        'n' => text.push('\n'),
                        'r' => text.push('\r'),
                        't' => text.push('\t'),
                        '0' => text.push('\0'),
                        'u' => {
                            let close = (i..c.len()).find(|&j| c[j] == '}').expect("a closed escape");
                            let hex: String = c[i + 2..close].iter().collect();
                            text.push(char::from_u32(u32::from_str_radix(&hex, 16).expect("hex")).expect("a char"));
                            i = close;
                        }
                        other => text.push(other),
                    }
                } else {
                    text.push(c[i]);
                }
                i += 1;
            }
            i += 1;
            out.push(Tok::Str(text));
        } else if ch.is_ascii_digit() || (ch == '-' && c.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            i += 1;
            while i < c.len()
                && (c[i].is_ascii_digit()
                    || c[i] == '.'
                    || c[i] == 'e'
                    || ((c[i] == '-' || c[i] == '+') && c[i - 1] == 'e'))
            {
                i += 1;
            }
            out.push(Tok::Num(c[start..i].iter().collect()));
        } else if ch.is_alphabetic() || ch == '_' {
            let mut start = i;
            if ch == 'r' && c.get(i + 1) == Some(&'#') {
                i += 2;
                start = i;
            }
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tok::Ident(c[start..i].iter().collect()));
        } else {
            out.push(Tok::Punct(ch));
            i += 1;
        }
    }
    out
}

struct Parser {
    t: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self, p: char) -> bool {
        self.t.get(self.at) == Some(&Tok::Punct(p))
    }

    fn eat(&mut self, p: char) {
        assert!(self.peek(p), "{p} expected at {} of {:?}", self.at, self.t);
        self.at += 1;
    }

    /// Values up to `close`, separated by commas.
    fn seq(&mut self, close: char) -> Vec<Node> {
        let mut out = Vec::new();
        while !self.peek(close) {
            out.push(self.value());
            if self.peek(',') {
                self.at += 1;
            }
        }
        self.eat(close);
        out
    }

    fn entries(&mut self, keyed_by_ident: bool) -> Vec<(String, Node)> {
        let mut out = Vec::new();
        while !self.peek('}') {
            let key = if keyed_by_ident {
                match &self.t[self.at] {
                    Tok::Ident(k) => {
                        self.at += 1;
                        k.clone()
                    }
                    other => panic!("a field expected: {other:?}"),
                }
            } else {
                match self.value() {
                    Node::Str(s) => s,
                    other => render(&other),
                }
            };
            self.eat(':');
            out.push((key, self.value()));
            if self.peek(',') {
                self.at += 1;
            }
        }
        self.eat('}');
        out
    }

    fn value(&mut self) -> Node {
        let t = std::mem::replace(&mut self.t[self.at], Tok::Punct(' '));
        self.at += 1;
        match t {
            Tok::Str(s) => Node::Str(s),
            Tok::Num(n) => Node::Num(n),
            Tok::Punct('[') => Node::List(self.seq(']')),
            Tok::Punct('(') => Node::List(self.seq(')')),
            Tok::Punct('{') => Node::Map(self.entries(false)),
            Tok::Ident(name) => {
                if self.peek('{') {
                    self.at += 1;
                    Node::Map(self.entries(true))
                } else if self.peek('(') {
                    self.at += 1;
                    let mut args = self.seq(')');
                    match name.as_str() {
                        // A `json::Value` map: its (key, value) pairs.
                        "Map" if args.len() == 1 => match args.remove(0) {
                            Node::List(pairs) => Node::Map(
                                pairs
                                    .into_iter()
                                    .map(|p| match p {
                                        Node::List(mut kv) if kv.len() == 2 => {
                                            let v = kv.remove(1);
                                            match kv.remove(0) {
                                                Node::Str(k) => (k, v),
                                                other => (render(&other), v),
                                            }
                                        }
                                        other => panic!("a pair expected: {}", render(&other)),
                                    })
                                    .collect(),
                            ),
                            other => other,
                        },
                        _ if args.len() == 1 => args.remove(0),
                        _ => Node::List(args),
                    }
                } else {
                    match name.as_str() {
                        "None" | "Null" => Node::Null,
                        "true" => Node::Bool(true),
                        "false" => Node::Bool(false),
                        _ => Node::Enum(name),
                    }
                }
            }
            other => panic!("a value expected: {other:?}"),
        }
    }
}

fn quote(s: &str) -> String {
    let mut b = String::from("\"");
    for ch in s.encode_utf16() {
        match ch {
            0x22 | 0x5c => {
                b.push('\\');
                b.push(ch as u8 as char);
            }
            c if c < 0x20 => b.push_str(&format!("\\u{c:04x}")),
            _ => b.push_str(&String::from_utf16_lossy(&[ch])),
        }
    }
    b.push('"');
    b
}

fn render(n: &Node) -> String {
    match n {
        Node::Null => "null".to_string(),
        Node::Bool(b) => b.to_string(),
        Node::Num(n) => n.clone(),
        Node::Str(s) => quote(s),
        Node::Enum(e) => e.replace('_', "").to_lowercase(),
        Node::List(items) => format!("[{}]", items.iter().map(render).collect::<Vec<_>>().join(", ")),
        Node::Map(entries) => {
            let sorted: BTreeMap<&str, String> = entries.iter().map(|(k, v)| (k.as_str(), render(v))).collect();
            format!("{{{}}}", sorted.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", "))
        }
    }
}

/// `v` in the neutral form, from its `Debug`.
fn canon<T: std::fmt::Debug>(v: &T) -> String {
    let text = format!("{v:?}");
    let mut p = Parser { t: tokens(&text), at: 0 };
    let n = p.value();
    assert_eq!(p.at, p.t.len(), "the whole of {text}");
    render(&n)
}

fn actor_text(a: &StaffActor) -> String {
    format!(
        "{{group: {}, name: {}, peer: {}, provider: {}, session: {}, signed_in_ms: {}, user_id: {}}}",
        a.group(),
        quote(a.name()),
        quote(a.peer()),
        quote(a.provider()),
        quote(a.session()),
        a.signed_in_ms(),
        a.user_id()
    )
}

fn rules_text(r: &StaffRules) -> String {
    format!(
        "[{}]",
        Capability::VALUES.iter().map(|c| format!("{} {}", c.key(), r.min_group(*c))).collect::<Vec<_>>().join(", ")
    )
}

/// An error as StaffReadsParity.java's `answer` writes one.
fn failed(e: &Error) -> String {
    let simple = |class: &str| class.rsplit(['.', '$']).next().unwrap_or(class).to_string();
    match e {
        Error::Refused(r) => format!("refused {} {}", r.kind().name().replace('_', "").to_lowercase(), r.message()),
        Error::Thrown(Fault { exception, message, .. }) => {
            format!("thrown {} {}", simple(exception), message.as_deref().unwrap_or("null"))
        }
        Error::Sql(s) => format!("thrown DatabaseException {}", s.message),
        Error::Store(s) => format!("thrown {} {s}", simple(s.exception())),
        Error::Hosted(h) => format!("thrown HostedRefused {}", h.message()),
    }
}

fn answer<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
    match r {
        Ok(v) => canon(&v),
        Err(e) => failed(&e),
    }
}

/// The next page's cursor of a page's answer.
trait Next {
    fn next_cursor(&self) -> Option<String>;
}

impl<T> Next for staff_reads::Page<T> {
    fn next_cursor(&self) -> Option<String> {
        self.next.clone()
    }
}

impl Next for fastrsc_admin::login_history_reads::Page {
    fn next_cursor(&self) -> Option<String> {
        self.next.clone()
    }
}

struct Seen<'a> {
    seen: &'a mut Vec<String>,
    stop_at: usize,
}

impl LogSink for Seen<'_> {
    fn day(&mut self, day_ws: i64) {
        self.seen.push(format!("day {day_ws}"));
    }

    fn line(&mut self, line: LogLine) -> bool {
        self.seen.push(canon(&line));
        self.seen.iter().filter(|s| !s.starts_with("day ")).count() < self.stop_at
    }
}

fn set(kinds: &[&str]) -> BTreeSet<String> {
    kinds.iter().map(|k| k.to_string()).collect()
}

#[allow(clippy::too_many_arguments)]
fn query(
    from: i64,
    to: i64,
    actor: Option<&str>,
    target: Option<&str>,
    party: Option<&str>,
    kinds: &[&str],
    worlds: &[i32],
    realm: Option<&str>,
    text: Option<&str>,
    cursor: Option<&str>,
    limit: i32,
) -> Result<LogQuery, Error> {
    LogQuery::new(
        from,
        to,
        actor.map(str::to_string),
        target.map(str::to_string),
        party.map(str::to_string),
        set(kinds),
        worlds.iter().copied().collect(),
        realm.map(str::to_string),
        text.map(str::to_string),
        cursor.map(str::to_string),
        limit,
    )
    .map_err(Error::Refused)
}

struct Script {
    deployment: Deployment,
    db: Database,
    accounts: Arc<Accounts>,
    reads: StaffReads,
    test: Target,
    answers: Vec<String>,
}

impl Script {
    fn say<T: std::fmt::Debug>(&mut self, what: &str, r: Result<T, Error>) {
        let a = answer(r);
        self.answers.push(format!("{what}: {a}"));
    }

    fn exec(&self, sql: &str) {
        let mut c = Conn::connect(&self.test).expect("the test's connection");
        c.set_auto_commit(true).expect("auto-commit");
        c.script(sql).expect("the test's statements run");
    }

    /// `SignIns.of`: the account's user's website session, its Discord login linked by the operator first.
    fn actor(&mut self, group: i32) -> StaffActor {
        let name = format!("Grp{group}");
        let users = self.accounts.users();
        let u = users.resolve(Some(&format!("account:{name}"))).expect("the resolve").expect("a user");
        let found = users.user(u).expect("the user").logins.into_iter().find(|l| l.provider == "discord");
        let subject = match found {
            Some(l) => l.subject,
            None => {
                let subject = format!("account-{}", name.to_lowercase());
                users.link(None, u, Some("discord"), Some(&subject), false).expect("the link");
                subject
            }
        };
        let signed = users
            .sign_in_making(&fastrsc_admin::users::Proved::of("discord", &subject, &name, &name, ""), false)
            .expect("the sign-in")
            .expect("a user");
        let s = self
            .accounts
            .user_login(signed.user, signed.login, Some(PEER), Some("test"), &MapPolicy::of(true))
            .expect("the session");
        let a = self.accounts.staff_actor(s.token.as_deref(), Some(PEER), &MapPolicy::of(true)).expect("the actor");
        self.answers.push(format!("actor {group}: {}", actor_text(&a)));
        a
    }

    /// Pages of a list read from its start, `most` at most, each an answer.
    fn walk<P: std::fmt::Debug + Next>(
        &mut self,
        what: &str,
        mut read: impl FnMut(&StaffReads, Option<&str>) -> Result<P, Error>,
        most: usize,
    ) {
        let mut cursor: Option<String> = None;
        for i in 0..most {
            let r = read(&self.reads, cursor.as_deref());
            let next = r.as_ref().ok().map(Next::next_cursor);
            self.say(&format!("{what} page {i}"), r);
            match next.flatten() {
                Some(c) => cursor = Some(c),
                None => return,
            }
        }
    }

    fn logs_with(
        &mut self,
        reads_slow: Option<&StaffReads>,
        what: &str,
        a: &StaffActor,
        q: Result<LogQuery, Error>,
        stop_at: usize,
    ) {
        let mut seen = Vec::new();
        let reads = reads_slow.unwrap_or(&self.reads);
        let r = q.and_then(|q| reads.logs(a, &q, &mut Seen { seen: &mut seen, stop_at }));
        self.answers.push(format!("{what}: {} => {}", seen.join(" | "), answer(r)));
    }

    fn logs(&mut self, what: &str, a: &StaffActor, q: Result<LogQuery, Error>, stop_at: usize) {
        self.logs_with(None, what, a, q, stop_at);
    }

    fn run(&mut self) {
        let a = self.accounts.clone();
        let r = a.create("Victim", "hunter22", "10.1.1.1").map(|x| x.username);
        self.say("create Victim", r);
        let r = a.create("Other", "hunter22", "10.2.2.2").map(|x| x.username);
        self.say("create Other", r);
        for g in GROUPS {
            let name = format!("Grp{g}");
            let r = a.create(&name, "hunter22", &format!("10.0.0.{}", g + 1)).map(|x| x.username);
            self.say(&format!("create {name}"), r);
            if g != 10 {
                let r = a.set_group(&name, &g.to_string(), g == 0);
                self.say(&format!("group {name}"), r);
            }
        }
        self.exec(&std::fs::read_to_string(SETUP).expect("the setup"));
        let r = a.ban("Victim", 60, Some("operator"));
        self.say("ban Victim", r);
        let mut actors = BTreeMap::new();
        for g in GROUPS {
            let actor = self.actor(g);
            actors.insert(g, actor);
        }
        let users = a.users();
        let handle =
            users.user(users.resolve(Some("account:Victim")).expect("resolve").expect("Victim")).expect("user").handle;
        let rules = self.reads.rules().map(|r| rules_text(&r));
        self.answers.push(format!("rules: {}", rules.unwrap_or_else(|e| failed(&e))));

        for g in GROUPS {
            let s = &actors[&g];
            let p = format!("group {g} ");
            let r = &self.reads;
            let range = |t: &str| Range::of(t).map_err(Error::Thrown);
            let results: Vec<(&str, String)> = vec![
                ("player", answer(r.player(s, Some("victim"), None))),
                ("player by handle", answer(r.player(s, None, Some(&handle)))),
                ("activity", answer(r.activity(s, Some(&handle), None, None, None, 10))),
                ("user sessions", answer(r.user_sessions(s, Some(&handle), None, None, None, 10))),
                ("account", answer(r.account(s, Some("Victim")))),
                ("character", answer(r.character(s, Some("Victim"), Some("radium")))),
                ("character page", answer(r.character_page(s, Some("Victim"), Some("radium")))),
                ("handovers", answer(r.handovers(s, Some("Victim"), Some("radium"), None, None, None, 10))),
                (
                    "character sessions",
                    answer(r.character_sessions(s, Some("Victim"), Some("radium"), None, None, None, 10)),
                ),
                (
                    "character log",
                    answer(r.character_log(s, Some("Victim"), Some("radium"), &BTreeSet::new(), None, 10, T + 1000)),
                ),
                ("character online", answer(r.character_online(s, Some("Victim"), Some("radium")))),
                ("history", answer(r.history(s, Some("Victim"), None, None, None, 10))),
                ("actions", answer(r.actions(s, None, None, None, false, None, None, None, None, None, 10))),
                ("actions routine", answer(r.actions(s, None, None, None, true, None, None, None, None, None, 10))),
                ("action kinds", answer(r.action_kinds(s))),
                ("characters", answer(r.characters(s, Some("radium"), None, false, None, None, None, 10))),
                ("characters online", answer(r.characters(s, Some("radium"), None, true, None, None, None, 10))),
                (
                    "characters by address",
                    answer(r.characters(s, Some("kimchi"), Some("10.9.9.9"), false, None, None, None, 10)),
                ),
                ("user logins", answer(r.user_logins(s, None, None, None, None, 10))),
                ("reports", answer(r.reports(s, None, 10))),
                ("report", answer(r.report(s, 1))),
                ("filter words", answer(r.filter_words(s))),
                ("ip sanctions", answer(r.ip_sanctions(s, NOW))),
                ("sessions", answer(r.sessions(s, Some("Victim"), None, 10))),
                (
                    "logins",
                    answer(
                        range("10.9.9.0/24")
                            .and_then(|ip| r.logins(s, &Filter { ip: Some(ip), ..Filter::default() }, None, 10)),
                    ),
                ),
                ("online", answer(r.online(s, T * 1000, None, None, 10))),
                ("login refusals", answer(r.login_refusals(s, None, None, None, None, None, 10))),
                ("addresses of", answer(r.addresses_of(s, "Victim", None, None, 10))),
                ("accounts on", answer(range("10.9.9.9").and_then(|ip| r.accounts_on(s, &ip, None, None, 10)))),
            ];
            let mut lines: Vec<String> = results.into_iter().map(|(w, a)| format!("{p}{w}: {a}")).collect();
            for c in Capability::VALUES {
                let a = match r.require(s, *c) {
                    Ok(()) => quote("allowed"),
                    Err(e) => failed(&e),
                };
                lines.push(format!("{p}require {}: {a}", c.key()));
            }
            self.answers.extend(lines);
            let (from, to) = ((D - 2) * DAY, (D + 1) * DAY);
            self.logs(&format!("{p}logs"), s, query(from, to, None, None, None, &[], &[], None, None, None, 100), 1000);
            self.logs(
                &format!("{p}logs private"),
                s,
                query(from, to, None, None, None, &["private"], &[], None, None, None, 100),
                1000,
            );
            self.logs(
                &format!("{p}logs trade"),
                s,
                query(from, to, None, None, None, &["trade"], &[], None, None, None, 100),
                1000,
            );
        }

        // What is not there, and what is malformed.
        let admin = actors[&1].clone();
        let m = actors[&3].clone();
        for s in [&admin, &m] {
            let p = format!("group {} ", s.group());
            let r = &self.reads;
            let mut lines: Vec<(String, String)> = vec![
                ("account nobody".into(), answer(r.account(s, Some("Nobody")))),
                ("account null".into(), answer(r.account(s, None))),
                ("account padded".into(), answer(r.account(s, Some("  victim ")))),
                ("player nobody".into(), answer(r.player(s, Some("Nobody"), None))),
                ("player no handle".into(), answer(r.player(s, None, Some("zzzzzzzz")))),
                ("player neither".into(), answer(r.player(s, None, None))),
                ("character other kimchi".into(), answer(r.character(s, Some("Other"), Some("kimchi")))),
                ("character no realm".into(), answer(r.character(s, Some("Victim"), Some("nowhere")))),
                ("character null realm".into(), answer(r.character(s, Some("Victim"), None))),
                ("character page other".into(), answer(r.character_page(s, Some("Other"), Some("radium")))),
                ("character page nobody".into(), answer(r.character_page(s, Some("Nobody"), Some("radium")))),
                ("character online other".into(), answer(r.character_online(s, Some("Other"), Some("radium")))),
                ("character online nobody".into(), answer(r.character_online(s, Some("Nobody"), Some("radium")))),
                ("handovers other".into(), answer(r.handovers(s, Some("Other"), Some("radium"), None, None, None, 10))),
                (
                    "handovers nobody".into(),
                    answer(r.handovers(s, Some("Nobody"), Some("radium"), None, None, None, 10)),
                ),
                ("history nobody".into(), answer(r.history(s, Some("Nobody"), None, None, None, 10))),
                ("activity nobody".into(), answer(r.activity(s, Some("zzzzzzzz"), None, None, None, 10))),
                ("report 999".into(), answer(r.report(s, 999))),
                ("report 2".into(), answer(r.report(s, 2))),
                ("sessions nobody".into(), answer(r.sessions(s, Some("Nobody"), None, 10))),
                ("addresses of nobody".into(), answer(r.addresses_of(s, "Nobody", None, None, 10))),
                (
                    "characters unknown realm".into(),
                    answer(r.characters(s, Some("nowhere"), None, false, None, None, None, 10)),
                ),
                ("characters null realm".into(), answer(r.characters(s, None, None, false, None, None, None, 10))),
                (
                    "characters name".into(),
                    answer(r.characters(s, Some("radium"), Some("vic"), false, None, None, None, 10)),
                ),
                (
                    "characters former name".into(),
                    answer(r.characters(s, Some("radium"), Some("VICT"), false, None, None, None, 10)),
                ),
                (
                    "characters address form".into(),
                    answer(r.characters(s, Some("radium"), Some(" /10.9.9.9:43594 "), false, None, None, None, 10)),
                ),
                (
                    "characters creation address".into(),
                    answer(r.characters(s, Some("radium"), Some("10.1.1.1"), false, None, None, None, 10)),
                ),
                ("user logins name".into(), answer(r.user_logins(s, Some("grp"), None, None, None, 10))),
                (
                    "actions by issuer".into(),
                    answer(r.actions(s, Some("Grp1"), None, None, true, None, None, None, None, None, 10)),
                ),
                (
                    "actions by own name".into(),
                    answer(r.actions(
                        s,
                        Some(&format!(" grp{} ", s.group())),
                        None,
                        None,
                        true,
                        None,
                        None,
                        None,
                        None,
                        None,
                        10,
                    )),
                ),
                (
                    "actions by account".into(),
                    answer(r.actions(s, None, Some("Other"), None, false, None, None, None, None, None, 10)),
                ),
                (
                    "actions by unknown issuer".into(),
                    answer(r.actions(s, Some("Nobody"), None, None, false, None, None, None, None, None, 10)),
                ),
                (
                    "actions picked".into(),
                    answer(r.actions(
                        s,
                        None,
                        None,
                        Some(&[Some("kick".to_string()), Some("staff_log ipmute".to_string())]),
                        false,
                        None,
                        None,
                        None,
                        None,
                        None,
                        10,
                    )),
                ),
            ];
            let many: Vec<Option<String>> = (0..=staff_reads::MAX_ACTIONS).map(|i| Some(format!("a{i}"))).collect();
            lines.push((
                "actions too many".into(),
                answer(r.actions(s, None, None, Some(&many), false, None, None, None, None, None, 10)),
            ));
            lines.push((
                "actions span".into(),
                answer(r.actions(s, None, None, None, true, Some(0), Some(NOW), None, None, None, 10)),
            ));
            lines.push((
                "actions empty span".into(),
                answer(r.actions(s, None, None, None, true, Some(NOW), Some(0), None, None, None, 10)),
            ));
            for bad in ["x", "{}", "{\"sort\":\"when\",\"desc\":true,\"after\":[1]}"] {
                let b = Some(bad);
                lines.push((format!("history cursor {bad}"), answer(r.history(s, Some("Victim"), None, None, b, 10))));
                lines.push((
                    format!("characters cursor {bad}"),
                    answer(r.characters(s, Some("radium"), None, false, None, None, b, 10)),
                ));
                lines.push((
                    format!("handovers cursor {bad}"),
                    answer(r.handovers(s, Some("Victim"), Some("radium"), None, None, b, 10)),
                ));
                lines.push((format!("reports cursor {bad}"), answer(r.reports(s, b, 10))));
                lines.push((format!("user logins cursor {bad}"), answer(r.user_logins(s, None, None, None, b, 10))));
                lines.push((
                    format!("character log cursor {bad}"),
                    answer(r.character_log(s, Some("Victim"), Some("radium"), &BTreeSet::new(), b, 10, T + 1000)),
                ));
            }
            for limit in [0, -1, 1, 501, 100_000] {
                lines.push((
                    format!("history limit {limit}"),
                    answer(r.history(s, Some("Victim"), None, None, None, limit)),
                ));
                lines.push((
                    format!("characters limit {limit}"),
                    answer(r.characters(s, Some("radium"), None, false, None, None, None, limit)),
                ));
                lines.push((format!("reports limit {limit}"), answer(r.reports(s, None, limit))));
            }
            lines
                .push(("history sort nope".into(), answer(r.history(s, Some("Victim"), Some("nope"), None, None, 10))));
            lines.push((
                "character log kinds".into(),
                answer(r.character_log(s, Some("Victim"), Some("radium"), &set(&["chat"]), None, 10, T + 1000)),
            ));
            lines.push((
                "character log nobody".into(),
                answer(r.character_log(s, Some("Nobody"), Some("radium"), &BTreeSet::new(), None, 10, T + 1000)),
            ));
            lines.push((
                "character log bad kind".into(),
                answer(r.character_log(s, Some("Victim"), Some("radium"), &set(&["nope"]), None, 10, T + 1000)),
            ));
            self.answers.extend(lines.into_iter().map(|(w, a)| format!("{p}{w}: {a}")));
        }

        // Every order of every list, each direction, a page of two at a time.
        for s in [&admin, &m] {
            let p = format!("group {} ", s.group());
            for desc in [None, Some(true), Some(false)] {
                let d = desc.map_or("null".to_string(), |d: bool| d.to_string());
                for sort in ["when", "action", "by", "account", "world"] {
                    self.walk(
                        &format!("{p}history {sort} {d}"),
                        |r, c| r.history(s, Some("Victim"), Some(sort), desc, c, 2),
                        3,
                    );
                    self.walk(
                        &format!("{p}activity {sort} {d}"),
                        |r, c| r.activity(s, Some(&handle), Some(sort), desc, c, 2),
                        3,
                    );
                    self.walk(
                        &format!("{p}actions {sort} {d}"),
                        |r, c| r.actions(s, None, None, None, true, None, None, Some(sort), desc, c, 2),
                        3,
                    );
                }
                for sort in ["account", "user", "rank", "combat", "created", "login", "world", "ip"] {
                    self.walk(
                        &format!("{p}characters {sort} {d}"),
                        |r, c| r.characters(s, Some("radium"), None, false, Some(sort), desc, c, 2),
                        3,
                    );
                    self.walk(
                        &format!("{p}characters online {sort} {d}"),
                        |r, c| r.characters(s, Some("radium"), None, true, Some(sort), desc, c, 2),
                        3,
                    );
                    self.walk(
                        &format!("{p}characters grp {sort} {d}"),
                        |r, c| r.characters(s, Some("radium"), Some("grp"), false, Some(sort), desc, c, 2),
                        3,
                    );
                }
                for sort in ["provider", "login", "user", "created", "used"] {
                    self.walk(
                        &format!("{p}user logins {sort} {d}"),
                        |r, c| r.user_logins(s, None, Some(sort), desc, c, 2),
                        3,
                    );
                }
                for sort in ["when", "gave", "with", "item", "amount", "cause", "world"] {
                    self.walk(
                        &format!("{p}handovers {sort} {d}"),
                        |r, c| r.handovers(s, Some("Victim"), Some("radium"), Some(sort), desc, c, 2),
                        3,
                    );
                }
                for sort in ["login", "account", "world", "lasted", "end", "client", "ip"] {
                    self.walk(
                        &format!("{p}user sessions {sort} {d}"),
                        |r, c| r.user_sessions(s, Some(&handle), Some(sort), desc, c, 1),
                        3,
                    );
                    self.walk(
                        &format!("{p}character sessions {sort} {d}"),
                        |r, c| r.character_sessions(s, Some("Victim"), Some("radium"), Some(sort), desc, c, 1),
                        3,
                    );
                }
            }
            self.walk(&format!("{p}reports"), |r, c| r.reports(s, c, 1), 3);
            self.walk(
                &format!("{p}character log"),
                |r, c| r.character_log(s, Some("Victim"), Some("radium"), &BTreeSet::new(), c, 2, T + 1000),
                4,
            );
            self.walk(&format!("{p}sessions"), |r, c| r.sessions(s, Some("Victim"), c, 1), 3);
            self.walk(&format!("{p}login refusals"), |r, c| r.login_refusals(s, None, None, None, None, c, 1), 3);
        }

        // The log searches.
        let (from, to) = ((D - 2) * DAY, (D + 1) * DAY);
        let pmod = actors[&8].clone();
        let q = |actor: Option<&str>,
                 target: Option<&str>,
                 party: Option<&str>,
                 kinds: &[&str],
                 worlds: &[i32],
                 realm: Option<&str>,
                 text: Option<&str>,
                 cursor: Option<&str>,
                 limit: i32| {
            query(from, to, actor, target, party, kinds, worlds, realm, text, cursor, limit)
        };
        self.logs("logs victim", &admin, q(Some("Victim"), None, None, &[], &[], None, None, None, 100), 1000);
        self.logs("logs victim by mod", &m, q(Some("Victim"), None, None, &[], &[], None, None, None, 100), 1000);
        self.logs("logs page 3", &admin, q(Some("Victim"), None, None, &[], &[], None, None, None, 3), 1000);
        self.logs("logs cancelled at 2", &admin, q(Some("Victim"), None, None, &[], &[], None, None, None, 100), 2);
        self.logs("logs text", &admin, q(None, None, None, &[], &[], None, Some("HELL"), None, 100), 1000);
        self.logs("logs target", &admin, q(None, Some("Other"), None, &[], &[], None, None, None, 100), 1000);
        self.logs("logs party", &admin, q(None, None, Some("Other"), &[], &[], None, None, None, 20), 1000);
        self.logs(
            "logs kimchi",
            &admin,
            q(Some("Victim"), None, None, &[], &[], Some("kimchi"), None, None, 100),
            1000,
        );
        self.logs("logs world 3", &admin, q(None, None, None, &["chat", "trade"], &[3], None, None, None, 5), 1000);
        self.logs("logs world 9", &admin, q(None, None, None, &[], &[9], None, None, None, 5), 1000);
        self.logs("logs world 3 kimchi", &admin, q(None, None, None, &[], &[3], Some("kimchi"), None, None, 5), 1000);
        self.logs("logs global", &m, q(None, None, None, &["global"], &[], None, None, None, 100), 1000);
        self.logs(
            "logs global and private",
            &admin,
            q(None, None, None, &["global", "private"], &[], None, None, None, 100),
            1000,
        );
        self.logs("logs nobody", &admin, q(Some("Nobody"), None, None, &[], &[], None, None, None, 100), 1000);
        self.logs(
            "logs drop generic",
            &admin,
            q(None, None, None, &["drop", "generic"], &[], None, None, None, 100),
            1000,
        );
        self.logs("logs by pmod", &pmod, q(None, None, None, &[], &[], None, None, None, 100), 1000);
        self.logs("logs trade by pmod", &pmod, q(None, None, None, &["trade"], &[], None, None, None, 100), 1000);
        // The day of 300 chunks, past a fetch, whole and a page at a time with its cursor.
        let day = |cursor: Option<&str>, limit: i32| {
            query((D - 1) * DAY, D * DAY, Some("Other"), None, None, &["chat"], &[], None, None, cursor, limit)
        };
        self.logs("logs day of 300", &admin, day(None, 1000), 1000);
        let mut cursor: Option<String> = None;
        for i in 0..4 {
            let mut got: Vec<String> = Vec::new();
            let r = day(cursor.as_deref(), 130).and_then(|q| {
                self.reads.logs(&admin, &q, &mut |line: LogLine| {
                    got.push(line.cursor);
                    true
                })
            });
            let next = r.as_ref().ok().and_then(|r| r.cursor.clone());
            let ends = if got.is_empty() { String::new() } else { format!("{} {}", got[0], got[got.len() - 1]) };
            self.answers.push(format!("logs day of 300 page {i}: {} {ends} => {}", got.len(), answer(r)));
            cursor = next;
            if cursor.is_none() {
                break;
            }
        }
        for bad in ["x", "1:2", "1:2:x", "2000030400:1:1:1"] {
            self.logs(
                &format!("logs cursor {bad}"),
                &admin,
                q(None, None, None, &[], &[], None, None, Some(bad), 10),
                1000,
            );
        }

        // A search past its timeout, over a chunk of 100,000 lines.
        self.exec(&format!(
            "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) SELECT {}, {}, 3, 'chat', \
             array_agg({} + g % 1000), array_agg(g::bigint), array_agg(md5(g::text)) FROM generate_series(1, 100000) g",
            T - 5000,
            T - 4000,
            T - 5000
        ));
        let slow = StaffReads::new(
            self.deployment.clone(),
            Arc::downgrade(&self.accounts),
            self.db.clone(),
            Duration::from_millis(1),
            Arc::new(|| NOW),
        );
        let mut none = 0;
        let r = q(None, None, None, &[], &[], None, Some("no such text"), None, 100).and_then(|qq| {
            slow.logs(&admin, &qq, &mut |_: LogLine| {
                none += 1;
                true
            })
        });
        self.answers.push(format!("logs timed out: {} {none}", answer(r)));
    }
}

/// The handles and session ids the database holds, random each run.
fn handles(db: &Database) -> Vec<String> {
    db.tx(|c| {
        let mut out = Vec::new();
        for sql in ["SELECT handle FROM users ORDER BY id", "SELECT handle FROM session_tokens ORDER BY id"] {
            for r in c.query(sql, &[])? {
                out.push(get::string(&r, 1)?);
            }
        }
        Ok(out)
    })
    .expect("the handles read")
}

/// Every `\x` and 64 hexadecimal digits left once the masks are applied, as `<token sha256>`: the hash of a random
/// sign-in token, which no answer shows (a website session's `token_sha256`).
fn token_sha(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find("\\x") {
        let hex = &rest[at + 2..];
        let n = hex.bytes().take_while(u8::is_ascii_hexdigit).count();
        out.push_str(&rest[..at]);
        if n == 64 {
            out.push_str("<token sha256>");
            rest = &hex[64..];
        } else {
            out.push_str("\\x");
            rest = hex;
        }
    }
    out.push_str(rest);
    out
}

/// A 16-digit number from 1.7e15 to 1.95e15, the database's clock in microseconds (a staff row's time in a cursor), as
/// `<db micros>`.
fn db_micros(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() && (i == 0 || !b[i - 1].is_ascii_digit()) {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let n: Option<u64> = s[i..j].parse().ok();
            if j - i == 16 && n.is_some_and(|n| (1_700_000_000_000_000..1_950_000_000_000_000).contains(&n)) {
                out.push_str("<db micros>");
            } else {
                out.push_str(&s[i..j]);
            }
            i = j;
        } else {
            let c = s[i..].chars().next().expect("a character");
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// A parameter that is an array (`{a,b}`) of a log search's statement, its elements sorted: Java's sets iterate in an
/// order of each JVM's own.
fn as_set(p: &str) -> String {
    match p.strip_prefix('{').and_then(|p| p.strip_suffix('}')) {
        Some(inner) if !inner.contains('{') && !inner.contains(':') => {
            let mut items: Vec<&str> = inner.split(',').collect();
            items.sort_unstable();
            format!("{{{}}}", items.join(","))
        }
        _ => p.to_string(),
    }
}

/// The catalog reads tokio-postgres makes to learn a type it has not met (an enum's, a domain's), once a connection:
/// the driver's, as pgjdbc's own reads are.
fn driver_catalog(text: &str) -> bool {
    text.contains("FROM pg_catalog.pg_type t")
        || text.contains("FROM pg_catalog.pg_enum")
        || text.contains("FROM pg_catalog.pg_attribute")
}

/// A parameter that is a JSON object, its entries sorted.
fn canonical_json(p: &str) -> String {
    match p.strip_prefix('{').and_then(|p| p.strip_suffix('}')) {
        Some(inner) if inner.contains(':') => {
            let mut entries: Vec<&str> = inner.split(',').collect();
            entries.sort_unstable();
            format!("{{{}}}", entries.join(","))
        }
        _ => p.to_string(),
    }
}

#[test]
fn staff_reads_are_javas() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let jar = parity_kit::deployment_jar(&jar);
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures: Vec<String> = Vec::new();
    let dir = std::env::temp_dir().join(format!("fastrsc-staff-reads-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the script's directory");

    let seeded = parity_kit::java_side(
        &common::java(),
        &jar,
        "StaffReadsParity.java",
        &["seed", &host, "postgres", SETUP, dir.to_str().expect("a path")],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let java_database = seeded
        .lines()
        .find_map(|l| l.strip_prefix("database "))
        .unwrap_or_else(|| panic!("the Java script named no database:\n{seeded}"))
        .to_string();
    let java_answers: Vec<String> = std::fs::read_to_string(dir.join("java.answers"))
        .expect("the Java answers")
        .lines()
        .map(str::to_string)
        .collect();

    let scratch = database::scratch(&config(&pg, "postgres", "fastrsc staff reads parity"), "rreads")
        .expect("a scratch database");
    let rust_database = scratch.database.clone();
    let db =
        Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens");
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
    let deployment = Deployment::new(db.clone(), bus, Duration::from_secs(30), Duration::from_secs(600));
    deployment.define_realm("radium").expect("radium");
    deployment.define_realm("kimchi").expect("kimchi");
    let accounts = Accounts::new(
        deployment.clone(),
        vec![("radium".to_string(), RealmRules::DEFAULT), ("kimchi".to_string(), RealmRules::DEFAULT)],
        Box::new(|_| Err(Error::Thrown(Fault::illegal_state("no importer in this proof")))),
        Arc::new(|_| None),
        dir.clone(),
        Arc::new(|| NOW),
    );
    let reads = StaffReads::new(
        deployment.clone(),
        Arc::downgrade(&accounts),
        db.clone(),
        Duration::from_secs(30),
        Arc::new(|| NOW),
    );
    let mut script = Script {
        deployment: deployment.clone(),
        db: db.clone(),
        accounts,
        reads,
        test: pg.target(&rust_database, "fastrsc test"),
        answers: Vec::new(),
    };
    script.run();
    deployment.close();
    println!("script: {} answers by the Java class, {} by the Rust one", java_answers.len(), script.answers.len());

    let java_db = Database::reader(config(&pg, &java_database, "fastrsc test"));
    let rust_db = Database::reader(config(&pg, &rust_database, "fastrsc test"));
    let java_masks = Masks::of(&java_answers, &handles(&java_db));
    let rust_masks = Masks::of(&script.answers, &handles(&rust_db));
    let micros = |lines: Vec<String>| -> Vec<String> { lines.iter().map(|l| db_micros(l)).collect() };
    let keep = std::env::var("FASTRSC_KEEP_STATEMENTS").is_ok();
    if keep {
        std::fs::write(dir.join("rust.answers"), script.answers.join("\n")).expect("written");
    }
    failures.extend(parity_kit::first_difference(
        "the answers",
        &micros(java_masks.lines(&java_answers, false)),
        &micros(rust_masks.lines(&script.answers, false)),
    ));

    let clock = [("bus_messages", "posted_at"), ("staff_actions", "at")];
    let rows = |masks: &Masks, db: &Database| -> Vec<String> {
        let mut out: Vec<String> =
            masks.lines(&parity_kit::rows_of(db, &clock), true).iter().map(|l| token_sha(&db_micros(l))).collect();
        out.sort();
        out
    };
    let java_rows = rows(&java_masks, &java_db);
    let rust_rows = rows(&rust_masks, &rust_db);
    println!("rows: {} lines of every table's rows in java's database, {} in rust's", java_rows.len(), rust_rows.len());
    failures.extend(parity_kit::first_difference("the tables' rows", &java_rows, &rust_rows));
    java_db.close();
    rust_db.close();

    let log = pg.statements();
    let sent = |database: &str, masks: &Masks| -> Vec<Statement> {
        let all: Vec<Statement> = parity_kit::statements(&log, database)
            .into_iter()
            .filter(parity_kit::ours)
            .filter(|s| !driver_catalog(&s.text))
            .map(|s| {
                let log_search = s.text.contains("game_log_chunks") || s.text.contains("FROM worlds w JOIN realms");
                Statement {
                    parameters: s
                        .parameters
                        .iter()
                        .map(|p| if log_search { as_set(p) } else { canonical_json(p) })
                        .collect(),
                    ..s
                }
            })
            .collect();
        masks
            .statements(&all)
            .into_iter()
            .map(|s| Statement {
                text: db_micros(&s.text),
                parameters: s.parameters.iter().map(|p| token_sha(&db_micros(p))).collect(),
                ..s
            })
            .collect()
    };
    let java_statements = sent(&java_database, &java_masks);
    let rust_statements = sent(&rust_database, &rust_masks);
    println!("statements: {} by the Java class, {} by the Rust one", java_statements.len(), rust_statements.len());
    if keep {
        let show = |all: &[Statement]| all.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join("\n");
        std::fs::write(dir.join("java.statements"), show(&java_statements)).expect("written");
        std::fs::write(dir.join("rust.statements"), show(&rust_statements)).expect("written");
    }
    if let Some(i) = (0..java_statements.len().max(rust_statements.len()))
        .find(|&i| java_statements.get(i) != rust_statements.get(i))
    {
        failures.push(format!(
            "statement {} differs:\n  java: {:?}\n  rust: {:?}",
            i + 1,
            java_statements.get(i),
            rust_statements.get(i)
        ));
    }

    if failures.is_empty() && !keep {
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(
        failures.is_empty(),
        "{} differences (the script's files are in {}):\n{}",
        failures.len(),
        dir.display(),
        failures.join("\n")
    );
}
