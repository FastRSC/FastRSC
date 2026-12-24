//! A mixed deployment: world 1 a Java process (tests/mixed/MixedWorld.java, on the server's jar), world 2 the Rust
//! deployment's, one database and one bus in it, stepped. Each posts messages of several kinds, a keyed presence and
//! its retire; each reads the other's in the bus's one order, byte for byte what its own side writes for the same
//! values, and reads them back as those bytes; each side's heartbeat reaps a stale world of the other's, whose
//! world-down the other reads.

mod common;

use common::Postgres;
use fastrsc_backbone::bus::pg_bus::{self, PgBus};
use fastrsc_backbone::bus::{Delivery, EVERY_WORLD, Message, Mode};
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::social::wire::{self, Account, ClanMessage, Presence, Staff};
use fastrsc_backbone::sql::Conn;
use fastrsc_server::social::clan_op::ClanOp;
use fastrsc_server::social::notice::Notice;
use fastrsc_server::social::staff_order::{StaffOrder, Told};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn presence(world: i32, name: &str, hash: i64) -> Vec<u8> {
    wire::presence(&Presence {
        hash,
        epoch: 1,
        world,
        instance: 0,
        world_name: format!("World {world}"),
        username: name.to_string(),
        former_name: String::new(),
        block_private: 0,
        r#mod: false,
        elevated: false,
        icon: 0,
        index: world,
        friends: vec![hash + 1],
        ignores: Vec::new(),
        clans: true,
        realm: 1,
    })
    .expect("a presence")
}

/// World `world`'s messages, as MixedWorld.java's `posts` makes them: `other` is the other world; the last retires
/// the first.
fn posts(world: i32, other: i32, name: &str, hash: i64) -> Vec<Message> {
    let s = |v: &str| v.to_string();
    vec![
        Message::of(EVERY_WORLD, wire::PRESENCE, presence(world, name, hash)).keyed(hash, 1, 1, false),
        Message::of(
            EVERY_WORLD,
            wire::NOTICE_ALL,
            wire::notice(0, &Notice::LoggedIn { username_hash: hash }).expect("a notice"),
        ),
        Message::of(
            other,
            wire::NOTICE_ONE,
            wire::notice(
                hash + 1,
                &Notice::PrivateMessage {
                    from: hash,
                    from_name: s(name),
                    from_icon: 2,
                    message: format!("hi é😀 from {name}"),
                    from_icon_authentic: 3,
                    from_world: world,
                },
            )
            .expect("a notice"),
        ),
        Message::of(
            EVERY_WORLD,
            wire::CLAN,
            wire::clan(&ClanMessage {
                op: ClanOp::Create {
                    clan: world,
                    name: format!("Clan {name}"),
                    tag: format!("T{world}"),
                    leader: s(name),
                },
                accepted: true,
                clan: world,
                version: 1,
            })
            .expect("a clan message"),
        ),
        Message::of(
            EVERY_WORLD,
            wire::ACCOUNT,
            wire::account(&Account {
                realm: s("radium"),
                username: s(name),
                former_name: String::new(),
                group_id: world,
            })
            .expect("an account"),
        ),
        Message::of(
            EVERY_WORLD,
            wire::STAFF,
            wire::staff(&Staff {
                realm: s("radium"),
                order: StaffOrder::Told(Told { username: s(name), lines: vec![format!("line 😀 {world}")] }),
            })
            .expect("a staff order"),
        ),
        wire::map_yield(other, name).expect("a map yield"),
        Message::of(EVERY_WORLD, wire::PRESENCE, presence(world, name, hash)).keyed(hash, 1, 1, true),
    ]
}

/// What this side reads of `m`, written again.
fn again(m: &Message) -> Vec<u8> {
    let b = &m.body;
    match m.kind {
        wire::PRESENCE => wire::presence(&wire::read_presence(b).expect("a presence")).expect("written"),
        wire::NOTICE_ALL | wire::NOTICE_ONE => {
            wire::notice(wire::notice_to(b).expect("a recipient"), &wire::read_notice(b).expect("a notice"))
                .expect("written")
        }
        wire::CLAN => wire::clan(&wire::read_clan(b).expect("a clan message")).expect("written"),
        wire::ACCOUNT => wire::account(&wire::read_account(b).expect("an account")).expect("written"),
        wire::STAFF => wire::staff(&wire::read_staff(b).expect("a staff order")).expect("written"),
        wire::MAP_YIELD => wire::map_yield(m.to, &wire::read_map_yield(b).expect("a name")).expect("written").body,
        _ => b.clone(),
    }
}

