//! The website's memory asks (docs/hosted-engine.md §10.1) of the one process's deployment, end to end: the worlds booted
//! as `fastrsc-deployment` boots them, their routes served on the process's WebSocket port as it serves them
//! (`realm_site::serve`), a hosted engine on the realm's hub in the process as the deployment's engine connects, and the
//! ask sent as the website sends it, with its own map token. Needs the test data root (`FASTRSC_DATA_ROOT`) and
//! Postgres's binaries.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
#[path = "../../world/tests/common/mod.rs"]
mod world_common;

use common::{HeldPort, Postgres};
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment_config::DeploymentConfig;
use fastrsc_backbone::sql::{P, get};
use fastrsc_daemon::deployment::Worlds;
use fastrsc_engine_link::{FromServer, MemoryAnswer, MemoryAsk, ToServer};
use fastrsc_map::json::Node;
use fastrsc_map::map_token::{Audience, MapToken};
use fastrsc_server::net::engine_inproc;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TREE: &[u8] = br#"{"t":"obj","id":1,"items":[]}"#;

/// The website's own token for `realm` (`MapTokens::site`), signed by key `id`.
fn site_token(realm: &str, id: i64, key: &[u8]) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    MapToken {
        realm: realm.into(),
        audience: Audience::Site,
        login: None,
        characters: Vec::new(),
        group: -1,
        chat: false,
        pms: false,
        details: false,
        follows: Vec::new(),
        control: Vec::new(),
        session: None,
        checked_ms: 0,
        expires: now + 100,
    }
    .sign(id, key)
}

/// `body` posted to `path` on `port` with `token` as the website posts it: the answer's status and body.
fn post(port: u16, path: &str, token: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).expect("the port");
    s.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).expect("the answer");
    let text = String::from_utf8_lossy(&out).into_owned();
    let status = text.get(9..12).and_then(|s| s.parse().ok()).unwrap_or(0);
    let body = text.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default();
    // The JSON, whatever the framing: chunked, its one chunk.
    let json = match (body.find('{'), body.rfind('}')) {
        (Some(a), Some(b)) => body[a..=b].to_string(),
        _ => body,
    };
    (status, json)
}

/// A bot's store read from the memory page, as the website asks it for a `bot` store: world 0, its character by id
/// and name. The process's own engine is asked, and its answer is the page's.
#[test]
fn a_bot_stores_read_reaches_the_processs_engine_and_is_answered() {
    let Some(root) = world_common::data_root() else { return };
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let made = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc memory"), "rmemory")
        .expect("a scratch database");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("deployment-memory-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let kept = dir.join("sleep");
    std::fs::create_dir_all(kept.join("cache").join("colourful")).unwrap();
    std::fs::write(kept.join("words"), "asleep\n").unwrap();
    let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../server/tests/vectors/sleep-pictures/binary.png");
    std::fs::copy(picture, kept.join("cache").join("colourful").join("sleep_asleep_0.png")).unwrap();
    let held = HeldPort::take();
    let port = held.number;
    let props = [
        format!("database.url=jdbc:postgresql://{}/{}", pg.host(), made.database),
        "database.user=postgres".to_string(),
        "database.pool=6".to_string(),
        "bus=postgres".to_string(),
        "heartbeat_seconds=1".to_string(),
        "realms=kimchi".to_string(),
        "world.1001.name=kimchi-1001".to_string(),
        "world.1001.realm=kimchi".to_string(),
        format!("world.1001.data_root={}", root.display()),
        "world.1001.conf=uranium.conf".to_string(),
        format!(
            "world.1001.overrides=server_port=0, session_id_sender_timer=0, bind_address=127.0.0.1, \
             fastrsc_websocket=true, fastrsc_websocket_port={port}, fastrsc_websocket_name=kimchi-1, \
             sleepword_words={}, sleepword_cache={}, sleepword_cache_variants=1",
            kept.join("words").display(),
            kept.join("cache").display()
        ),
        "world.1001.store_lanes=1".to_string(),
        format!("world.1001.log_dir={}", dir.join("logs").display()),
    ];
    let file = dir.join("deployment.properties");
    std::fs::write(&file, props.join("\n") + "\n").unwrap();
    let config = DeploymentConfig::read(&file).expect("the deployment's config");
    let worlds = Arc::new(Worlds::boot(config.clone(), Arc::new(|_| {})).expect("the world boots"));
    let settings = fastrsc_daemon::realm_site::settings(&file).expect("the site's settings");
    let _ports = fastrsc_daemon::realm_site::serve(&worlds, &config, &settings).expect("the routes");

    let db = Database::reader(made.clone());
    let secret = b"kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk".to_vec();
    let key = db
        .tx(|c| {
            let rows = c.query(
                "INSERT INTO map_token_keys (secret) VALUES (?) RETURNING id",
                &[P::Bytes(Some(secret.clone()))],
            )?;
            Ok(get::long(&rows[0], 1)?)
        })
        .expect("the website's key");

    // The engine as the deployment's connects it (bot-lang-rs/engine/deploy), each MEMORY ask kept and answered done.
    let hub = worlds.engines().hub("kimchi").expect("the realm's hub");
    let (link, mut incoming) = engine_inproc::open(&hub, Arc::new(|_| {}));
    link.take(ToServer::Hello(fastrsc_engine_link::PROTOCOL));
    let asked: Arc<Mutex<Vec<MemoryAsk>>> = Arc::default();
    let engine = {
        let (link, asked) = (link.clone(), asked.clone());
        std::thread::spawn(move || {
            while let Ok(m) = incoming.read() {
                if let FromServer::Memory(a) = m {
                    link.take(ToServer::MemoryAnswer(Box::new(MemoryAnswer {
                        ask: a.ask,
                        outcome: fastrsc_engine_link::MEMORY_DONE,
                        version: 3,
                        kept: 5,
                        cap: 65_536,
                        why: String::new(),
                        tree: TREE.to_vec(),
                        part: fastrsc_engine_link::PART_BASE,
                        bytes: Vec::new(),
                    })));
                    asked.lock().unwrap().push(*a);
                }
            }
        })
    };

    let ask = r#"{"op":"memory","user":4,"store":"bot","characterId":77,"character":"Ann","world":0,"id":1}"#;
    let (status, body) = post(port, "/api/realms/kimchi/memory", &site_token("kimchi", key, &secret), ask);
    assert_eq!(200, status, "the ask answered: {body}");
    let a = Node::parse(&body).expect("JSON");
    assert_eq!("done", a.path("outcome").as_string_or(""), "the engine's answer, not the process's refusal: {body}");
    assert_eq!(5, a.path("kept").as_long_or(0), "{body}");
    assert_eq!(
        vec![(fastrsc_engine_link::STORE_BOT, "u4".to_string(), "Ann".to_string())],
        asked.lock().unwrap().iter().map(|a| (a.store, a.user.clone(), a.character.clone())).collect::<Vec<_>>(),
        "the engine asked once, of Ann's store"
    );

    let (status, _) = post(port, "/api/realms/kimchi/memory", &site_token("radium", key, &secret), ask);
    assert_eq!(401, status, "another realm's token");

    link.close();
    worlds.close();
    engine.join().unwrap();
    db.close();
    let _ = std::fs::remove_dir_all(&dir);
}
