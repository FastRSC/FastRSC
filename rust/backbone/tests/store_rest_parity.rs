//! The deployment store's IP sanctions, word lists and login history rows against the Java server's own
//! (`fastrsc.backbone.store.IpSanctions`, `WordLists`, `LoginHistoryRows`), on one Postgres the test starts: the Java
//! classes run a script of their calls on a scratch database (tests/parity/StoreRestParity.java), the Rust ones the
//! same script on a scratch database of their own, on Postgres's bus and on the memory bus, from the same data root;
//! each call answers the same (the messages posted, byte for byte, among them), every table's rows end the same, and
//! the two runs sent the database the same statements with the same parameters, in the same order, on connections of
//! the same names.

mod common;

use common::Postgres;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::bus::{Bus, Delivery, Endpoint, Message, Mode};
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::rows;
use fastrsc_backbone::sql::{Conn, Failure, get};
use fastrsc_backbone::store::ip_sanctions::{self, IpSanctions};
use fastrsc_backbone::store::login_history_rows;
use fastrsc_backbone::store::word_lists::{self, WordLists};
use fastrsc_server::net::packet_filter::Held;
use fastrsc_server::persist::login_history::{Client, CloseRow, End, OpenRow, Refused, Row, Session, Snapshot};
use fastrsc_server::persist::{Completion, StoreError};
use fastrsc_server::player::word_filter::{Kind, Stored};
use fastrsc_server::social::staff_order::{FilterWordsChanged, IpSanctioned, IpSanctionsCleared, Listed, StaffOrder};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

const NOW: i64 = 1_794_618_000_123;
const WORLD: i32 = 1;
const INSTANCE: i64 = 7;
const SETUP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/store_rest_setup.sql");

fn config(pg: &Postgres, database: &str, name: &str) -> Config {
    Config::of(&pg.host(), database, "postgres", None, name).with_pool(4)
}

/// Runs the Java side (tests/parity/StoreRestParity.java) on the server's jar; its standard output.
fn java_side(jar: &Path, args: &[&str]) -> Result<String, String> {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/StoreRestParity.java");
    let ran = Command::new(common::java())
        .arg("-Duser.timezone=UTC")
        .arg(format!("-Dsetup={SETUP}"))
        .arg("-cp")
        .arg(jar)
        .arg(source)
        .args(args)
        .output()
        .map_err(|e| format!("java did not start: {e}"))?;
    let out = String::from_utf8_lossy(&ran.stdout).into_owned();
    if ran.status.success() {
        Ok(out)
    } else {
        Err(format!("StoreRestParity {args:?} failed:\n{out}\n{}", String::from_utf8_lossy(&ran.stderr)))
    }
}

// ---- the script ----

struct Script {
    pg_target: fastrsc_backbone::sql::Target,
    db: Database,
    answers: Vec<String>,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn message(m: &Message) -> String {
    format!("message {} {} {} {} {}", m.from, m.instance, m.to, m.kind, hex(&m.body))
}

fn pairs(m: &[(String, i64)]) -> String {
    format!("[{}]", m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(","))
}

fn held(h: &Held) -> String {
    format!("held {} {} [{}]", h.version, pairs(&h.held), h.list.join(","))
}

fn listed(l: Listed) -> &'static str {
    match l {
        Listed::Added => "ADDED",
        Listed::Removed => "REMOVED",
        Listed::Untouched => "UNTOUCHED",
    }
}

fn sanctioned(o: &IpSanctioned) -> String {
    format!("sanctioned {} {} {} {} {} {}", o.mute, o.host, o.until, listed(o.list), o.version, o.world)
}

fn stored(s: &Stored) -> String {
    format!("words {} [{}]", s.version, s.words.join("|"))
}

fn ban(mute: bool, host: &str, until: i64, list: Listed) -> IpSanctioned {
    IpSanctioned { mute, host: host.to_string(), until, list, version: 0, world: 0 }
}

fn client(ip: Option<&str>) -> Client {
    Client {
        ip: ip.map(str::to_string),
        port: 50_123,
        web_socket: true,
        tls: Some(true),
        user_agent: Some("Mozilla/5.0".to_string()),
        origin: Some("https://example.org".to_string()),
        forwarded_for: Some("203.0.113.9".to_string()),
        family: Some("custom".to_string()),
        version: 10010,
        android: true,
        uid: Some(42),
        hash: Some("maphash".to_string()),
    }
}