/// The Java world: its commands in, its answers out.
struct Java {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Java {
    fn start(host: &str, database: &str) -> (Java, i64) {
        let (Some(jar), java) = (common::server_jar(), common::java()) else { unreachable!("checked by the test") };
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mixed/MixedWorld.java");
        let mut child = Command::new(java)
            .arg("-Duser.timezone=UTC")
            .arg("-cp")
            .arg(jar)
            .arg(source)
            .args([host, "postgres", database])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("java runs");
        let input = child.stdin.take().expect("its input");
        let output = BufReader::new(child.stdout.take().expect("its output"));
        let mut java = Java { child, input, output };
        let ready = java.answer();
        let instance = ready
            .first()
            .and_then(|l| l.strip_prefix("ready "))
            .unwrap_or_else(|| panic!("the Java world did not start: {ready:?}"))
            .parse()
            .expect("an instance");
        (java, instance)
    }

    fn answer(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).expect("the Java world's answer") > 0,
                "the Java world ended: {out:?}"
            );
            let line = line.trim_end().to_string();
            if line == "end" {
                return out;
            }
            out.push(line);
        }
    }

    fn run(&mut self, command: &str) -> Vec<String> {
        writeln!(self.input, "{command}").expect("a command");
        self.input.flush().expect("sent");
        let out = self.answer();
        assert!(!out.iter().any(|l| l.starts_with("unknown ")), "{out:?}");
        out
    }
}

