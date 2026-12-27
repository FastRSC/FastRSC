//! The Rust deployment's bus, heartbeat, world registry and partitions' upkeep against the Java one's, on one Postgres:
//! tests/parity/BusParity.java runs a script through the Java deployment on a scratch database, this test runs the
//! same script through the Rust one on another, and each answer and each statement the server logged on each
//! database, in order with its parameters, must be the same.

mod common;

use common::Postgres;
use fastrsc_backbone::bus::pg_bus::{self, PgBus};
use fastrsc_backbone::bus::{Delivery, EVERY_WORLD, Message, Mode, Snapshot};
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::{Deployment, Node};
use fastrsc_backbone::partitions::{self, DAY, Pass};
use fastrsc_backbone::sql::Conn;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// 2026-11-18 (UTC), as the game clock's seconds count days.
const D: i64 = 20_775;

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
            out.push(Statement {
                application: common::role(&application),
                text: text.to_string(),
                parameters: Vec::new(),
            });
        } else if let Some(detail) = message.strip_prefix("DETAIL:  ")
            && let Some(bound) = detail.strip_prefix("Parameters: ").or_else(|| detail.strip_prefix("parameters: "))
            && let Some(last) = out.last_mut()
        {
            last.parameters = parameters(bound);
        }
    }
    out
}

/// Ours: not the JDBC driver's and its pool's own at a connection's start and when one is lent (its settings, the
/// isolation level read, the empty query that tests it), nor the test's. A new map token key's secret is drawn at
/// random by Java and given by the test here: its value is left out.
fn ours(log: &str, database: &str) -> Vec<Statement> {
    statements(log, database)
        .into_iter()
        .filter(|s| {
            !s.text.is_empty()
                && s.text != "SHOW TRANSACTION ISOLATION LEVEL"
                && !s.text.starts_with("SET extra_float_digits")
                && !s.text.starts_with("SET application_name")
                && s.application != "fastrsc test"
        })
        .map(|mut s| {
            if s.text.starts_with("INSERT INTO map_token_keys") {
                s.parameters = vec!["<secret>".to_string(); s.parameters.len()];
            }
            s
        })
        .collect()
}

// ---- the script ----