fn bare(ip: Option<&str>, port: i32, version: i32) -> Client {
    Client {
        ip: ip.map(str::to_string),
        port,
        web_socket: false,
        tls: None,
        user_agent: None,
        origin: None,
        forwarded_for: None,
        family: None,
        version,
        android: false,
        uid: None,
        hash: None,
    }
}

fn six() -> Client {
    Client {
        ip: Some("[2001:db8::7]".to_string()),
        port: 443,
        web_socket: true,
        tls: Some(false),
        user_agent: Some("agent\0nul".to_string()),
        origin: None,
        forwarded_for: None,
        family: Some("authentic".to_string()),
        version: 235,
        android: false,
        uid: None,
        hash: None,
    }
}

fn at(x: i32) -> Option<Snapshot> {
    Some(Snapshot {
        x,
        y: 648,
        combat: Some(3),
        total: 27,
        coins: Some(100),
        wealth: Some(5_000),
        played_ms: Some(90_000),
    })
}

fn open(
    session: Session,
    character_id: i64,
    username: &str,
    client: Client,
    reconnect: bool,
    response: i32,
    at: Option<Snapshot>,
) -> Row {
    Row::Open(OpenRow { session, character_id, username: username.to_string(), client, reconnect, response, at })
}

fn close(session: Session, logout_ms: i64, end: End, detail: Option<&str>, at: Option<Snapshot>) -> Row {
    Row::Close(CloseRow { session, logout_ms, end, detail: detail.map(str::to_string), at })
}

fn refused(at_ms: i64, name: &str, character_id: i64, client: Client, reconnect: bool, response: i32) -> Row {
    Row::Refused(Refused { at_ms, name: name.to_string(), character_id, client, reconnect, response })
}

impl Script {
    fn test(&self) -> Conn {
        let mut c = Conn::connect(&self.pg_target).expect("the test's connection");
        c.set_auto_commit(true).expect("auto-commit");
        c
    }

    fn exec(&self, sql: &str) {
        self.test().script(sql).expect("the test's statement");
    }

    fn one(&self, sql: &str) -> i64 {
        let rows = self.test().query(sql, &[]).expect("the test's query");
        get::long(&rows[0], 1).expect("a number")
    }

    fn say(&mut self, line: String) {
        self.answers.push(line);
    }

    fn done(&mut self, f: Completion<()>) {
        let answer = if f.join().is_ok() { "ok" } else { "error" };
        self.say(answer.to_string());
    }

    fn tx(&mut self, work: impl FnMut(&mut Conn) -> Result<String, Failure>) {
        let answer = match self.db.tx(work) {
            Ok(s) => s,
            Err(StoreError::Sql { state, .. }) => format!("error {}", state.as_deref().unwrap_or("-")),
            Err(_) => "error -".to_string(),
        };
        self.say(answer);
    }

    fn arrived(&mut self, reader: &Arc<dyn Endpoint>) {
        for d in reader.arrived() {
            match d {
                Delivery::Received(m) => {
                    let shown = message(&m);
                    self.say(format!("got {}", &shown["message ".len()..]));
                }
                other => self.say(format!("got {other:?}")),
            }
        }
    }

    fn write(&mut self, realm: i16, rows: Vec<Row>) {
        self.tx(|c| {
            login_history_rows::write(c, WORLD, realm, INSTANCE, &rows)?;
            Ok("ok".to_string())
        });
    }

