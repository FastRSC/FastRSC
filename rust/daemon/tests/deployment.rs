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
/// world listening on a port of its own, of the kimchi realm past number 1000 and of the radium realm below, its log
/// in `dir`/logs; `extra` lines after.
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
        "realms=radium, kimchi".to_string(),
    ];
    for (n, name) in worlds {
        props.push(format!("world.{n}.name={name}"));
        props.push(format!("world.{n}.realm={}", if *n > 1000 { "kimchi" } else { "radium" }));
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

/// A free port, for a test's settings that must name one.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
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
    let (shared, own) = (free_port(), free_port());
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
    let root = world_common::data_root()?;
    let bin = common::pg_bin()?;
    let pg = Postgres::start(&bin);
    let made = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc realms"), name)
        .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let props = properties(&dir, &root, &pg.host(), &made.database, &[(1, "One"), (1001, "Kimchi")], &[]);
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
/// world as a login holds it, then in its region and the world list, its timers started as a login's.
fn admitted(server: &mut fastrsc_server::GameServer, name: &str, k: usize) -> Result<(), String> {
    use fastrsc_server::persist::new_character::NewCharacter;
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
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
    let row = store.claim(&read.row, false).join().map_err(|e| e.to_string())?.ok_or("held elsewhere")?;
    let prayers = server.world.image.definitions.prayers.len();
    let mut q = fastrsc_server::model::Player::new(name.to_string(), hash, skills, prayers);
    q.set_database_id(row.id);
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
/// in. Kimchi's world is the same world all the while, its player in it, its ticks going on.
#[test]
fn a_realms_fail_fast_stops_and_boots_it_again_alone_while_the_other_realm_plays_on() {
    let Some(t) = two_realms("rfailfast", restarts_after(Duration::from_secs(1))) else { return };
    let (radium, kimchi) = (t.world(1).unwrap(), t.world(1001).unwrap());
    radium.server.call(|s| admitted(s, "Rad", 0)).expect("Rad in radium");
    kimchi.server.call(|s| admitted(s, "Kim", 0)).expect("Kim in kimchi");
    let fresh = radium.server.call(|s| Ok(s.world.content.objects())).unwrap();
    touched(&radium, "Rad", Some(4321));
    let before = keys(&t.dir, "One");
    assert_eq!(1, before.len(), "a key a boot");
    let kimchi_from = tick(&kimchi);
    let since = Instant::now();

    (radium.server.fails_fast())("a test's programming bug".to_string());
    let mut last = (Instant::now(), tick(&kimchi));
    let mut longest = Duration::ZERO;
    let until = Instant::now() + Duration::from_secs(60);
    while t.realm("radium").starts < 2 || t.realm("radium").phase != fastrsc_daemon::deployment::Phase::Up {
        assert!(Instant::now() < until, "radium not up again within 60 s: {:?}", t.realm("radium"));
        touched(&kimchi, "Kim", None);
        let now = tick(&kimchi);
        if now > last.1 {
            last = (Instant::now(), now);
        }
        longest = longest.max(last.0.elapsed());
        std::thread::sleep(Duration::from_millis(100));
    }
    let took = since.elapsed();
    let ticked = tick(&kimchi) - kimchi_from;

    let again = t.world(1).expect("radium's world again");
    assert!(!Arc::ptr_eq(&again, &radium), "a new boot of radium's world");
    assert!(Arc::ptr_eq(&t.world(1001).unwrap(), &kimchi), "kimchi's world the same one");
    assert!(online(&kimchi, "Kim"), "Kim still in kimchi");
    assert!(longest < Duration::from_secs(5), "kimchi's ticks stood still for {longest:?}");
    assert!(ticked * 640 >= took.as_millis() as i64 / 2, "kimchi ticked {ticked} times in {took:?}");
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
