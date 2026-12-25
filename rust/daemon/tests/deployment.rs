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
/// world of the radium realm listening on a port of its own, its log in `dir`/logs; `extra` lines after.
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
        props.push(format!("world.{n}.realm=radium"));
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
    assert!(exits.lock().unwrap().is_empty(), "no world failed fast");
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
    assert!(exits.lock().unwrap().is_empty(), "no world failed fast in the outage");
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
    assert!(exits.lock().unwrap().is_empty(), "no world failed fast");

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