    fn run(&mut self, root: &Path) {
        self.exec(&std::fs::read_to_string(SETUP).expect("the setup"));
        let pg = PgBus::new(self.db.clone(), Mode::Stepped, Duration::from_secs(1));
        let pg_end = pg.join(WORLD, INSTANCE).expect("the bus");
        let db = self.db.clone();

        // ---- IpSanctions on Postgres's bus ----
        {
            let ips = IpSanctions::new(db.clone(), pg_end.clone(), WORLD);
            self.say(held(&ips.held(false, NOW).expect("held")));
            self.done(ips.change(ban(false, "10.0.0.2", -1, Listed::Added)));
            self.done(ips.change(ban(false, "10.0.0.1", -1, Listed::Added)));
            self.done(ips.change(ban(true, "10.0.0.1", -1, Listed::Added)));
            self.done(ips.change(ban(false, "10.0.0.9", -1, Listed::Added)));
            self.done(ips.change(ban(false, "10.0.0.9", 0, Listed::Removed)));
            self.done(ips.change(ban(false, "10.0.0.3", NOW + 60_000, Listed::Untouched)));
            self.done(ips.change(ban(false, "10.0.0.4", NOW + 60_000, Listed::Untouched)));
            self.done(ips.change(ban(false, "10.0.0.4", -1, Listed::Untouched)));
            self.done(ips.change(ban(false, "10.0.0.8", NOW + 5_000, Listed::Added)));
            self.say(held(&ips.held(false, NOW).expect("held")));
            self.say(held(&ips.held(true, NOW).expect("held")));
            for host in ["10.0.0.2", "10.0.0.3", "10.0.0.9", "10.0.0.8"] {
                self.say(format!("stored {}", ips.stored(false, host).join().expect("stored")));
            }
            self.say(format!("stored {}", ips.stored(true, "10.0.0.1").join().expect("stored")));
            self.say(held(&ips.held(false, NOW + 60_001).expect("held")));
            self.done(ips.cleared(false));
            self.say(held(&ips.held(false, NOW).expect("held")));
            self.done(ips.change(ban(false, "10.0.0.5", NOW + 30_000, Listed::Untouched)));
            self.done(ips.change(ban(false, "10.0.0.1", NOW + 30_000, Listed::Untouched)));
            self.done(ips.reloaded(false));
            self.say(held(&ips.held(false, NOW).expect("held")));
            self.done(ips.reloaded(true));
            self.done(ips.cleared(true));
            self.say(held(&ips.held(true, NOW).expect("held")));

            for (mute, host, until, world) in [
                (false, "10.0.0.6", -1, 0),
                (false, "10.0.0.6", -1, 0),
                (false, "10.0.0.6", 0, 0),
                (true, "10.0.0.7", NOW + 1, 3),
                (false, "10.0.0.5", -1, 0),
                (false, "10.0.0.5", 0, 0),
                (false, "10.0.0.11", 0, 0),
            ] {
                self.tx(|c| Ok(sanctioned(&ip_sanctions::set(c, mute, host, until, world)?)));
            }
            self.tx(|c| {
                Ok(format!(
                    "{} {}",
                    pairs(&ip_sanctions::holding(c, false, NOW)?),
                    pairs(&ip_sanctions::holding(c, false, NOW + 30_001)?)
                ))
            });
            self.tx(|c| {
                Ok(format!(
                    "{} {} {} {} {}",
                    ip_sanctions::list(c, true)?.join(","),
                    ip_sanctions::add(c, true, "x")?,
                    ip_sanctions::add(c, true, "x")?,
                    ip_sanctions::remove(c, true, "x")?,
                    ip_sanctions::remove(c, true, "x")?
                ))
            });
            self.tx(|c| {
                ip_sanctions::hold(c, true, "y", NOW)?;
                ip_sanctions::hold(c, true, "y", -1)?;
                let a = pairs(&ip_sanctions::held(c, true, NOW)?);
                ip_sanctions::hold(c, true, "y", 0)?;
                Ok(format!("{a} {}", pairs(&ip_sanctions::held(c, true, NOW)?)))
            });
            let cleared =
                ip_sanctions::order(StaffOrder::IpSanctionsCleared(IpSanctionsCleared { mute: true, version: 5 }));
            self.say(message(&cleared.expect("an order")));
            let lifted = ip_sanctions::order(StaffOrder::IpSanctioned(ban(false, "2001:db8::1", NOW, Listed::Removed)));
            self.say(message(&lifted.expect("an order")));

            let lines = std::sync::Mutex::new(Vec::new());
            let log = |l: &str| lines.lock().expect("the lines").push(l.to_string());
            ips.import_files(&root.join("empty"), &log).expect("imported");
            ips.import_files(root, &log).expect("imported");
            ips.import_files(root, &log).expect("imported");
            for l in lines.into_inner().expect("the lines") {
                self.say(format!("log {l}"));
            }
            self.say(held(&ips.held(false, NOW).expect("held")));
            self.say(held(&ips.held(true, NOW).expect("held")));
        }

        // ---- IpSanctions on the memory bus ----
        let memory = MemoryBus::new(Mode::Live);
        let reader = memory.join(2, 1).expect("the memory bus");
        {
            let ips = IpSanctions::new(db.clone(), memory.join(WORLD, INSTANCE).expect("the memory bus"), WORLD);
            self.done(ips.change(ban(true, "10.1.1.1", -1, Listed::Added)));
            self.done(ips.cleared(true));
            self.done(ips.reloaded(true));
            self.done(ips.change(ban(false, "10.1.1.2", NOW + 1, Listed::Untouched)));
            self.arrived(&reader);
            self.exec(
                "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused at commit'; END $$",
            );
            self.exec("CREATE CONSTRAINT TRIGGER refuse AFTER INSERT OR UPDATE ON ip_sanctions DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION refuse()");
            self.done(ips.change(ban(false, "10.1.1.3", -1, Listed::Added)));
            self.exec("DROP TRIGGER refuse ON ip_sanctions");
            self.arrived(&reader);
            self.say(held(&ips.held(false, NOW).expect("held")));
        }

        // ---- WordLists on Postgres's bus ----
        let strings = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        {
            let words = WordLists::new(db.clone(), pg_end.clone(), WORLD);
            self.say(stored(&words.held(Kind::Bad).expect("held")));
            let issuer = || Some("mod one".to_string());
            self.done(words.change(Kind::Bad, vec![], strings(&["foo"]), issuer()));
            self.done(words.change(Kind::Bad, vec![], strings(&["bar", "foo"]), issuer()));
            self.done(words.change(Kind::Bad, strings(&["foo"]), vec![], issuer()));
            self.done(words.change(Kind::Bad, strings(&["nope"]), vec![], issuer()));
            self.done(words.change(Kind::Alert, vec![], strings(&["\"ex\\act\"", "tab\there\u{1}"]), None));
            self.done(words.change(Kind::Good, vec![], strings(&["Mod One"]), Some("Mod One".to_string())));
            for k in Kind::VALUES {
                self.say(stored(&words.held(k).expect("held")));
            }
            let mod_one = self.one("SELECT id FROM accounts WHERE username = 'Mod One'");
            let mod_user = self.one("SELECT user_id FROM accounts WHERE username = 'Mod One'");
            self.tx(|c| {
                word_lists::change(
                    c,
                    0,
                    Kind::Good,
                    &strings(&["Mod One"]),
                    &strings(&["x1"]),
                    Some("op"),
                    Some(mod_one),
                    &[("session", "s1"), ("address", "10.0.0.1")],
                )?;
                word_lists::change(c, 0, Kind::Good, &[], &strings(&["x2"]), Some("op"), None, &[])?;
                word_lists::change_of_user(
                    c,
                    0,
                    Kind::Good,
                    &[],
                    &strings(&["x3"]),
                    Some("web"),
                    None,
                    Some(mod_user),
                    &[("session", "abc")],
                )?;
                Ok(format!("{} {}", word_lists::words(c, Kind::Good)?.join("|"), word_lists::bump(c, Kind::Good)?))
            });
            let changed = word_lists::order(FilterWordsChanged {
                kind: Kind::Bad,
                removed: strings(&["a"]),
                added: strings(&["b", "c"]),
                version: 9,
                world: 2,
            });
            self.say(message(&changed.expect("an order")));

            let lines = std::sync::Mutex::new(Vec::new());
            let log = |l: &str| lines.lock().expect("the lines").push(l.to_string());
            words.import_files(&root.join("empty"), &log).expect("imported");
            words.import_files(root, &log).expect("imported");
            words.import_files(root, &log).expect("imported");
            for l in lines.into_inner().expect("the lines") {
                self.say(format!("log {l}"));
            }
            for k in Kind::VALUES {
                let s = words.held(k).expect("held");
                let first = Stored { words: s.words.iter().take(20).cloned().collect(), version: s.version };
                self.say(format!("{} {}", stored(&first), s.words.len()));
            }
        }

        // ---- WordLists on the memory bus ----
        {
            let words = WordLists::new(db.clone(), memory.join(WORLD, INSTANCE).expect("the memory bus"), WORLD);
            self.done(words.change(Kind::Good, strings(&["x2"]), strings(&["y"]), Some("mod one".to_string())));
            self.done(words.change(Kind::Good, vec![], vec![], None));
            self.arrived(&reader);
        }

        // ---- LoginHistoryRows ----
        let realm = self.one("SELECT id FROM realms WHERE name = 'radium'") as i16;
        let alice =
            self.one("SELECT id FROM characters WHERE account_id = (SELECT id FROM accounts WHERE username = 'Alice')");
        let s1 = Session { seq: 1, login_ms: 1_000_000 };
        let s2 = Session { seq: 2, login_ms: 2_000_000 };
        let s3 = Session { seq: 3, login_ms: 3_000_000 };
        let lan = || client(Some("::ffff:10.1.2.3"));
        let not_an_address = || bare(Some("not an address"), 1, 177);
        self.write(
            realm,
            vec![
                open(s1, alice, "Alice", lan(), false, 64, at(120)),
                close(s1, 1_060_000, End::Logout, None, at(121)),
                open(s2, alice, "Alice", lan(), true, 64, at(121)),
                refused(1_500_000, "ALICE", alice, lan(), false, 3),
                refused(1_600_000, "nobody\0", 0, not_an_address(), false, 7),
                refused(1_700_000, "mod one", 0, six(), true, 99),
            ],
        );
        self.write(realm, vec![open(s1, alice, "Alice", lan(), false, 64, at(120))]);
        self.write(
            realm,
            vec![
                close(s2, 1_999_000, End::ConnectionLost, Some("detail\0"), None),
                close(Session { seq: 9, login_ms: 9 }, 10, End::Kicked, None, at(1)),
            ],
        );
        self.write(
            realm,
            vec![open(Session { seq: 4, login_ms: 4_000_000 }, 999_999, "Gone", not_an_address(), false, 64, None)],
        );
        self.write(
            realm,
            vec![
                close(s3, 3_500_000, End::Idle, Some("early"), None),
                open(s3, alice, "First", lan(), false, 64, None),
                refused(3_100_000, "a", 0, six(), false, 0),
                open(s3, alice, "Second", six(), true, 25, at(5)),
                close(s3, 2_900_000, End::ServerStop, None, at(6)),
                refused(3_200_000, "b", alice, not_an_address(), false, 24),
                close(s3, 3_600_000, End::Error, Some("last"), at(7)),
                refused(3_300_000, "c", 0, lan(), true, 14),
            ],
        );
        self.write(realm, vec![refused(4_000_000, "no ip", 0, bare(None, 1, 1), false, 3)]);
        for ip in [
            Some("::ffff:10.1.2.3"),
            Some("2001:db8::1"),
            Some("fe80::1%eth0"),
            Some("[2001:db8::1]"),
            Some("localhost"),
            Some(""),
            None,
            Some("1.2.3"),
            Some("16909060"),
            Some("010.1.2.3"),
            Some("1.2.3.4.5"),
            Some("256.1.1.1"),
            Some("1.2.65535"),
            Some("::1.2.3.4"),
            Some("::ffff:1.2.3"),
            Some("[[::1]]"),
            Some("1:2:3:4:5:6:7:8:9"),
            Some("::"),
            Some("1::"),
            Some("1:::2"),
            Some("0x7f.0.0.1"),
            Some("\u{ff11}.2.3.4"),
            Some("1.2.3.4%x"),
            Some("["),
            Some("[]"),
            Some("::ffff:0a01:0203"),
            Some("1:2:3:4:5:6:1.2.3.4"),
            Some("1:2:3:4:5:6:7:1.2.3.4"),
            Some(":1::2"),
            Some("1::2:"),
            Some("00001::"),
            Some("ABCD::EF"),
            Some("%eth0"),
            Some("1.2.3.4]"),
        ] {
            let net = ip.and_then(login_history_rows::net);
            self.say(format!("net {} {}", ip.unwrap_or("null"), net.as_deref().unwrap_or("null")));
        }
    }
}