fn list<T: std::fmt::Display>(v: &[T]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

fn text(to: i32, s: &str) -> Message {
    Message::of(to, 7, s.as_bytes().to_vec())
}

fn message(m: &Message) -> String {
    let key = m.key.map_or("-".to_string(), |k| {
        format!("{}/{}@{}{}", k.key, k.scope, k.epoch, if k.retire { " retire" } else { "" })
    });
    format!("{} {}/{}>{} kind {} {key} [{}]", m.id, m.from, m.instance, m.to, m.kind, String::from_utf8_lossy(&m.body))
}

fn state(s: &Snapshot) -> String {
    format!("head {} {}", s.head, list(&s.state.iter().map(message).collect::<Vec<_>>()))
}

fn pass(p: &Pass) -> String {
    format!(
        "pass ran {} made {} indexed {} dropped {} closed {}",
        p.ran,
        list(&p.made),
        list(&p.indexed),
        list(&p.dropped),
        p.closed
    )
}

struct Script {
    out: Vec<String>,
}

impl Script {
    fn arrived(&mut self, name: &str, w: &Node) {
        let got: Vec<String> = w
            .endpoint
            .arrived()
            .iter()
            .map(|d| match d {
                Delivery::Received(m) => message(m),
                Delivery::WorldDown { world, instance } => format!("down {world}/{instance}"),
                Delivery::Resync(s) => format!("resync {}", state(s)),
            })
            .collect();
        self.out.push(format!("arrived {name} {} through {}", list(&got), w.endpoint.read_through()));
    }

    fn line(&mut self, s: String) {
        self.out.push(s);
    }
}

fn step(worlds: &[&Node]) {
    for w in worlds {
        w.endpoint.flush().join().expect("flushed");
    }
    for w in worlds {
        w.endpoint.catch_up().join().expect("caught up");
    }
}

fn links(d: &Deployment) -> String {
    let links = d.links().expect("the links");
    format!("{{{}}}", links.iter().map(|(n, l)| format!("{n}={l}")).collect::<Vec<_>>().join(", "))
}

fn reaped(r: Vec<i32>) -> String {
    list(&r)
}

/// BusParity.java's script, through the Rust deployment.
fn script(db: Database, exec: &mut dyn FnMut(&str)) -> Vec<String> {
    let mut s = Script { out: Vec::new() };
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
    let d = Deployment::new(db.clone(), bus, Duration::from_secs(30), Duration::from_secs(600));
    d.define_realm("radium").expect("radium");
    d.define_realm("kimchi").expect("kimchi");
    let one = d.register(1, "One", "radium", false).expect("one");
    let two = d.register(2, "Two", "radium", false).expect("two");
    let three = d.register(3, "Three", "kimchi", false).expect("three");
    s.line(format!(
        "instances {} {} {} realms {} {}",
        one.instance, two.instance, three.instance, one.realm_id, three.realm_id
    ));
    s.line(format!("joined three {}", state(three.endpoint.joined())));

    one.endpoint.post(text(EVERY_WORLD, "a1"));
    two.endpoint.post(text(1, "b1 to one"));
    one.endpoint.post(text(EVERY_WORLD, "k5 epoch 2").keyed(5, 0, 2, false));
    two.endpoint.post(text(EVERY_WORLD, "k5 epoch 1").keyed(5, 0, 1, false));
    two.endpoint.post(text(EVERY_WORLD, "k7").keyed(7, 0, 1, false));
    two.endpoint.post(text(EVERY_WORLD, "k7 retired").keyed(7, 0, 1, true));
    one.endpoint.post(text(EVERY_WORLD, "k5 scope 2").keyed(5, 2, 1, false));
    three.endpoint.post(text(2, "c1 to two"));
    step(&[&one, &two, &three]);
    s.arrived("one", &one);
    s.arrived("two", &two);
    s.arrived("three", &three);

    let within = db.tx(|c| Ok(d.bus().announce_within(c, &text(EVERY_WORLD, "imported"))?)).expect("announced");
    s.line(format!("announced within {within}"));
    let posted = db
        .tx(|c| Ok(three.endpoint.post_within(c, &text(EVERY_WORLD, "c2 within").keyed(9, 0, 1, false))?))
        .expect("posted");
    s.line(format!("posted within {posted}"));
    step(&[&one, &two, &three]);
    s.arrived("one", &one);
    s.arrived("two", &two);
    s.arrived("three", &three);

    d.link(1, one.instance, "link one").expect("linked");
    d.link(2, one.instance, "not two's instance").expect("linked");
    s.line(format!("links {}", links(&d)));
    let key = d.map_token_key(&|| [7u8; 32]).expect("a key");
    s.line(format!("map key {} of {} bytes", key.id, key.secret.len()));
    s.line(format!(
        "map secret {} none {}",
        d.map_token_secret(key.id).expect("the secret").as_deref() == Some(&key.secret[..]),
        d.map_token_secret(key.id + 1).expect("no secret").is_none()
    ));
    let again = d.map_token_key(&|| [8u8; 32]).expect("a key");
    s.line(format!("map key again {} {}", again.id, again.secret == key.secret));

    exec("UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1");
    s.line(format!("two reaped {}", reaped(two.heartbeat().expect("a beat"))));
    one.endpoint.post(text(EVERY_WORLD, "from the grave"));
    step(&[&one, &two, &three]);
    s.line(format!(
        "one fenced {} {} {}",
        one.endpoint.fenced(),
        reaped(one.heartbeat().expect("a beat")),
        one.fenced()
    ));
    s.arrived("two", &two);
    s.arrived("three", &three);
    s.line(format!("three reaped {}", reaped(three.heartbeat().expect("a beat"))));

    let four = d.register(4, "Four", "radium", false).expect("four");
    s.line(format!("joined four {}", state(four.endpoint.joined())));
    match d.register(2, "Two", "radium", false) {
        Ok(_) => s.line("two registered again".to_string()),
        Err(_) => s.line("two refused".to_string()),
    }
    let two_again = d.register(2, "Two again", "radium", true).expect("two again");
    s.line(format!(
        "two taken over {} joined {}",
        two_again.instance != two.instance,
        state(two_again.endpoint.joined())
    ));
    s.line(format!("old two beat {} fenced {}", reaped(two.heartbeat().expect("a beat")), two.fenced()));
    two_again.endpoint.post(text(EVERY_WORLD, "two again"));
    step(&[&two_again, &three, &four]);
    s.arrived("two again", &two_again);
    s.arrived("three", &three);
    s.arrived("four", &four);

    two_again.endpoint.post(text(EVERY_WORLD, "before the pruning"));
    two_again.endpoint.post(text(EVERY_WORLD, "k11").keyed(11, 0, 1, false));
    two_again.endpoint.flush().join().expect("flushed");
    three.endpoint.catch_up().join().expect("caught up");
    s.arrived("three", &three);
    exec("UPDATE bus_messages SET posted_at = now() - interval '1 hour'");
    {
        let mut c = db.connection().expect("a connection");
        s.line(format!("pruned {}", pg_bus::prune(&mut c, Duration::from_secs(600)).expect("pruned")));
        c.commit().expect("committed");
    }
    three.endpoint.post(text(EVERY_WORLD, "after the pruning"));
    three.endpoint.flush().join().expect("flushed");
    four.endpoint.catch_up().join().expect("caught up");
    s.arrived("four", &four);
    two_again.endpoint.catch_up().join().expect("caught up");
    s.arrived("two again", &two_again);
    s.line(format!("four fenced {}", four.endpoint.fenced()));

    let logged = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = logged.clone();
    let log = move |line: &str| into.lock().expect("the log").push(line.to_string());
    for day in [D - 1, D, D + 3] {
        let p = partitions::upkeep(&db, Some(day * DAY + DAY / 2), Some(2), Some(200), &log).expect("a pass");
        s.line(pass(&p));
    }
    s.line(pass(&partitions::upkeep(&db, None, None, None, &log).expect("a pass")));
    s.line(format!("partitions logged {}", list(&logged.lock().expect("the log"))));

    four.close();
    two_again.close();
    two.close();
    three.close();
    one.close();
    s.line(format!("links {}", links(&d)));
    d.close();
    s.out
}

/// Runs tests/parity/BusParity.java on the server's jar; its standard output.
fn java_side(java: &Path, jar: &Path, host: &str) -> String {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/BusParity.java");
    let ran = Command::new(java)
        .arg("-Duser.timezone=UTC")
        .arg("-cp")
        .arg(jar)
        .arg(source)
        .args([host, "postgres"])
        .output()
        .expect("java runs");
    assert!(
        ran.status.success(),
        "BusParity.java failed:\n{}\n{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8(ran.stdout).expect("UTF-8")
}

#[test]
fn the_bus_and_the_world_registry_are_the_java_ones() {
    let (Some(bin), Some(jar)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let mut failures = Vec::new();

    let java = java_side(&common::java(), &jar, &host);
    let mut lines = java.lines();
    let java_database = lines
        .next()
        .and_then(|l| l.strip_prefix("database "))
        .unwrap_or_else(|| panic!("the Java script named no database:\n{java}"))
        .to_string();
    let java_answers: Vec<String> = lines.map(str::to_string).collect();

    let server = Config::of(&host, "postgres", "postgres", None, "fastrsc parity").with_pool(4);
    let scratch = database::scratch(&server, "rbus").expect("a scratch database");
    let rust_database = scratch.database.clone();
    let db =
        Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens");
    let mut test = Conn::connect(&pg.target(&rust_database, "fastrsc test")).expect("a connection");
    test.set_auto_commit(true).expect("auto-commit");
    let rust_answers = script(db, &mut |sql| test.script(sql).unwrap_or_else(|e| panic!("{sql}: {e:?}")));
    drop(test);

    println!("answers: {} by the Java deployment, {} by the Rust one", java_answers.len(), rust_answers.len());
    for i in 0..java_answers.len().max(rust_answers.len()) {
        let (j, r) = (java_answers.get(i), rust_answers.get(i));
        if j != r {
            failures.push(format!(
                "answer {}: java [{}] rust [{}]",
                i + 1,
                j.map_or("<end>", |s| s),
                r.map_or("<end>", |s| s)
            ));
            break;
        }
    }

    let log = pg.statements();
    let (java_statements, rust_statements) = (ours(&log, &java_database), ours(&log, &rust_database));
    println!("statements: {} by the Java deployment, {} by the Rust one", java_statements.len(), rust_statements.len());
    let differing = (0..java_statements.len().max(rust_statements.len()))
        .filter(|&i| java_statements.get(i) != rust_statements.get(i))
        .count();
    println!("statements: {differing} at a place where the other's differs");
    if let Some(i) = (0..java_statements.len().max(rust_statements.len()))
        .find(|&i| java_statements.get(i) != rust_statements.get(i))
    {
        let around = |all: &[Statement]| {
            all[i.saturating_sub(3)..(i + 3).min(all.len())]
                .iter()
                .map(|s| format!("  {s:?}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let dir = std::env::temp_dir().join(format!("fastrsc-bus-parity-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let show = |all: &[Statement]| all.iter().map(|s| format!("{s:?}\n")).collect::<String>();
        std::fs::write(dir.join("java.statements"), show(&java_statements)).expect("written");
        std::fs::write(dir.join("rust.statements"), show(&rust_statements)).expect("written");
        failures.push(format!(
            "statement {} differs (each side's in {}):\njava:\n{}\nrust:\n{}",
            i + 1,
            dir.display(),
            around(&java_statements),
            around(&rust_statements)
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
