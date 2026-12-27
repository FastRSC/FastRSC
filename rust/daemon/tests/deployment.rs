//! The worlds of one process of a deployment (`fastrsc-deployment`), live on a Postgres of the test's: a
//! properties file read as `DeploymentConfig` reads it, each world registered as a new instance of its number and
//! booted, listening, its heartbeat beating; a world whose update countdown runs out stops and is not booted again;
//! the rest stop with the process, each instance marked down. Needs the test data root (`FASTRSC_DATA_ROOT`) and
//! Postgres's binaries.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
#[path = "../../world/tests/common/mod.rs"]
mod world_common;

use common::Postgres;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment_config::DeploymentConfig;
use fastrsc_backbone::sql::get;
use fastrsc_daemon::deployment::Worlds;
use std::io::Read;
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn worlds_table(db: &Database) -> Vec<String> {
    let rows = db
        .tx(|c| Ok(c.query("SELECT number, name, instance, up FROM worlds ORDER BY number", &[])?))
        .expect("the worlds");
    rows.iter()
        .map(|r| {
            format!(
                "{} {} {} {}",
                get::int(r, 1).unwrap(),
                get::string(r, 2).unwrap(),
                get::long(r, 3).unwrap(),
                get::bool(r, 4).unwrap()
            )
        })
        .collect()
}

/// A deployment's properties on the test's Postgres, in a fresh `dir`: each world `(number, name)` a live Uranium
/// world listening on a port of its own, of the cobalt realm past number 2000 (declared only then), of the kimchi
/// realm past 1000 and of the radium realm below, its log in `dir`/logs; `extra` lines after.
fn properties(
    dir: &Path,
    root: &Path,
    host: &str,
    database: &str,
    worlds: &[(i32, &str)],
    extra: &[&str],
) -> Vec<String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    // A live world's every sleep word is a picture on disk (as tests/live.rs keeps one): one word, kept once.
    let kept = dir.join("sleep");
    std::fs::create_dir_all(kept.join("cache").join("colourful")).unwrap();
    std::fs::write(kept.join("words"), "asleep\n").unwrap();
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../server/tests/vectors/sleep-pictures/binary.png");
    std::fs::copy(picture, kept.join("cache").join("colourful").join("sleep_asleep_0.png")).unwrap();
    let sleep = format!(
        "sleepword_words={}, sleepword_cache={}, sleepword_cache_variants=1",
        kept.join("words").display(),
        kept.join("cache").display()
    );
    let mut props = vec![
        format!("database.url=jdbc:postgresql://{host}/{database}"),
        "database.user=postgres".to_string(),
        "database.pool=6".to_string(),
        "bus=postgres".to_string(),
        "heartbeat_seconds=1".to_string(),
        format!("realms=radium, kimchi{}", if worlds.iter().any(|(n, _)| *n > 2000) { ", cobalt" } else { "" }),
    ];
    for (n, name) in worlds {
        props.push(format!("world.{n}.name={name}"));
        let realm = match n {
            2001.. => "cobalt",
            1001.. => "kimchi",
            _ => "radium",
        };
        props.push(format!("world.{n}.realm={realm}"));
        props.push(format!("world.{n}.data_root={}", root.display()));
        props.push(format!("world.{n}.conf=uranium.conf"));
        props.push(format!("world.{n}.overrides=server_port=0, session_id_sender_timer=0, {sleep}"));
        props.push(format!("world.{n}.store_lanes=2"));
        props.push(format!("world.{n}.log_dir={}", dir.join("logs").display()));
    }
    props.extend(extra.iter().map(|l| l.to_string()));
    props
}

/// A connection to `port` handed its session id, as the world's pre-login hands one to any connection.
fn session_id(port: u16) {
    let mut c = TcpStream::connect(("127.0.0.1", port)).expect("the world listens");
    c.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    let mut id = [0u8; 4];
    c.read_exact(&mut id).expect("a session id");
}