/// The data root both sides import from: a file of each kind, with lines upstream's loads keep and pass over.
fn data_root(dir: &Path) -> PathBuf {
    let root = dir.join("root");
    std::fs::create_dir_all(root.join("empty")).expect("the data root");
    std::fs::write(
        root.join("ipbans.txt"),
        "10.0.0.2\n 10.0.0.3 \n\n10.0.0.4\n10.0.0.3\n2001:db8::1\n2001:DB8:0:0:0:0:0:2\r\n\u{2003}\n\u{a0}nbsp\u{85}10.0.0.12\u{2028}10.0.0.13\u{b}10.0.0.14",
    )
    .expect("written");
    let mut mutes = b"10.9.9.9\r\n10.1.1.1\n\xff\xfe x\n".to_vec();
    mutes.extend_from_slice("\u{1}10.9.9.8\u{1f}\n".as_bytes());
    std::fs::write(root.join("ipmutes.txt"), mutes).expect("written");
    std::fs::write(
        root.join("badwords.txt"),
        "Foo\nab\nbar\nfoo\nQux\n\u{130}stanbul\n\u{3a3}\u{391}\u{3a3}\nab\u{10400}\nFOO\n",
    )
    .expect("written");
    std::fs::write(root.join("goodwords.txt"), b"ok word\n\xff\n").expect("written");
    let mut alerts = String::from("\"exact\"\n");
    for i in 0..1_002 {
        alerts.push_str(&format!("alert{i:04}\n"));
    }
    alerts.push_str("alert0001\n");
    std::fs::write(root.join("alertwords.txt"), alerts).expect("written");
    root
}

