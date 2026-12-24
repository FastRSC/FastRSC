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
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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
        format!("database.url=jdbc:postgresql://{}/{}", pg.host(), made.database),
        "database.user=postgres".to_string(),
        "database.pool=6".to_string(),
        "bus=postgres".to_string(),
        "heartbeat_seconds=1".to_string(),
        "realms=radium, kimchi".to_string(),
    ];
    for (n, name) in [(1, "One"), (2, "Two")] {
        props.push(format!("world.{n}.name={name}"));
        props.push(format!("world.{n}.realm=radium"));
        props.push(format!("world.{n}.data_root={}", root.display()));
        props.push(format!("world.{n}.conf=uranium.conf"));
        props.push(format!("world.{n}.overrides=server_port=0, session_id_sender_timer=0, {sleep}"));
        props.push(format!("world.{n}.store_lanes=2"));
        props.push(format!("world.{n}.log_dir={}", dir.join("logs").display()));
    }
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
        let mut c = TcpStream::connect(("127.0.0.1", w.server.port())).expect("the world listens");
        c.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
        let mut id = [0u8; 4];
        c.read_exact(&mut id).expect("a session id");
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