impl Drop for Java {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A delivery of the Rust world's as MixedWorld.java writes its own, the check of its body against `theirs` (world
/// 1's posts, in order) left to the caller.
fn shown(d: &Delivery) -> String {
    match d {
        Delivery::Received(m) => {
            let key = m.key.map_or("-".to_string(), |k| {
                format!("{}/{}@{}{}", k.key, k.scope, k.epoch, if k.retire { "/retire" } else { "" })
            });
            format!("msg {} {} {} {} {} {} {key}", m.id, m.from, m.instance, m.to, m.kind, hex(&m.body))
        }
        Delivery::WorldDown { world, instance } => format!("down {world} {instance}"),
        Delivery::Resync(s) => format!("resync {}", s.head),
    }
}

#[test]
fn a_java_world_and_a_rust_world_share_one_bus() {
    let (Some(bin), Some(_)) = (common::pg_bin(), common::server_jar()) else {
        return;
    };
    let pg = Postgres::start(&bin);
    let host = pg.host();
    let server = Config::of(&host, "postgres", "postgres", None, "mixed rust").with_pool(4);
    let scratch = database::scratch(&server, "rmixed").expect("a scratch database");
    let name = scratch.database.clone();
    let db =
        Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens");
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
    let d = Deployment::new(db.clone(), bus, Duration::from_secs(30), Duration::from_secs(600));
    d.define_realm("radium").expect("radium");
    let mut test = Conn::connect(&pg.target(&name, "fastrsc test")).expect("a connection");
    test.set_auto_commit(true).expect("auto-commit");
    let mut exec = |sql: &str| test.script(sql).unwrap_or_else(|e| panic!("{sql}: {e:?}"));

    let (mut java, java_instance) = Java::start(&host, &name);
    let two = d.register(2, "Two", "radium", false).expect("two");
    assert_ne!(two.instance, java_instance);
    let mine = posts(2, 1, "Bob", 222);
    let theirs = posts(1, 2, "Alice", 111);

    // Each world's messages; world 1's written first, then world 2's, then an import.
    java.run("post");
    for m in &mine[..mine.len() - 1] {
        two.endpoint.post(m.clone());
    }
    java.run("flush");
    two.endpoint.flush().join().expect("flushed");
    let within =
        db.tx(|c| Ok(d.bus().announce_within(c, &Message::of(EVERY_WORLD, wire::ACCOUNT, mine[4].body.clone()))?));
    assert!(within.expect("announced"));
    java.run("catchup");
    two.endpoint.catch_up().join().expect("caught up");

    // What world 2 read: world 1's seven, in the order world 1 posted them, each the bytes Rust writes for it and read
    // back as those; then the import.
    let read = two.endpoint.arrived();
    let shown_here: Vec<String> = read.iter().map(shown).collect();
    assert_eq!(read.len(), 8, "{shown_here:#?}");
    let mut ids = Vec::new();
    for (i, delivery) in read.iter().enumerate() {
        let Delivery::Received(m) = delivery else { panic!("a message: {shown_here:#?}") };
        ids.push(m.id);
        if i < 7 {
            let expected = &theirs[i];
            assert_eq!(
                (m.from, m.instance, m.to, m.kind),
                (1, java_instance, expected.to, expected.kind),
                "{}",
                shown_here[i]
            );
            assert_eq!(m.key, expected.key, "{}", shown_here[i]);
            assert_eq!(hex(&m.body), hex(&expected.body), "world 1's message {i}: the bytes Rust writes for it");
            assert_eq!(hex(&again(m)), hex(&m.body), "world 1's message {i}: read and written again");
        } else {
            assert_eq!((m.from, m.instance, m.to), (0, 0, EVERY_WORLD), "the import: {}", shown_here[i]);
        }
    }
    assert!(ids.windows(2).all(|w| w[0] < w[1]), "{ids:?}");

    // What world 1 read: world 2's seven, each the bytes Java writes for it and read back as those, in the order
    // world 2 posted them; then the import, at the same place in the one order.
    let read_there = java.run("arrived");
    assert_eq!(read_there.len(), 8, "{read_there:#?}");
    let mut their_ids = Vec::new();
    for (i, line) in read_there.iter().enumerate() {
        let f: Vec<&str> = line.split(' ').collect();
        assert_eq!(f[0], "msg", "{line}");
        their_ids.push(f[1].parse::<i64>().expect("an id"));
        if i < 7 {
            let m = &mine[i];
            let key = m.key.map_or("-".to_string(), |k| format!("{}/{}@{}", k.key, k.scope, k.epoch));
            assert_eq!(
                &f[2..10],
                [
                    "2",
                    &two.instance.to_string(),
                    &m.to.to_string(),
                    &m.kind.to_string(),
                    &hex(&m.body),
                    &key,
                    "same",
                    "again"
                ],
                "world 2's message {i} as world 1 read it"
            );
        } else {
            assert_eq!(&f[2..5], ["0", "0", "0"], "the import as world 1 read it: {line}");
            assert_eq!(f[1].parse::<i64>().expect("an id"), ids[7], "the import's place in the order");
            assert_eq!(f[6], hex(&mine[4].body));
        }
    }
    assert!(their_ids.windows(2).all(|w| w[0] < w[1]), "{their_ids:?}");
    assert!(ids[6] < their_ids[0], "world 1's batch, written first, is before world 2's: {ids:?} {their_ids:?}");

    // The keyed presences as the bus keeps them for a world that joins: one each, its writer's bytes.
    let kept = |db: &Database| {
        let mut c = db.connection().expect("a connection");
        let s = pg_bus::snapshot(&mut c).expect("a snapshot");
        c.rollback().expect("rolled back");
        s.state.iter().map(|m| (m.from, m.key.expect("a key").key, hex(&m.body))).collect::<Vec<_>>()
    };
    assert_eq!(kept(&db), vec![(1, 111, hex(&presence(1, "Alice", 111))), (2, 222, hex(&presence(2, "Bob", 222)))]);

    // Each retires its presence.
    java.run("retire");
    two.endpoint.post(mine[7].clone());
    java.run("flush");
    two.endpoint.flush().join().expect("flushed");
    java.run("catchup");
    two.endpoint.catch_up().join().expect("caught up");
    let read = two.endpoint.arrived();
    assert_eq!(read.len(), 1);
    let Delivery::Received(m) = &read[0] else { panic!("the retire") };
    assert_eq!((m.from, m.key, hex(&m.body)), (1, theirs[7].key, hex(&theirs[7].body)));
    let read_there = java.run("arrived");
    assert_eq!(read_there.len(), 1, "{read_there:?}");
    assert!(read_there[0].ends_with(&format!("{} 222/1@1/retire same again", hex(&mine[7].body))), "{}", read_there[0]);
    assert_eq!(kept(&db), Vec::new(), "a retired presence is kept no more");

    // World 1's heartbeat reaps a stale world of Rust's: world 2 reads its world-down, as world 1 does, the reaper;
    // the world declared down writes no more.
    let three = d.register(3, "Three", "radium", false).expect("three");
    exec("UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 3");
    assert_eq!(java.run("beat"), ["reaped [3]"]);
    java.run("catchup");
    two.endpoint.catch_up().join().expect("caught up");
    assert_eq!(
        two.endpoint.arrived(),
        vec![Delivery::WorldDown { world: 3, instance: three.instance }],
        "world 1's world-down of world 3"
    );
    assert_eq!(java.run("arrived"), [format!("down 3 {}", three.instance)]);
    three.endpoint.post(Message::of(EVERY_WORLD, 7, b"from the grave".to_vec()));
    three.endpoint.flush().join().expect("flushed");
    assert!(three.endpoint.fenced() && three.fenced());
    java.run("catchup");
    assert_eq!(java.run("arrived"), Vec::<String>::new());

    // World 2's heartbeat reaps world 1: world 2 reads the world-down; world 1 writes no more.
    exec("UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1");
    assert_eq!(two.heartbeat().expect("a beat"), vec![1]);
    java.run("catchup");
    two.endpoint.catch_up().join().expect("caught up");
    assert_eq!(two.endpoint.arrived(), vec![Delivery::WorldDown { world: 1, instance: java_instance }]);
    assert_eq!(java.run("arrived"), Vec::<String>::new(), "its own world-down is the down world's");
    assert_eq!(java.run("fenced"), ["fenced false false"]);
    java.run("grave");
    two.endpoint.catch_up().join().expect("caught up");
    assert_eq!(two.endpoint.arrived(), Vec::<Delivery>::new(), "nothing from the grave");
    assert_eq!(java.run("beat"), ["reaped []"]);
    assert_eq!(java.run("fenced"), ["fenced true true"]);
    java.run("close");
    three.close();
    two.close();
    d.close();
}