fn rows_of(db: &Database, without: &[(&str, &str)]) -> Vec<String> {
    let mut out = Vec::new();
    for table in rows::tables_text(db, without).expect("the rows read") {
        out.push(format!("{} ({})", table.name, table.columns.join(",")));
        out.extend(table.lines.into_iter().map(|l| format!("{}\t{l}", table.name)));
    }
    out
}

/// The first line that differs between `java` and `rust`, as text for a failure.
fn first_difference(what: &str, java: &[String], rust: &[String]) -> Option<String> {
    for i in 0..java.len().max(rust.len()) {
        let (j, r) = (java.get(i), rust.get(i));
        if j != r {
            return Some(format!(
                "{what}: line {} of {} (java) and {} (rust) differs:\n  java: {}\n  rust: {}",
                i + 1,
                java.len(),
                rust.len(),
                j.map_or("<end>", |s| s.as_str()),
                r.map_or("<end>", |s| s.as_str())
            ));
        }
    }
    None
}

// ---- the statements, read as tests/parity.rs reads them ----

/// A statement the server logged: the connection's application name, the text, and its parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Statement {
    application: String,
    text: String,
    parameters: Vec<String>,
}

/// A logged parameter's text as either driver's sending reads back: a boolean, a number and an array's elements
/// each in one form, whichever of the text and the binary format carried it.
fn canonical(value: &str) -> String {
    if value.starts_with('{') && value.ends_with('}') {
        return format!(
            "{{{}}}",
            elements(&value[1..value.len() - 1]).iter().map(|e| canonical(e)).collect::<Vec<_>>().join(",")
        );
    }
    match value {
        "TRUE" | "true" | "t" | "1" => return "t|1".to_string(),
        "FALSE" | "false" | "f" | "0" => return "f|0".to_string(),
        _ => {}
    }
    if value.contains('.')
        && let Ok(number) = value.parse::<f64>()
    {
        return format!("{number}");
    }
    value.to_string()
}