fn wait_for(what: &str, mut holds: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !holds() {
        assert!(Instant::now() < until, "{what}: not within 30 s");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn two_worlds_boot_listen_beat_and_stop_marked_down() {
    let Some(root) = world_common::data_root() else { return };
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let made =
        database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc deployment"), "rdeploy")
            .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("deployment-{}", std::process::id()));
    let props = properties(&dir, &root, &pg.host(), &made.database, &[(1, "One"), (2, "Two")], &[]);
    let file = dir.join("deployment.properties");
    std::fs::write(&file, props.join("\n") + "\n").unwrap();
    let config = DeploymentConfig::read(&file).expect("the deployment's config");
    let exits = Arc::new(std::sync::Mutex::new(Vec::new()));
    let exited = exits.clone();
    let worlds = Arc::new(
        Worlds::boot(config, Arc::new(move |status| exited.lock().unwrap().push(status))).expect("the worlds boot"),
    );
    // A pool of the test's own, which outlives the deployment's.
    let db = Database::reader(made.clone());
    assert_eq!(vec!["1 One 1 true", "2 Two 2 true"], worlds_table(&db), "each world a new instance, up");

    for w in worlds.worlds() {
        session_id(w.server.port());
    }
    let beat = |n: i32| {
        let rows = db
            .tx(|c| {
                Ok(c.query(
                    "SELECT extract(epoch FROM heartbeat - booted_at)::text FROM worlds WHERE number = ?",
                    &[fastrsc_backbone::sql::P::Int(n)],
                )?)
            })
            .expect("the heartbeat");
        get::string(&rows[0], 1).unwrap().parse::<f64>().unwrap()
    };
    wait_for("a heartbeat of each", || beat(1) > 0.0 && beat(2) > 0.0);

    let watcher = {
        let worlds = worlds.clone();
        std::thread::spawn(move || worlds.watch())
    };
    let two = worlds.worlds().into_iter().find(|w| w.config.number == 2).unwrap();
    assert_eq!(Ok(true), two.server.update(1, "a test"));
    wait_for("world 2 stopped and not booted again", || worlds.worlds().len() == 1);
    assert_eq!(vec!["1 One 1 true", "2 Two 2 false"], worlds_table(&db), "the update's world marked down");

    worlds.close();
    watcher.join().unwrap();
    assert_eq!(vec!["1 One 1 false", "2 Two 2 false"], worlds_table(&db), "every instance marked down");
    assert!(exits.lock().unwrap().is_empty(), "the process exited for nothing");
    assert_eq!(vec![1], worlds.realms().iter().map(|r| r.starts).collect::<Vec<_>>(), "the realm booted once");
    assert!(worlds.realms().iter().all(|r| r.exits.is_empty()), "no world failed fast: {:?}", worlds.realms());
    db.close();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Postgres stopped for three expiries under a live world and started again (docs/backbone.md, Outages): the world
/// ticks on and takes connections through it, nothing fails fast, its heartbeat beats again once the database is
/// back, it is not fenced, and its log says the outage ended.
#[test]
fn a_world_rides_out_its_database_stopped_and_started() {
    let Some(root) = world_common::data_root() else { return };
    let Some(bin) = common::pg_bin() else { return };
    let mut pg = Postgres::start(&bin);
    let made =
        database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc deployment"), "routage")
            .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("outage-{}", std::process::id()));
    let props = properties(&dir, &root, &pg.host(), &made.database, &[(1, "One")], &["expiry_seconds=4"]);
    let file = dir.join("deployment.properties");
    std::fs::write(&file, props.join("\n") + "\n").unwrap();
    let config = DeploymentConfig::read(&file).expect("the deployment's config");
    let exits = Arc::new(std::sync::Mutex::new(Vec::new()));
    let exited = exits.clone();
    let worlds = Arc::new(
        Worlds::boot(config, Arc::new(move |status| exited.lock().unwrap().push(status))).expect("the worlds boot"),
    );
    let watcher = {
        let worlds = worlds.clone();
        std::thread::spawn(move || worlds.watch())
    };
    let one = worlds.worlds().into_iter().next().unwrap();
    let tick = || one.server.call(|s| Ok(s.world.tick())).expect("the world's tick");
    session_id(one.server.port());

    pg.stop();
    let before = tick();
    let stopped = Instant::now();
    while stopped.elapsed() < Duration::from_secs(12) {
        session_id(one.server.port());
        std::thread::sleep(Duration::from_millis(500));
    }
    assert!(tick() > before + 10, "the world ticks through the outage: {before} to {}", tick());
    assert!(exits.lock().unwrap().is_empty(), "the process exited for nothing in the outage");
    assert!(worlds.realms().iter().all(|r| r.exits.is_empty()), "no world failed fast in the outage");
    assert_eq!(1, worlds.worlds().len(), "the world still runs");
    pg.restart();

    let db = Database::reader(made.clone());
    let stale = || {
        let rows =
            db.tx(|c| {
                Ok(c.query("SELECT extract(epoch FROM now() - heartbeat)::text FROM worlds WHERE number = 1", &[])?)
            })
            .expect("the heartbeat");
        get::string(&rows[0], 1).unwrap().parse::<f64>().unwrap()
    };
    wait_for("the world beats again", || stale() < 2.0);
    // Past an expiry after its beats came back: up, not fenced, not reaped.
    std::thread::sleep(Duration::from_secs(6));
    assert_eq!(vec!["1 One 1 true"], worlds_table(&db), "the world's instance up");
    assert!(!one.node.fenced(), "the world fenced");
    session_id(one.server.port());
    assert!(exits.lock().unwrap().is_empty(), "the process exited for nothing");
    assert!(worlds.realms().iter().all(|r| r.exits.is_empty() && r.starts == 1), "no world failed fast");

    worlds.close();
    watcher.join().unwrap();
    db.close();
    let log = std::fs::read_to_string(dir.join("logs").join("one.log")).expect("the world's log");
    assert!(!log.contains("fenced"), "{log}");
    assert!(log.contains("beat again after") || log.contains("reached again"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The status line of an upgrade of `path` asking for a bot link, and the stream after the response's head.
fn upgrade(port: u16, path: &str) -> (String, TcpStream) {
    use std::io::Write;
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Protocol: fastrsc-bot.1\r\n\r\n"
    )
    .unwrap();
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap() == 1 {
        head.push(b[0]);
    }
    (String::from_utf8(head).unwrap().lines().next().unwrap_or_default().to_string(), s)
}

/// The realm WELCOME names on a bot link upgraded on `path`, signed in by `token`, from loopback, uncompressed.
fn welcomed(port: u16, path: &str, token: &str) -> String {
    use fastrsc_bot_transport::wire::{self, In, Out};
    use std::io::Write;
    let (status, mut s) = upgrade(port, path);
    assert_eq!("HTTP/1.1 101 Switching Protocols", status, "{path}");
    let body = Out::with_capacity(48).str("test/1").str(token).uv(0);
    let mut hello = Out::with_capacity(64).raw(&wire::PREAMBLE);
    hello.frame(wire::control(wire::HELLO), &body);
    let payload = hello.array();
    let mask = [1u8, 2, 3, 4];
    let mut f = vec![0x82u8, 0x80 | payload.len() as u8];
    f.extend_from_slice(&mask);
    f.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    s.write_all(&f).unwrap();
    let mut bytes = Vec::new();
    loop {
        let mut h = [0u8; 2];
        s.read_exact(&mut h).unwrap();
        let length = match h[1] & 0x7F {
            126 => {
                let mut l = [0u8; 2];
                s.read_exact(&mut l).unwrap();
                u16::from_be_bytes(l) as usize
            }
            l => l as usize,
        };
        let mut p = vec![0u8; length];
        s.read_exact(&mut p).unwrap();
        bytes.extend(p);
        let mut input = &bytes[..];
        while let Ok(Some(f)) = wire::read(&mut input, wire::MAX_FRAME) {
            if !f.data() && f.kind() == wire::WELCOME {
                let mut w = In::new(&f.payload);
                w.uv().unwrap();
                w.uv().unwrap();
                return w.str(64).unwrap();
            }
        }
    }
}

/// Two realms' endpoints on the process's one WebSocket port, a realm's two worlds sharing its endpoint and a third
/// world on a port of its own: every world boots, publishes `<name>:<port>`, and each path welcomes its realm. A
/// deliberate deviation (design §2, D-bot-transport): a JVM has one endpoint a realm.
#[test]
fn realms_and_worlds_share_or_split_the_websocket_port_and_publish_their_links() {
    let Some(root) = world_common::data_root() else { return };
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let made = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc deployment"), "rlinks")
        .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("deployment-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let kept = dir.join("sleep");
    std::fs::create_dir_all(kept.join("cache").join("colourful")).unwrap();
    std::fs::write(kept.join("words"), "asleep\n").unwrap();
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../server/tests/vectors/sleep-pictures/binary.png");
    std::fs::copy(picture, kept.join("cache").join("colourful").join("sleep_asleep_0.png")).unwrap();
    let sleep = format!(
        "sleepword_words={}, sleepword_cache={}, sleepword_cache_variants=1",
        kept.join("words").display(),
        kept.join("cache").display()
    );
    let held = [common::HeldPort::take(), common::HeldPort::take()];
    let (shared, own) = (held[0].number, held[1].number);
    let mut props = vec![
        format!("database.url=jdbc:postgresql://{}/{}", pg.host(), made.database),
        "database.user=postgres".to_string(),
        "database.pool=8".to_string(),
        "bus=postgres".to_string(),
        "heartbeat_seconds=1".to_string(),
        "realms=radium, kimchi".to_string(),
    ];
    for (n, realm, endpoint) in [
        (1, "radium", format!("fastrsc_websocket_port={shared}, fastrsc_websocket_name=radium-1")),
        (2, "radium", format!("fastrsc_websocket_port={shared}, fastrsc_websocket_name=radium-1")),
        (3, "radium", format!("fastrsc_websocket_port={own}, fastrsc_websocket_name=world-3")),
        (1001, "kimchi", format!("fastrsc_websocket_port={shared}, fastrsc_websocket_name=kimchi-1")),
    ] {
        props.push(format!("world.{n}.name={n}"));
        props.push(format!("world.{n}.realm={realm}"));
        props.push(format!("world.{n}.data_root={}", root.display()));
        props.push(format!("world.{n}.conf=uranium.conf"));
        props.push(format!(
            "world.{n}.overrides=server_port=0, session_id_sender_timer=0, bind_address=127.0.0.1, \
             fastrsc_websocket=true, {endpoint}, {sleep}"
        ));
        props.push(format!("world.{n}.store_lanes=1"));
        props.push(format!("world.{n}.log_dir={}", dir.join("logs").display()));
    }
    let file = dir.join("deployment.properties");
    std::fs::write(&file, props.join("\n") + "\n").unwrap();
    let config = DeploymentConfig::read(&file).expect("the deployment's config");
    let worlds = Worlds::boot(config, Arc::new(|_| {})).expect("every world boots");
    let db = Database::reader(made.clone());
    let links = db
        .tx(|c| Ok(c.query("SELECT number, link FROM worlds ORDER BY number", &[])?))
        .expect("the links")
        .iter()
        .map(|r| format!("{} {}", get::int(r, 1).unwrap(), get::string(r, 2).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        vec![
            format!("1 radium-1:{shared}"),
            format!("2 radium-1:{shared}"),
            format!("3 world-3:{own}"),
            format!("1001 kimchi-1:{shared}")
        ],
        links,
        "each world's endpoint published"
    );
    let token = db
        .tx(|c| {
            let rows =
                c.query("INSERT INTO users (label, password, created_ms) VALUES ('Tester', 'x', 0) RETURNING id", &[])?;
            let user = get::long(&rows[0], 1)?;
            Ok(fastrsc_backbone::store::session_token_rows::mint_session(c, user, "launcher", "test", None, 3_600_000)?
                .token)
        })
        .expect("a launcher's session token");
    assert_eq!("radium", welcomed(shared, "/ws/radium-1", &token));
    assert_eq!("kimchi", welcomed(shared, "/ws/kimchi-1", &token));
    assert_eq!("radium", welcomed(own, "/ws/world-3", &token));
    assert_eq!("HTTP/1.1 200 OK", upgrade(own, "/ws/kimchi-1").0, "a port serves its own paths alone");
    worlds.close();
    assert!(TcpStream::connect(("127.0.0.1", shared)).is_err(), "the port closed with the process's worlds");
    db.close();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The one process's file, `deploy/fastrsc.properties`, as the deployment reads it: both realms, ten worlds, each on
/// the process's one WebSocket port under its realm's name. Its password file is the box's, left out here.
#[test]
fn the_one_process_config_reads_as_both_realms_on_one_port() {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/fastrsc.properties");
    let text = std::fs::read_to_string(&shipped).unwrap();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("one-process-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("fastrsc.properties");
    let kept: Vec<&str> = text.lines().filter(|l| !l.starts_with("database.password_file")).collect();
    std::fs::write(&file, kept.join("\n")).unwrap();
    let c = DeploymentConfig::read(&file).expect("the shipped config");
    assert_eq!(vec!["radium", "kimchi"], c.realms);
    let worlds: Vec<String> = c
        .worlds
        .iter()
        .map(|w| {
            let o = w.overrides_map();
            format!(
                "{} {} {} {}",
                w.number,
                w.realm,
                o.get("fastrsc_websocket_port").map_or("-", String::as_str),
                o.get("fastrsc_websocket_name").map_or("-", String::as_str)
            )
        })
        .collect();
    let mut expected: Vec<String> = (1..=5).map(|n| format!("{n} radium 43490 radium-1")).collect();
    expected.extend((1001..=1005).map(|n| format!("{n} kimchi 43490 kimchi-1")));
    assert_eq!(expected, worlds);
    assert_eq!("127.0.0.1:9460", c.metrics_listen);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The process stopped by SIGTERM with no player on: every world down and the process gone within moments, as Java's
/// stop of the same worlds (about a second for five), with its exit SIGTERM's 143. Its recorder kept each world's
/// ticks, and its control socket answered for it while it ran: the worlds' status, every thread's stack, a dump.
#[test]
fn the_process_stops_at_once_with_no_one_on_and_its_recorder_and_socket_answer() {
    let Some(root) = world_common::data_root() else { return };
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let made = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc stop"), "rstop")
        .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("deployment-stop-{}", std::process::id()));
    // A socket's path is at most 107 bytes.
    let socket = std::env::temp_dir().join(format!("fastrsc-stop-{}.sock", std::process::id()));
    let frec = dir.join("frec");
    let extra = [format!("frec.dir={}", frec.display()), format!("control.socket={}", socket.display())];
    let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
    let mut props = properties(&dir, &root, &pg.host(), &made.database, &[(1, "One"), (2, "Two")], &extra);
    for p in props.iter_mut().filter(|p| p.contains(".overrides=")) {
        p.push_str(", stop_countdown_seconds=0");
    }
    let file = dir.join("deployment.properties");
    std::fs::write(&file, props.join("\n") + "\n").unwrap();
    let out = std::fs::File::create(dir.join("out.txt")).unwrap();
    /// The process killed should the test fail first.
    struct Killed(std::process::Child);
    impl Drop for Killed {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Killed(
        std::process::Command::new(env!("CARGO_BIN_EXE_fastrsc-deployment"))
            .arg(&file)
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .expect("the deployment starts"),
    );
    let listening = || std::fs::read_to_string(dir.join("out.txt")).unwrap_or_default().matches("listening on").count();
    let until = Instant::now() + Duration::from_secs(120);
    while listening() < 2 {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "exited early: {}",
            std::fs::read_to_string(dir.join("out.txt")).unwrap()
        );
        assert!(Instant::now() < until, "not up within 120 s");
        std::thread::sleep(Duration::from_millis(100));
    }
    let ask = |command: &str| fastrsc_frec::control::request(&socket, command, Duration::from_secs(60));
    wait_for("a few ticks", || {
        ask("status").is_ok_and(|s| s.lines().filter(|l| l.starts_with("1\t") || l.starts_with("2\t")).count() == 2)
    });
    let status = ask("status").unwrap();
    assert!(status.contains("\nworld\tname\trealm\tport\tplayers"), "{status}");
    let stacks = ask("stacks").unwrap();
    assert!(stacks.contains("\"control\"") && stacks.contains("tid="), "{stacks}");
    std::thread::sleep(Duration::from_secs(2));
    let dumped = ask("frec dump 60").unwrap();
    let dump = Path::new(dumped.split('\t').next().unwrap());
    let recorded = fastrsc_frec::read::open(&[dump.to_path_buf()]).expect("the dump reads");
    let ticks = fastrsc_frec::export::ticks(&recorded, &fastrsc_frec::export::Filter::default());
    assert_eq!(ticks.keys().cloned().collect::<Vec<_>>(), ["One", "Two"], "each world's ticks recorded");
    assert!(ticks["One"].lines().count() > 2, "{}", ticks["One"]);
    assert_eq!(ticks["One"].lines().next().unwrap(), fastrsc_frec::export::TICK_COLUMNS.join("\t"));

    let db = Database::reader(made.clone());
    let t = Instant::now();
    let killed = std::process::Command::new("kill").args(["-TERM", &child.0.id().to_string()]).status().unwrap();
    assert!(killed.success());
    let status = child.0.wait().unwrap();
    let took = t.elapsed();
    assert_eq!(std::os::unix::process::ExitStatusExt::into_raw(status) >> 8, 143, "SIGTERM's status");
    assert!(took < Duration::from_secs(3), "stopped in {took:?}");
    assert_eq!(vec!["1 One 1 false", "2 Two 2 false"], worlds_table(&db), "every instance marked down");
    let kept = fastrsc_frec::read::open(&[frec]).expect("the repository reads");
    assert!(kept.events.iter().any(|e| e.kind == fastrsc_frec::schema::TICK), "the repository holds ticks");
    db.close();
    let _ = std::fs::remove_file(&socket);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every socket a deployment's process listens on, each acceptor of it turned on: its world's game port, the WebSocket
/// port, the bot transport's port, the metrics endpoint, the control socket and the hosted engine's internal socket,
/// and no other (docs/self-hosted-bots.md §3.8): an acceptor added appears here.
#[test]
fn a_deployment_listens_on_its_named_sockets_and_no_other() {
    let Some(root) = world_common::data_root() else { return };
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let made = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc sockets"), "rsockets")
        .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("deployment-sockets-{}", std::process::id()));
    // A socket's path is at most 107 bytes.
    let control = std::env::temp_dir().join(format!("fastrsc-sockets-{}.sock", std::process::id()));
    let engine = std::env::temp_dir().join(format!("fastrsc-sockets-{}.engine", std::process::id()));
    let held: Vec<common::HeldPort> = (0..4).map(|_| common::HeldPort::take()).collect();
    let (game, ws, bots, metrics) = (held[0].number, held[1].number, held[2].number, held[3].number);
    let extra = [format!("control.socket={}", control.display()), format!("metrics.listen=127.0.0.1:{metrics}")];
    let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
    let mut props = properties(&dir, &root, &pg.host(), &made.database, &[(1, "One")], &extra);
    for p in props.iter_mut().filter(|p| p.contains(".overrides=")) {
        *p = p.replace("server_port=0", &format!("server_port={game}"));
        p.push_str(&format!(
            ", stop_countdown_seconds=0, fastrsc_websocket=true, fastrsc_websocket_port={ws}, fastrsc_websocket_name=one, \
             bot_transport_port={bots}, hosted_engine_socket={}",
            engine.display()
        ));
    }
    let file = dir.join("deployment.properties");
    std::fs::write(&file, props.join("\n") + "\n").unwrap();
    let out = std::fs::File::create(dir.join("out.txt")).unwrap();
    struct Killed(std::process::Child);
    impl Drop for Killed {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Killed(
        std::process::Command::new(env!("CARGO_BIN_EXE_fastrsc-deployment"))
            .arg(&file)
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .expect("the deployment starts"),
    );
    let log = || std::fs::read_to_string(dir.join("out.txt")).unwrap_or_default();
    let until = Instant::now() + Duration::from_secs(120);
    // The metrics endpoint is the last acceptor the process starts, after its worlds say they listen.
    while !log().contains("metrics on") {
        assert!(child.0.try_wait().unwrap().is_none(), "exited early: {}", log());
        assert!(Instant::now() < until, "not up within 120 s");
        std::thread::sleep(Duration::from_millis(100));
    }
    let ask = |command: &str| fastrsc_frec::control::request(&control, command, Duration::from_secs(60));
    wait_for("a tick", || ask("status").is_ok_and(|s| s.lines().any(|l| l.starts_with("1\t"))));
    session_id(game);

    let named = |s: &str| -> String {
        let label = match s {
            _ if s == format!("tcp {game}") => "the world's game port",
            _ if s == format!("tcp {ws}") => "the WebSocket port",
            _ if s == format!("tcp {bots}") => "the bot transport's port",
            _ if s == format!("tcp {metrics}") => "the metrics endpoint",
            _ if s == format!("unix {}", control.display()) => "the control socket",
            _ if s == format!("unix {}", engine.display()) => "the hosted engine's internal socket",
            _ => return format!("{s}: unnamed"),
        };
        label.to_string()
    };
    let mut listening: Vec<String> = listening(child.0.id()).iter().map(|s| named(s)).collect();
    listening.sort();
    assert_eq!(
        vec![
            "the WebSocket port",
            "the bot transport's port",
            "the control socket",
            "the hosted engine's internal socket",
            "the metrics endpoint",
            "the world's game port",
        ],
        listening,
        "{}",
        log()
    );
    drop(child);
    let _ = std::fs::remove_file(&control);
    let _ = std::fs::remove_file(&engine);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The sockets process `pid` listens on, read from its descriptors and the kernel's socket tables: `tcp <port>`,
/// `udp <port>` (any bound), `unix <path>`.
fn listening(pid: u32) -> Vec<String> {
    let mut inodes = std::collections::HashSet::new();
    for fd in std::fs::read_dir(format!("/proc/{pid}/fd")).unwrap().flatten() {
        if let Ok(target) = std::fs::read_link(fd.path())
            && let Some(inode) =
                target.to_str().and_then(|t| t.strip_prefix("socket:[")).and_then(|t| t.strip_suffix(']'))
        {
            inodes.insert(inode.to_string());
        }
    }
    let mut out = Vec::new();
    for (table, kind) in [("tcp", "tcp"), ("tcp6", "tcp"), ("udp", "udp"), ("udp6", "udp")] {
        let text = std::fs::read_to_string(format!("/proc/{pid}/net/{table}")).unwrap_or_default();
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            // A TCP socket listening is in state 0A; a UDP one bound is any.
            if f.len() > 9 && inodes.contains(f[9]) && (kind == "udp" || f[3] == "0A") {
                let port = f[1].rsplit(':').next().and_then(|p| u16::from_str_radix(p, 16).ok()).unwrap();
                out.push(format!("{kind} {port}"));
            }
        }
    }
    let text = std::fs::read_to_string(format!("/proc/{pid}/net/unix")).unwrap();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        // Flags' __SO_ACCEPTCON, 0x10000: a listening socket.
        let listens = f.get(3).and_then(|x| u32::from_str_radix(x, 16).ok()).is_some_and(|x| x & 0x10000 != 0);
        if f.len() > 6 && inodes.contains(f[6]) && listens {
            out.push(format!("unix {}", f.get(7).copied().unwrap_or("(unnamed)")));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Two realms' worlds on the test's Postgres, booted with `restarts`: radium's world 1 and kimchi's world 1001, each
/// with its key file beside its log; the process's exits kept.
struct TwoRealms {
    worlds: Arc<Worlds>,
    exits: Arc<std::sync::Mutex<Vec<i32>>>,
    watcher: Option<std::thread::JoinHandle<()>>,
    db: Database,
    dir: std::path::PathBuf,
    _pg: Postgres,
}

fn two_realms(name: &str, restarts: fastrsc_daemon::deployment::Restarts) -> Option<TwoRealms> {
    realms(name, &[(1, "One"), (1001, "Kimchi")], restarts)
}

/// As [`two_realms`], the worlds `worlds`, each in the realm [`properties`] gives its number.
fn realms(name: &str, worlds: &[(i32, &str)], restarts: fastrsc_daemon::deployment::Restarts) -> Option<TwoRealms> {
    let root = world_common::data_root()?;
    let bin = common::pg_bin()?;
    let pg = Postgres::start(&bin);
    let made = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc realms"), name)
        .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let props = properties(&dir, &root, &pg.host(), &made.database, worlds, &[]);
    let file = dir.join("deployment.properties");
    std::fs::write(&file, props.join("\n") + "\n").unwrap();
    let config = DeploymentConfig::read(&file).expect("the deployment's config");
    let exits = Arc::new(std::sync::Mutex::new(Vec::new()));
    let exited = exits.clone();
    let worlds = Arc::new(
        Worlds::boot_with(config, restarts, Arc::new(move |status| exited.lock().unwrap().push(status)))
            .expect("the worlds boot"),
    );
    let watcher = {
        let worlds = worlds.clone();
        Some(std::thread::spawn(move || worlds.watch()))
    };
    let db = Database::reader(made.clone());
    Some(TwoRealms { worlds, exits, watcher, db, dir, _pg: pg })
}

impl TwoRealms {
    fn world(&self, number: i32) -> Option<Arc<fastrsc_daemon::deployment::World>> {
        self.worlds.worlds().into_iter().find(|w| w.config.number == number)
    }

    fn realm(&self, name: &str) -> fastrsc_daemon::deployment::RealmStatus {
        self.worlds.realms().into_iter().find(|r| r.name == name).expect("the realm")
    }

    /// The process stopped, every instance marked down, its files gone.
    fn close(mut self) {
        self.worlds.close();
        if let Some(w) = self.watcher.take() {
            w.join().unwrap();
        }
        self.db.close();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn restarts_after(delay: Duration) -> fastrsc_daemon::deployment::Restarts {
    fastrsc_daemon::deployment::Restarts { delay, ..Default::default() }
}

/// A player as a login and its join leave it, in slot `k`: its character made where it is new, read and held for the
/// world as a login holds it and loaded from what the claim read, then in its region and the world list, its timers
/// started as a login's.
fn admitted(server: &mut fastrsc_server::GameServer, name: &str, k: usize) -> Result<(), String> {
    use fastrsc_server::persist::new_character::NewCharacter;
    let skills = server.world.skills.count();
    let store = server.logins.store().clone();
    if store.load(name).join().map_err(|e| e.to_string())?.is_none() {
        store
            .create(NewCharacter {
                username: name.to_string(),
                password: String::new(),
                creation_ip: "127.0.0.1".to_string(),
                last_ip: "127.0.0.1".to_string(),
                group_id: 10,
                x: 120 + k as i32,
                y: 648,
                created_at: 0,
                last_login: 0,
                level: vec![10; skills],
                xp: vec![0; skills],
            })
            .join()
            .map_err(|e| e.to_string())?;
    }
    let read = store.load_for_login(name, None).join().map_err(|e| e.to_string())?.ok_or("no character")?;
    fastrsc_server::player::friends::keep(&mut server.world, fastrsc_server::protocol::names::username_to_hash(name));
    let row = store.claim(&read.row, false).join().map_err(|e| e.to_string())?.ok_or("held elsewhere")?;
    let mut q = server.logins.from_row(&server.world, &row, true).map_err(|e| e.to_string())?;
    let now = server.world.game_time();
    q.session_start = now;
    q.last_exchange_time = now;
    q.last_client_activity = now;
    q.last_save_time = now;
    q.last_timed_event = now;
    q.last_moved = now;
    q.password = Some(String::new());
    q.mob.x = row.x;
    q.mob.y = row.y;
    q.membership.admitted().map_err(|e| e.to_string())?;
    q.logged_in = true;
    q.level.fill(10);
    q.max_level.fill(10);
    let p = server.world.make_player(q);
    server.logins.fence.loaded(&server.world, p).map_err(|e| e.to_string())?;
    server.world.hold_player(p);
    server.logins.fence.admitted(&server.world, p).map_err(|e| e.to_string())?;
    server.world.regions.moved_player(&mut server.world.players, p);
    server.world.roster.put(&mut server.world.players, p, k).map_err(|e| e.to_string())?;
    fastrsc_server::player::friends::entered(&mut server.world, p).map_err(|e| e.to_string())?;
    fastrsc_server::player::friends::joined(&mut server.world, p).map_err(|e| e.to_string())?;
    Ok(())
}

fn online(w: &fastrsc_daemon::deployment::World, name: &str) -> bool {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    w.server.call(move |server| Ok(server.world.online_player(hash).is_some())).unwrap_or(false)
}

/// The world's player `name` as a client's packets keep it: its exchange and activity now, and its fatigue `fatigue`
/// in memory where given, nothing of it saved.
fn touched(w: &fastrsc_daemon::deployment::World, name: &str, fatigue: Option<i32>) {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    w.server
        .call(move |server| {
            let p = server.world.online_player(hash).ok_or("not online")?;
            let now = server.world.game_time();
            let pl = server.world.player_mut(p);
            pl.last_exchange_time = now;
            pl.last_client_activity = now;
            if let Some(fatigue) = fatigue {
                pl.fatigue = fatigue;
            }
            Ok(())
        })
        .expect("the game thread answers");
}

fn tick(w: &fastrsc_daemon::deployment::World) -> i64 {
    w.server.call(|s| Ok(s.world.tick())).expect("the world's tick")
}

/// The keys `name`'s boots kept beside its log, a line a boot.
fn keys(dir: &Path, name: &str) -> Vec<String> {
    std::fs::read_to_string(dir.join("logs").join(format!("{name}.keys")))
        .unwrap_or_default()
        .lines()
        .map(|l| l.rsplit("key=").next().unwrap_or_default().to_string())
        .collect()
}

/// A world of radium failing fast stops radium alone, as its JVM's exit 70 did: its player saved and let go of, its
/// instance down, then radium boots again a moment on from the database, as its unit started the JVM again, a new
/// instance with a new key and content as a fresh boot holds it; the player's character as it was saved, free to log
/// in. Kimchi's world is the same world all the while, its player in it, its ticks going on while radium is down.
#[test]
fn a_realms_fail_fast_stops_and_boots_it_again_alone_while_the_other_realm_plays_on() {
    // Radium down long enough that kimchi's 640 ms ticks go on in it on a loaded machine.
    let Some(t) = two_realms("rfailfast", restarts_after(Duration::from_secs(5))) else { return };
    let (radium, kimchi) = (t.world(1).unwrap(), t.world(1001).unwrap());
    radium.server.call(|s| admitted(s, "Rad", 0)).expect("Rad in radium");
    kimchi.server.call(|s| admitted(s, "Kim", 0)).expect("Kim in kimchi");
    let fresh = radium.server.call(|s| Ok(s.world.content.objects())).unwrap();
    touched(&radium, "Rad", Some(4321));
    let before = keys(&t.dir, "One");
    assert_eq!(1, before.len(), "a key a boot");

    (radium.server.fails_fast())("a test's programming bug".to_string());
    let mut last = (Instant::now(), tick(&kimchi));
    let mut longest = Duration::ZERO;
    // Kimchi's tick when radium was first seen restarting, and the most it went on from there while radium was down.
    let mut down_from = None;
    let mut ticked = 0;
    let until = Instant::now() + Duration::from_secs(60);
    loop {
        let r = t.realm("radium");
        if r.starts >= 2 && r.phase == fastrsc_daemon::deployment::Phase::Up {
            break;
        }
        assert!(Instant::now() < until, "radium not up again within 60 s: {r:?}");
        touched(&kimchi, "Kim", None);
        let now = tick(&kimchi);
        if now > last.1 {
            last = (Instant::now(), now);
        }
        longest = longest.max(last.0.elapsed());
        if matches!(r.phase, fastrsc_daemon::deployment::Phase::Restarting { .. }) {
            ticked = ticked.max(now - *down_from.get_or_insert(now));
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    let again = t.world(1).expect("radium's world again");
    assert!(!Arc::ptr_eq(&again, &radium), "a new boot of radium's world");
    assert!(Arc::ptr_eq(&t.world(1001).unwrap(), &kimchi), "kimchi's world the same one");
    assert!(online(&kimchi, "Kim"), "Kim still in kimchi");
    assert!(longest < Duration::from_secs(5), "kimchi's ticks stood still for {longest:?}");
    assert!(down_from.is_some(), "radium seen restarting");
    assert!(ticked >= 2, "kimchi ticked {ticked} times in radium's 5 s down");
    // Instances are numbered across the deployment, in boot order: radium's first boot 1, kimchi's 2.
    assert_eq!(
        vec!["1 One 3 true", "1001 Kimchi 2 true"],
        worlds_table(&t.db),
        "radium a new instance, kimchi its own"
    );
    assert_eq!(vec![70], t.realm("radium").exits);
    assert!(t.realm("kimchi").exits.is_empty() && t.realm("kimchi").starts == 1, "{:?}", t.realm("kimchi"));
    assert!(t.exits.lock().unwrap().is_empty(), "the process exited for nothing");

    let after = keys(&t.dir, "One");
    assert_eq!(2, after.len(), "a key a boot: {after:?}");
    assert_ne!(after[0], after[1], "a new key");
    assert!(!online(&again, "Rad"), "Rad let go of with the stop");
    assert_eq!(
        fresh,
        again.server.call(|s| Ok(s.world.content.objects())).unwrap(),
        "content as a fresh boot holds it"
    );
    let stored = again.server.call(|s| s.logins.store().load("Rad").join().map_err(|e| e.to_string())).unwrap();
    assert_eq!(Some(4321), stored.map(|r| r.fatigue), "Rad's character as the stop saved it");
    again.server.call(|s| admitted(s, "Rad", 0)).expect("Rad free to log into radium again");
    t.close();
}

/// `::update` on radium counts radium's worlds down alone, as Admins.java:940's closeProcess counts down its JVM's:
/// radium stops and stays down, its exit 0 one its unit never started again, while kimchi plays on, and the process
/// runs on.
#[test]
fn an_update_on_one_realm_leaves_it_down_and_the_other_up() {
    let Some(t) = two_realms("rupdate", restarts_after(Duration::from_secs(1))) else { return };
    let (radium, kimchi) = (t.world(1).unwrap(), t.world(1001).unwrap());
    kimchi.server.call(|s| admitted(s, "Kim", 0)).expect("Kim in kimchi");
    let counting = radium.server.call(|s| {
        let countdown = s.countdown.clone();
        let message = fastrsc_server::countdown::update_message(1, None);
        Ok(countdown.close_process(&mut s.world, 1, Some(&message)))
    });
    assert_eq!(Ok(true), counting, "the update's countdown");
    assert_eq!(
        Ok(-1),
        kimchi.server.call(|s| Ok(s.countdown.time_until_shutdown(&s.world))),
        "kimchi counts nothing down"
    );
    wait_for("radium down", || matches!(t.realm("radium").phase, fastrsc_daemon::deployment::Phase::Down { .. }));
    std::thread::sleep(Duration::from_secs(3));
    assert!(
        matches!(t.realm("radium").phase, fastrsc_daemon::deployment::Phase::Down { status: 0, .. }),
        "{:?}",
        t.realm("radium")
    );
    assert_eq!(1, t.realm("radium").starts, "radium not booted again");
    assert!(t.world(1).is_none());
    assert_eq!(fastrsc_daemon::deployment::Phase::Up, t.realm("kimchi").phase);
    touched(&kimchi, "Kim", None);
    assert!(online(&kimchi, "Kim"), "Kim plays on");
    assert_eq!(vec!["1 One 1 false", "1001 Kimchi 2 true"], worlds_table(&t.db));
    assert!(t.watcher.as_ref().is_some_and(|w| !w.is_finished()), "the process runs on");
    assert!(t.exits.lock().unwrap().is_empty(), "the process exited for nothing");
    t.close();
}

/// A realm failing fast past its start limit stays down with an alert, as systemd leaves a unit past
/// StartLimitBurst; the other realm and the process run on.
#[test]
fn a_realm_past_its_start_limit_stays_down_and_the_process_runs_on() {
    let restarts = fastrsc_daemon::deployment::Restarts {
        delay: Duration::from_millis(200),
        burst: 2,
        interval: Duration::from_secs(600),
        ..Default::default()
    };
    let Some(t) = two_realms("rlimit", restarts) else { return };
    let kimchi = t.world(1001).unwrap();
    for boot in 1..=2 {
        wait_for("radium up", || t.realm("radium").starts == boot && t.world(1).is_some());
        (t.world(1).unwrap().server.fails_fast())(format!("a test's programming bug {boot}"));
    }
    wait_for("radium down", || matches!(t.realm("radium").phase, fastrsc_daemon::deployment::Phase::Down { .. }));
    std::thread::sleep(Duration::from_secs(1));
    let radium = t.realm("radium");
    assert!(matches!(radium.phase, fastrsc_daemon::deployment::Phase::Down { status: 70, .. }), "{radium:?}");
    assert_eq!((2, vec![70, 70]), (radium.starts, radium.exits), "two boots, the third refused");
    assert!(t.world(1).is_none());
    assert!(Arc::ptr_eq(&t.world(1001).unwrap(), &kimchi), "kimchi's world the same one");
    assert!(t.watcher.as_ref().is_some_and(|w| !w.is_finished()), "the process runs on");
    assert!(t.exits.lock().unwrap().is_empty(), "the process exited for nothing");
    assert_eq!(vec!["1 One 3 false", "1001 Kimchi 2 true"], worlds_table(&t.db));
    t.close();
}

/// `new BigInteger(1, plain).modPow(exponent, modulus).toByteArray()`.
fn rsa(plain: &[u8], exponent: &num_bigint::BigUint, modulus: &num_bigint::BigUint) -> Vec<u8> {
    let c = num_bigint::BigUint::from_bytes_be(plain).modpow(exponent, modulus);
    num_bigint::BigInt::from_biguint(num_bigint::Sign::Plus, c).to_signed_bytes_be()
}

/// The custom client's login of `name` on `w`, its password `password`: its session id read, its login sent, its
/// answer's code read; the connection kept open, as the client's is while it plays.
fn log_in(w: &fastrsc_daemon::deployment::World, name: &str, password: &str) -> (i32, TcpStream) {
    use std::io::Write;
    let root = world_common::data_root().expect("the data root");
    let keys = fastrsc_prelogin::rsa::RsaKeys::load(&root).expect("the login keys");
    let (exponent, modulus) = (&keys.exponent, &keys.modulus);
    let (version, limits) = w
        .server
        .call(|s| {
            let skills = s.world.skills.count() as i32;
            let limits = fastrsc_server::login::login_request::world_limits(&s.world.image.definitions, skills);
            Ok((s.world.config.game.client_version.max(10010), limits))
        })
        .expect("the world's client version");
    let mut padded = password.as_bytes().to_vec();
    padded.resize(20.max(padded.len()), b' ');
    let mut d = vec![0u8];
    d.extend_from_slice(&version.to_be_bytes());
    d.extend_from_slice(format!("{name}\n").as_bytes());
    d.push(1);
    for block in [rsa(&padded, exponent, modulus), rsa(b"test client", exponent, modulus)] {
        d.extend_from_slice(&(block.len() as u16).to_be_bytes());
        d.extend_from_slice(&block);
    }
    d.extend_from_slice(&0i64.to_be_bytes());
    d.extend_from_slice(&limits);
    let frame = fastrsc_prelogin::channel_frames::encode(0, &d, fastrsc_prelogin::frame_reader::Head::U16);
    let mut c = TcpStream::connect(("127.0.0.1", w.server.port())).expect("the world listens");
    c.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut id = [0u8; 4];
    c.read_exact(&mut id).expect("a session id");
    c.write_all(&frame).expect("the login sent");
    let mut code = [0u8; 1];
    c.read_exact(&mut code).expect("the login answered");
    (i32::from(code[0]), c)
}

/// Ann made, with a password a client's login opens, and in radium's world as a login leaves her: her character in
/// kimchi made with the account.
fn ann_in_radium(t: &TwoRealms) {
    ann_made(t);
    t.world(1).unwrap().server.call(|s| admitted(s, "Ann", 0)).expect("Ann in radium");
    let kimchi = t.world(1001).unwrap();
    let hash = fastrsc_server::protocol::names::username_to_hash("Ann");
    wait_for("kimchi sees Ann in radium", || {
        kimchi.server.call(move |s| Ok(!s.world.social.backbone.sessions_elsewhere(hash, true).is_empty())).unwrap()
    });
}

/// Ann made, with a password a client's login opens, her character in every realm made with the account.
fn ann_made(t: &TwoRealms) {
    t.world(1)
        .unwrap()
        .server
        .call(|s| {
            let skills = s.world.skills.count();
            s.logins
                .store()
                .create(fastrsc_server::persist::new_character::NewCharacter {
                    username: "Ann".to_string(),
                    password: "secret".to_string(),
                    creation_ip: "127.0.0.1".to_string(),
                    last_ip: "127.0.0.1".to_string(),
                    group_id: 10,
                    x: 120,
                    y: 648,
                    created_at: 0,
                    last_login: 1,
                    level: vec![10; skills],
                    xp: vec![0; skills],
                })
                .join()
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
        .expect("Ann made");
}

/// Ann's sessions' rows in every realm made, and those of each realm but `free` locked on a connection of the test's,
/// which holds them until it commits: a login's claim in those realms waits for it.
fn claims_held(t: &TwoRealms, free: &str) -> fastrsc_backbone::sql::Conn {
    let mut c = t.db.dedicated("held claims").expect("a connection of the test's");
    c.update(
        "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id = (SELECT id FROM accounts WHERE username = 'Ann') ON CONFLICT DO NOTHING",
        &[],
    )
    .expect("Ann's sessions' rows");
    c.set_auto_commit(false).unwrap();
    c.query(
        "SELECT 1 FROM game_sessions WHERE account_id = (SELECT id FROM accounts WHERE username = 'Ann') AND realm <> (SELECT id FROM realms WHERE name = ?) FOR UPDATE",
        &[fastrsc_backbone::sql::P::str(free)],
    )
    .expect("Ann's sessions locked");
    c
}

/// Ann's character in `realm` locked on a connection of the test's, which holds it until it commits: a save of it waits.
fn character_locked(t: &TwoRealms, realm: &str) -> fastrsc_backbone::sql::Conn {
    let mut c = t.db.dedicated("held save").expect("a connection of the test's");
    c.set_auto_commit(false).unwrap();
    c.query(
        "SELECT 1 FROM characters WHERE account_id = (SELECT id FROM accounts WHERE username = 'Ann') AND realm = (SELECT id FROM realms WHERE name = ?) FOR UPDATE",
        &[fastrsc_backbone::sql::P::str(realm)],
    )
    .expect("the character locked");
    c
}

/// Waits until `n` statements of the deployment wait on a lock.
fn waiting_on_locks(t: &TwoRealms, n: i64) {
    wait_for(&format!("{n} claims waiting"), || {
        t.db.tx(|c| {
            Ok(get::long(
                &c.query(
                    "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
                    &[],
                )?[0],
                1,
            )?)
        })
        .unwrap()
            >= n
    });
}

/// Waits until `w` has run `n` more ticks.
fn ticks_pass(w: &fastrsc_daemon::deployment::World, n: i64) {
    let at = tick(w);
    wait_for(&format!("{n} ticks"), || tick(w) >= at + n);
}

/// `name`'s privacy setting `i` on `w` set to `value`, as its client's packet sets it.
fn privacy_set(w: &fastrsc_daemon::deployment::World, name: &'static str, i: usize, value: i32) {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    w.server
        .call(move |s| {
            let p = s.world.online_player(hash).ok_or("offline")?;
            fastrsc_server::login::world_entry::set_privacy_setting(
                &mut s.world,
                p,
                i,
                value,
                &mut fastrsc_server::login::world_entry::OfWorld,
            )
            .map_err(|e| e.to_string())
        })
        .expect("the setting");
}

/// The four stored privacy settings of `name`'s session on `w`.
fn privacy_on(w: &fastrsc_daemon::deployment::World, name: &'static str) -> Option<[i32; 4]> {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    w.server
        .call(move |s| {
            Ok(s.world.online_player(hash).map(|p| {
                let privacy = s.world.player(p).privacy;
                [privacy[0], privacy[1], privacy[2], privacy[3]]
            }))
        })
        .unwrap()
}

/// `name`'s four privacy settings and ignores as a login in `w`'s realm reads them from the database.
fn stored_socials(w: &fastrsc_daemon::deployment::World, name: &'static str) -> ([i32; 4], Vec<i64>) {
    w.server
        .call(move |s| {
            let read = s.logins.store().load_for_login(name, None).join().map_err(|e| e.to_string())?;
            let row = read.ok_or("no character")?.row;
            let g = &row.settings;
            Ok((
                [g.block_chat, g.block_private, g.block_trade, g.block_duel],
                row.ignores.iter().map(|i| i.hash).collect(),
            ))
        })
        .unwrap()
}

/// Waits until `name`'s session on `w` holds, as the bus orders its changes, these privacy settings and ignores: its
/// world has read every change they come of back from the bus.
fn ordered_on(w: &fastrsc_daemon::deployment::World, name: &'static str, privacy: [i32; 4], ignores: &[&str]) {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    let want: Vec<i64> = ignores.iter().map(|n| fastrsc_server::protocol::names::username_to_hash(n)).collect();
    wait_for(&format!("{name}'s changes read back from the bus"), || {
        let want = want.clone();
        w.server
            .call(move |s| {
                let p = s.world.online_player(hash).ok_or("offline")?;
                Ok(s.world
                    .player(p)
                    .ordered
                    .as_ref()
                    .is_some_and(|o| o.socials.privacy == privacy && o.socials.ignores == want))
            })
            .unwrap()
    });
}

/// `name`'s session on `w` saved now, as a stop saves it, the save written.
fn saved(w: &fastrsc_daemon::deployment::World, name: &'static str) {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    w.server
        .call(move |s| {
            let p = s.world.online_player(hash).ok_or("offline")?;
            s.logins.save_now(&mut s.world, &[p]).map_err(|e| e.to_string())
        })
        .expect("the save");
}

/// `name`'s session on `w` logged out, its final save written and its session let go.
fn logged_out(w: &fastrsc_daemon::deployment::World, name: &'static str) {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    w.server
        .call(move |s| {
            let p = s.world.online_player(hash).ok_or("offline")?;
            fastrsc_server::game_server::unregister_at_once(&mut s.world, p).map_err(|e| e.to_string())
        })
        .expect("the logout");
    wait_for("the logout's save written", || {
        w.server
            .call(move |s| Ok(s.logins.fence.player(hash).is_none() && s.world.online_player(hash).is_none()))
            .unwrap()
    });
}

/// `name`'s ignore packets on `w` as its client sends them: `+name` a delayed ignore, `-name` a removal. Its list after
/// them.
fn ignores_on(w: &fastrsc_daemon::deployment::World, name: &'static str, ops: Vec<String>) -> Vec<i64> {
    w.server.call(move |s| ignore_packets(s, name, &ops)).expect("the packets")
}

fn ignore_packets(s: &mut fastrsc_server::GameServer, name: &str, ops: &[String]) -> Result<Vec<i64>, String> {
    use fastrsc_server::protocol::inbound::Op;
    let p = s.world.online_player(fastrsc_server::protocol::names::username_to_hash(name)).ok_or("offline")?;
    for op in ops {
        let (kind, other) = match op.split_at(1) {
            ("+", other) => (Op::SocialAddDelayedIgnore, other),
            (_, other) => (Op::SocialRemoveIgnore, other),
        };
        let mut seams = fastrsc_server::player::packets::NotBuilt;
        let mut cx = fastrsc_server::player::packets::Cx { packets: &s.packets, seams: &mut seams };
        fastrsc_server::player::friends::handle(&mut s.world, p, kind, other, &mut cx).map_err(|e| e.to_string())?;
    }
    Ok(s.world.player(p).ignores.iter().copied().collect())
}

fn listed_on(w: &fastrsc_daemon::deployment::World, name: &'static str) -> Option<Vec<i64>> {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    w.server
        .call(move |s| Ok(s.world.online_player(hash).map(|p| s.world.player(p).ignores.iter().copied().collect())))
        .unwrap()
}

fn stored_ignores(w: &fastrsc_daemon::deployment::World, name: &'static str) -> Vec<i64> {
    w.server
        .call(move |s| {
            let read = s.logins.store().load_for_login(name, None).join().map_err(|e| e.to_string())?;
            Ok(read.ok_or("no character")?.row.ignores.iter().map(|i| i.hash).collect())
        })
        .unwrap()
}

/// A hundred ignore packets a tick of Ann's in radium, none of them saved: a login of hers in kimchi reads her lists as
/// radium's session holds them, the stored ones with every change the bus holds after them, and every change radium's
/// session makes after stays in step on kimchi's. A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn a_login_in_the_other_realm_reads_the_lists_its_session_holds_and_stays_in_step() {
    let Some(t) = two_realms("rhandover", restarts_after(Duration::from_secs(1))) else { return };
    let (radium, kimchi) = (t.world(1).unwrap(), t.world(1001).unwrap());
    ann_in_radium(&t);
    let ops = (0..50).flat_map(|k| [format!("+zq{k}"), format!("-zq{}", k / 2)]).collect();
    let listed = ignores_on(&radium, "Ann", ops);
    assert!(!listed.is_empty(), "something listed");
    assert_ne!(stored_ignores(&kimchi, "Ann"), listed, "nothing of the spam written: the socials go with the saves");

    let (code, _client) = log_in(&kimchi, "Ann", "secret");
    assert_ne!(0, code & 0x40, "Ann logs into kimchi: {code}");
    wait_for("Ann in kimchi's world", || listed_on(&kimchi, "Ann").is_some());
    assert_eq!(listed_on(&kimchi, "Ann").unwrap(), listed, "kimchi's login reads the list radium's session holds");

    for round in 0..5 {
        let ops = (0..20).flat_map(|k| [format!("+zr{round}x{k}"), format!("-zq{}", round * 5 + k % 5)]).collect();
        ignores_on(&radium, "Ann", ops);
    }
    let now = listed_on(&radium, "Ann").unwrap();
    wait_for("kimchi's list in step", || listed_on(&kimchi, "Ann").as_ref() == Some(&now));
    t.close();
}

/// The names a list of hashes is of, for a failure's message.
fn names(hashes: &[i64]) -> Vec<String> {
    hashes.iter().map(|h| fastrsc_server::protocol::names::hash_to_username(*h)).collect()
}

fn hashes(names: &[&str]) -> std::collections::BTreeSet<i64> {
    names.iter().map(|n| fastrsc_server::protocol::names::username_to_hash(n)).collect()
}

/// Ann's logins in radium and in kimchi, each held in its claim until her session in cobalt, which neither saw, has
/// ignored a name and both worlds have read the change: each session holds it once it has joined, as cobalt's does,
/// and each holds every change the three make after. A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn logins_in_two_realms_held_in_their_claims_miss_no_change_of_a_third_realms_session() {
    let worlds = [(1, "One"), (1001, "Kimchi"), (2001, "Cobalt")];
    let Some(t) = realms("rcrossed3", &worlds, restarts_after(Duration::from_secs(1))) else { return };
    let (radium, kimchi, cobalt) = (t.world(1).unwrap(), t.world(1001).unwrap(), t.world(2001).unwrap());
    ann_made(&t);
    let mut held = claims_held(&t, "cobalt");
    let logins = [radium.clone(), kimchi.clone()].map(|w| std::thread::spawn(move || log_in(&w, "Ann", "secret")));
    waiting_on_locks(&t, 2);
    cobalt.server.call(|s| admitted(s, "Ann", 0)).expect("Ann in cobalt");
    ignores_on(&cobalt, "Ann", vec!["+zc1".to_string()]);
    let hash = fastrsc_server::protocol::names::username_to_hash("Ann");
    for w in [&radium, &kimchi] {
        wait_for("cobalt's session seen", || {
            w.server.call(move |s| Ok(s.world.social.backbone.sessions_elsewhere(hash, true).len() == 1)).unwrap()
        });
        ticks_pass(w, 2);
    }
    held.commit().expect("the claims let go");
    let mut clients = Vec::new();
    for login in logins {
        let (code, client) = login.join().unwrap();
        assert_ne!(0, code & 0x40, "Ann logs in: {code}");
        clients.push(client);
    }
    wait_for("Ann in radium's and kimchi's worlds", || {
        listed_on(&radium, "Ann").is_some() && listed_on(&kimchi, "Ann").is_some()
    });
    ignores_on(&radium, "Ann", vec!["+zr".to_string()]);
    ignores_on(&kimchi, "Ann", vec!["+zk".to_string()]);
    ignores_on(&cobalt, "Ann", vec!["+zc2".to_string()]);
    let want = hashes(&["zc1", "zr", "zk", "zc2"]);
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let lists = [&radium, &kimchi, &cobalt].map(|w| listed_on(w, "Ann").unwrap_or_default());
        if lists.iter().all(|l| l.iter().copied().collect::<std::collections::BTreeSet<i64>>() == want && l.len() == 4)
        {
            break;
        }
        assert!(
            Instant::now() < until,
            "every change on every session's list: radium {:?}, kimchi {:?}, cobalt {:?}",
            names(&lists[0]),
            names(&lists[1]),
            names(&lists[2])
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    t.close();
}

/// Ann's session in radium sets her chat to friends-only and ignores a name; her login in kimchi starts while radium's
/// game thread is held, and that session logs out before its world reads anything more, its logout's save held back by
/// the database until kimchi's session has joined: kimchi's session holds both changes, the logout's save stores them,
/// and once kimchi's session has set her trade to friends-only and saved, a login in either realm reads all three.
/// A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn a_session_that_logs_out_unanswered_leaves_a_login_its_changes_and_the_saves_keep_them() {
    let Some(t) = two_realms("rgoneunseen", restarts_after(Duration::from_secs(1))) else { return };
    let (radium, kimchi) = (t.world(1).unwrap(), t.world(1001).unwrap());
    ann_in_radium(&t);
    privacy_set(&radium, "Ann", 0, 1);
    ignores_on(&radium, "Ann", vec!["+zr".to_string()]);
    ordered_on(&radium, "Ann", [1, 0, 0, 0], &["zr"]);
    let mut held = character_locked(&t, "radium");
    let (go, gate) = std::sync::mpsc::channel::<()>();
    let leaving = {
        let radium = radium.clone();
        std::thread::spawn(move || {
            let hash = fastrsc_server::protocol::names::username_to_hash("Ann");
            radium
                .server
                .call(move |s| {
                    gate.recv().map_err(|e| e.to_string())?;
                    let p = s.world.online_player(hash).ok_or("offline")?;
                    fastrsc_server::game_server::unregister_at_once(&mut s.world, p).map_err(|e| e.to_string())
                })
                .expect("the logout")
        })
    };
    let login = {
        let kimchi = kimchi.clone();
        std::thread::spawn(move || log_in(&kimchi, "Ann", "secret"))
    };
    ticks_pass(&kimchi, 3);
    go.send(()).unwrap();
    leaving.join().unwrap();
    let (code, _client) = login.join().unwrap();
    assert_ne!(0, code & 0x40, "Ann logs into kimchi: {code}");
    wait_for("Ann in kimchi's world", || listed_on(&kimchi, "Ann").is_some());
    held.commit().expect("radium's logout save let go");
    let hash = fastrsc_server::protocol::names::username_to_hash("Ann");
    wait_for("radium's logout save written", || {
        radium.server.call(move |s| Ok(s.logins.fence.player(hash).is_none())).unwrap()
    });
    let zr = fastrsc_server::protocol::names::username_to_hash("zr");
    assert_eq!(([1, 0, 0, 0], vec![zr]), stored_socials(&radium, "Ann"), "radium's logout stored its changes");
    assert_eq!(Some([1, 0, 0, 0]), privacy_on(&kimchi, "Ann"), "kimchi's session has radium's privacy");
    assert_eq!(Some(vec![zr]), listed_on(&kimchi, "Ann"), "kimchi's session has radium's ignore");
    privacy_set(&kimchi, "Ann", 2, 1);
    ordered_on(&kimchi, "Ann", [1, 0, 1, 0], &["zr"]);
    saved(&kimchi, "Ann");
    for w in [&radium, &kimchi] {
        assert_eq!(([1, 0, 1, 0], vec![zr]), stored_socials(w, "Ann"), "both sessions' changes stored");
    }
    t.close();
}

/// Ann's session in radium sets her chat to friends-only and ignores a name, then its world falls silent in a save of
/// them, the database holding the save back: her login in kimchi is answered at once with both, and sets her trade to
/// friends-only, saved; radium's save, once let go, writes nothing over kimchi's newer one, nor does its logout.
/// A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn a_silent_worlds_save_never_writes_over_a_newer_one() {
    let Some(t) = two_realms("rsilent", restarts_after(Duration::from_secs(1))) else { return };
    let (radium, kimchi) = (t.world(1).unwrap(), t.world(1001).unwrap());
    ann_in_radium(&t);
    privacy_set(&radium, "Ann", 0, 1);
    ignores_on(&radium, "Ann", vec!["+zr".to_string()]);
    ordered_on(&radium, "Ann", [1, 0, 0, 0], &["zr"]);
    let mut held = character_locked(&t, "radium");
    let silent = {
        let radium = radium.clone();
        std::thread::spawn(move || saved(&radium, "Ann"))
    };
    waiting_on_locks(&t, 1);
    let asked = Instant::now();
    let (code, _client) = log_in(&kimchi, "Ann", "secret");
    assert_ne!(0, code & 0x40, "Ann logs into kimchi: {code}");
    let waited = asked.elapsed();
    wait_for("Ann in kimchi's world", || listed_on(&kimchi, "Ann").is_some());
    let zr = fastrsc_server::protocol::names::username_to_hash("zr");
    assert_eq!(Some([1, 0, 0, 0]), privacy_on(&kimchi, "Ann"), "kimchi's session has radium's privacy");
    assert_eq!(Some(vec![zr]), listed_on(&kimchi, "Ann"), "kimchi's session has radium's ignore");
    privacy_set(&kimchi, "Ann", 2, 1);
    ordered_on(&kimchi, "Ann", [1, 0, 1, 0], &["zr"]);
    saved(&kimchi, "Ann");
    held.commit().expect("radium's save let go");
    silent.join().unwrap();
    for w in [&radium, &kimchi] {
        assert_eq!(([1, 0, 1, 0], vec![zr]), stored_socials(w, "Ann"), "kimchi's save stands");
    }
    logged_out(&radium, "Ann");
    for w in [&radium, &kimchi] {
        assert_eq!(([1, 0, 1, 0], vec![zr]), stored_socials(w, "Ann"), "radium's logout writes nothing older");
    }
    assert!(waited < Duration::from_secs(4), "answered without waiting on the silent world: {waited:?}");
    t.close();
}

/// Ann in radium and in cobalt, cobalt's session changing her ignores all the while, each name it adds taken off ten
/// changes later: a login of hers in kimchi misses none of cobalt's changes, neither those that came before its own
/// session showed in cobalt nor after, and makes none twice.
/// A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn a_login_misses_no_change_of_a_third_realms_session_changing_all_through_it() {
    let worlds = [(1, "One"), (1001, "Kimchi"), (2001, "Cobalt")];
    let Some(t) = realms("rhandover3", &worlds, restarts_after(Duration::from_secs(1))) else { return };
    let (radium, kimchi, cobalt) = (t.world(1).unwrap(), t.world(1001).unwrap(), t.world(2001).unwrap());
    ann_in_radium(&t);
    cobalt.server.call(|s| admitted(s, "Ann", 0)).expect("Ann in cobalt");
    let hash = fastrsc_server::protocol::names::username_to_hash("Ann");
    let sessions = |w: &fastrsc_daemon::deployment::World| {
        w.server.call(move |s| Ok(s.world.social.backbone.sessions_elsewhere(hash, true).len())).unwrap()
    };
    wait_for("radium sees Ann in cobalt", || sessions(&radium) == 1);
    wait_for("cobalt sees Ann in radium", || sessions(&cobalt) == 1);
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let spam = {
        let (cobalt, stop) = (cobalt.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut k = 0;
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                let mut ops = vec![format!("+zc{k}")];
                if k >= 10 {
                    ops.push(format!("-zc{}", k - 10));
                }
                ignores_on(&cobalt, "Ann", ops);
                k += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            k
        })
    };
    std::thread::sleep(Duration::from_millis(300));
    let (code, _client) = log_in(&kimchi, "Ann", "secret");
    assert_ne!(0, code & 0x40, "Ann logs into kimchi: {code}");
    wait_for("Ann in kimchi's world", || listed_on(&kimchi, "Ann").is_some());
    wait_for("cobalt sees Ann in kimchi", || sessions(&cobalt) == 2);
    std::thread::sleep(Duration::from_millis(300));
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let made = spam.join().unwrap();
    assert!(made >= 30, "cobalt changed her list all through the login: {made}");
    let now = listed_on(&cobalt, "Ann").unwrap();
    assert_eq!(10, now.len(), "the last ten names cobalt added listed there");
    wait_for("radium's list in step", || listed_on(&radium, "Ann").as_ref() == Some(&now));
    wait_for("kimchi's list in step", || listed_on(&kimchi, "Ann").as_ref() == Some(&now));
    t.close();
}

/// Ann's logins in radium and in kimchi at once, each world's game thread held until both are ready to log her in, each
/// session making its first change as it joins, before it sees the other's session: each session ends up with both,
/// and with every change after. A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn logins_in_two_realms_that_cross_on_the_bus_miss_neither_sessions_changes() {
    let Some(t) = two_realms("rcrossed", restarts_after(Duration::from_secs(1))) else { return };
    logins_that_cross(t, &[1, 1001]);
}

/// Ann's logins in radium, kimchi and cobalt at once, each world's game thread held until all three are ready to log her
/// in, each session making its first change as it joins, before it sees another's session: each session ends up with
/// all three, and with every change after.
/// A deliberate deviation (design §2, D-socials-every-realm).
#[test]
fn logins_in_three_realms_that_cross_on_the_bus_miss_no_sessions_changes() {
    let worlds = [(1, "One"), (1001, "Kimchi"), (2001, "Cobalt")];
    let Some(t) = realms("rcrossed3x", &worlds, restarts_after(Duration::from_secs(1))) else { return };
    logins_that_cross(t, &[1, 1001, 2001]);
}

/// Ann made, then logged in at once on each of `numbers`' worlds, each world's game thread held until every world is
/// ready to, each session making its first change at once and its second once it sees every other session: every
/// session's list ends up with every change.
fn logins_that_cross(t: TwoRealms, numbers: &[i32]) {
    ann_made(&t);
    let worlds: Vec<_> = numbers.iter().map(|&n| t.world(n).unwrap()).collect();
    let hash = fastrsc_server::protocol::names::username_to_hash("Ann");
    let sessions = |w: &fastrsc_daemon::deployment::World| {
        w.server.call(move |s| Ok(s.world.social.backbone.sessions_elsewhere(hash, true).len())).unwrap()
    };
    let all = Arc::new(std::sync::Barrier::new(worlds.len()));
    let crossing: Vec<_> = worlds
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let (w, all) = (w.clone(), all.clone());
            std::thread::spawn(move || {
                w.server
                    .call(move |s| {
                        all.wait();
                        admitted(s, "Ann", 0)?;
                        ignore_packets(s, "Ann", &[format!("+early{i}")])
                    })
                    .expect("Ann in, and her first change")
            })
        })
        .collect();
    for (i, c) in crossing.into_iter().enumerate() {
        let early = fastrsc_server::protocol::names::username_to_hash(&format!("early{i}"));
        assert!(c.join().unwrap().contains(&early), "each session's first change on its own list");
    }
    for w in &worlds {
        wait_for("every other session seen", || sessions(w) == worlds.len() - 1);
    }
    let mut want = std::collections::BTreeSet::new();
    for (i, w) in worlds.iter().enumerate() {
        ignores_on(w, "Ann", vec![format!("+late{i}")]);
        want.insert(fastrsc_server::protocol::names::username_to_hash(&format!("early{i}")));
        want.insert(fastrsc_server::protocol::names::username_to_hash(&format!("late{i}")));
    }
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let lists: Vec<Vec<i64>> = worlds.iter().map(|w| listed_on(w, "Ann").unwrap_or_default()).collect();
        if lists
            .iter()
            .all(|l| l.len() == want.len() && l.iter().copied().collect::<std::collections::BTreeSet<_>>() == want)
        {
            break;
        }
        assert!(
            Instant::now() < until,
            "every session's changes on every list within 30 s: {:?}",
            lists.iter().map(|l| names(l)).collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    t.close();
}