/// An array literal's elements, their quotes taken off: the JDBC driver quotes where the server's own text does not.
fn elements(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut element = String::new();
    let mut any = false;
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                any = true;
                while let Some(quoted) = chars.next() {
                    match quoted {
                        '\\' => element.extend(chars.next()),
                        '"' => break,
                        other => element.push(other),
                    }
                }
            }
            ',' => {
                out.push(std::mem::take(&mut element));
                any = false;
            }
            other => {
                any = true;
                element.push(other);
            }
        }
    }
    if any || !out.is_empty() {
        out.push(element);
    }
    out
}

/// `Parameters: $1 = 'a', $2 = NULL` as each parameter's canonical text.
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
            out.push(canonical(&value));
            rest = &quoted[end..];
        } else {
            out.push("NULL".to_string());
        }
    }
    out
}

/// The statements the server logged on `database`, in order.
fn statements(log: &str, database: &str) -> Vec<Statement> {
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
    for (db, application, message) in records {
        if db != database {
            continue;
        }
        if let Some(statement) = message.strip_prefix("LOG:  ") {
            let text = if let Some(simple) = statement.strip_prefix("statement: ") {
                simple
            } else if let Some(executed) = statement.strip_prefix("execute ") {
                executed.split_once(": ").map_or("", |named| named.1)
            } else {
                continue;
            };
            out.push(Statement { application, text: text.to_string(), parameters: Vec::new() });
        } else if let Some(detail) = message.strip_prefix("DETAIL:  ")
            && let Some(bound) = detail.strip_prefix("Parameters: ").or_else(|| detail.strip_prefix("parameters: "))
            && let Some(last) = out.last_mut()
        {
            last.parameters = parameters(bound);
        }
    }
    out
}

#[test]
fn the_rest_of_the_store_is_the_java_stores() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures: Vec<String> = Vec::new();
    let dir = std::env::temp_dir().join(format!("fastrsc-store-rest-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = data_root(&dir);

    // The script, by the Java classes and then by the Rust ones.
    let seeded =
        java_side(&jar, &["seed", &host, "postgres", root.to_str().expect("a path"), dir.to_str().expect("a path")])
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

    let scratch =
        database::scratch(&config(&pg, "postgres", "fastrsc rest parity"), "rrest").expect("a scratch database");
    let rust_database = scratch.database.clone();
    let db =
        Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens");
    let mut script =
        Script { pg_target: pg.target(&rust_database, "fastrsc test"), db: db.clone(), answers: Vec::new() };
    script.run(&root);
    db.close();
    println!("script: {} answers by the Java classes, {} by the Rust ones", java_answers.len(), script.answers.len());
    failures.extend(first_difference("the answers", &java_answers, &script.answers));

    // Every table's rows as text. Left out: when a row was written, the database's clock.
    let clock = [
        ("bus_messages", "posted_at"),
        ("staff_actions", "at"),
        ("ip_sanction_imports", "imported_at"),
        ("filter_word_imports", "imported_at"),
    ];
    let java_db = Database::reader(config(&pg, &java_database, "fastrsc test"));
    let rust_db = Database::reader(config(&pg, &rust_database, "fastrsc test"));
    let (java_rows, rust_rows) = (rows_of(&java_db, &clock), rows_of(&rust_db, &clock));
    println!("rows: {} lines of every table's rows in java's database, {} in rust's", java_rows.len(), rust_rows.len());
    failures.extend(first_difference("the tables' rows", &java_rows, &rust_rows));
    java_db.close();
    rust_db.close();

    // The statements. Left out: the JDBC driver's and its pool's own at a connection's start and when one is lent,
    // and the test's own connection.
    let log = pg.statements();
    let ours = |s: &Statement| {
        !s.text.is_empty()
            && s.text != "SHOW TRANSACTION ISOLATION LEVEL"
            && !s.text.starts_with("SET extra_float_digits")
            && !s.text.starts_with("SET application_name")
            && s.application != "fastrsc test"
    };
    let java_statements: Vec<Statement> = statements(&log, &java_database).into_iter().filter(ours).collect();
    let rust_statements: Vec<Statement> = statements(&log, &rust_database).into_iter().filter(ours).collect();
    println!("statements: {} by the Java classes, {} by the Rust ones", java_statements.len(), rust_statements.len());
    let keep = std::env::var("FASTRSC_KEEP_STATEMENTS").is_ok();
    if keep {
        let show = |all: &[Statement]| all.iter().map(|s| format!("{s:?}")).collect::<Vec<_>>().join("\n");
        std::fs::write(dir.join("java.statements"), show(&java_statements)).expect("written");
        std::fs::write(dir.join("rust.statements"), show(&rust_statements)).expect("written");
        std::fs::write(dir.join("rust.answers"), script.answers.join("\n")).expect("written");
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
