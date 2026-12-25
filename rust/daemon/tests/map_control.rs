//! `MapControlLiveTest.FromTheMap`'s first case against the daemon's world as it runs: its game thread and inbox, its
//! bot transport on the JVM's WebSocket endpoint with the map links on it, its logins and its store on a Postgres of
//! the test's. A map link's CONTROL starts a session, which logs in as the custom client with no credential of its
//! own, joins and is granted; its COMMANDs are the player's packets; its logout ends the control, CONTROLLED 2, 0, and
//! the id starts a session again. What the map's controls call back into the world goes through the world's inbox,
//! never in place: a call back in place would take the controls again within their own work, which panics.
//! A deliberate deviation (design §2, D-map-control).
//!
//! `MapControlLiveTest.TakenOver`'s first case too: a launcher's bot link logs in the character a map control's session
//! plays, here, taking it over: the map's session logs out, the launcher's joins, and the control controls it.
//!
//! Needs the test data root (`FASTRSC_DATA_ROOT`) and the Postgres binaries (`FASTRSC_PG_BIN`).

#[path = "../../backbone/tests/common/mod.rs"]
mod pg;
#[path = "../src/store.rs"]
mod store;
#[path = "../../world/tests/common/mod.rs"]
mod world_common;

use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_bot_transport::wire::{self, Frame, In, Out};
use fastrsc_map::map_token::{Audience, MapToken};
use fastrsc_server::countdown;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, WorldThread};
use fastrsc_server::login::session_tokens;
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::net::map_control;
use fastrsc_server::persist::NewCharacter;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WAIT: Duration = Duration::from_secs(20);
/// The realm of a host of one world (`WorldHost.realm`).
const REALM: &str = "world";
const NAME: &str = "jvm-a";
const WALK: i32 = 187;
const LOGOUT: i32 = 102;

/// One masked binary WebSocket message of `b`.
fn masked(b: &[u8]) -> Vec<u8> {
    let mut m = vec![0x82];
    if b.len() < 126 {
        m.push(0x80 | b.len() as u8);
    } else {
        m.push(0x80 | 126);
        m.extend_from_slice(&(b.len() as u16).to_be_bytes());
    }
    let mask = [1u8, 2, 3, 4];
    m.extend_from_slice(&mask);
    m.extend(b.iter().enumerate().map(|(i, x)| x ^ mask[i & 3]));
    m
}

/// A WebSocket's binary messages' payloads as one stream, its close the stream's end.
struct Messages {
    socket: TcpStream,
    left: usize,
}

impl Read for Messages {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.left == 0 {
            let mut head = [0u8; 2];
            if self.socket.read_exact(&mut head).is_err() {
                return Ok(0);
            }
            let op = head[0] & 0x0F;
            let mut n = u64::from(head[1] & 0x7F);
            if n == 126 {
                let mut l = [0u8; 2];
                self.socket.read_exact(&mut l)?;
                n = u64::from(u16::from_be_bytes(l));
            } else if n == 127 {
                let mut l = [0u8; 8];
                self.socket.read_exact(&mut l)?;
                n = u64::from_be_bytes(l);
            }
            if op == 8 {
                return Ok(0);
            }
            if op != 2 && op != 0 {
                let mut skip = vec![0u8; n as usize];
                self.socket.read_exact(&mut skip)?;
                continue;
            }
            self.left = n as usize;
        }
        let want = buf.len().min(self.left);
        let r = self.socket.read(&mut buf[..want])?;
        self.left -= r;
        Ok(r)
    }
}

/// `TestMapLink`: a page's map link on the endpoint, its frames read as they come.
struct Page {
    out: TcpStream,
    frames: Receiver<Option<Frame>>,
}

impl Page {
    fn open(port: u16) -> Page {
        Page::upgrade(port, "fastrsc-map.1")
    }

    /// A link on the endpoint with `subprotocol`: a map link's, or a bot link's.
    fn upgrade(port: u16, subprotocol: &str) -> Page {
        let s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("the endpoint");
        let mut out = s.try_clone().unwrap();
        write!(
            out,
            "GET /ws/{NAME} HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Protocol: {subprotocol}\r\n\r\n"
        )
        .unwrap();
        let mut head = Vec::new();
        let mut one = [0u8; 1];
        let mut reader = s.try_clone().unwrap();
        while !head.ends_with(b"\r\n\r\n") {
            reader.read_exact(&mut one).unwrap();
            head.push(one[0]);
        }
        let head = String::from_utf8(head).unwrap();
        assert!(head.starts_with("HTTP/1.1 101"), "{head}");
        let (tx, rx) = channel();
        let mut stream = Messages { socket: s.try_clone().unwrap(), left: 0 };
        std::thread::spawn(move || {
            while let Ok(Some(f)) = wire::read(&mut stream, 16 << 20) {
                if tx.send(Some(f)).is_err() {
                    return;
                }
            }
            let _ = tx.send(None);
        });
        Page { out: s, frames: rx }
    }

    fn send(&mut self, b: &[u8]) {
        self.out.write_all(&masked(b)).expect("the link takes a frame");
    }

    fn hello(&mut self, token: &str) {
        let mut b = wire::PREAMBLE.to_vec();
        let mut f = Out::new();
        f.frame(wire::control(wire::HELLO), &Out::with_capacity(512).str("test").str(token).uv(0));
        b.extend_from_slice(f.array());
        self.send(&b);
    }

    fn control(&mut self, kind: u64, body: Out) {
        let mut f = Out::new();
        f.frame(wire::control(kind), &body);
        let b = f.array().to_vec();
        self.send(&b);
    }

    fn next(&mut self) -> Frame {
        match self.frames.recv_timeout(WAIT) {
            Ok(Some(f)) => f,
            Ok(None) | Err(RecvTimeoutError::Disconnected) => panic!("the link closed"),
            Err(RecvTimeoutError::Timeout) => panic!("no frame within {WAIT:?}"),
        }
    }

    fn control_of(&mut self, id: u64, world: u64, name: &str) {
        self.control(map_control::CONTROL, Out::with_capacity(32).uv(id).uv(world).str(name));
    }

    fn command(&mut self, id: u64, packets: &[u8]) {
        self.control(map_control::COMMAND, Out::with_capacity(packets.len() + 8).uv(id).raw(packets));
    }

    /// The next CONTROLLED: the control's id, its state and its code; other frames passed over, an ERROR failing.
    fn controlled(&mut self) -> (u64, i32, i32) {
        loop {
            let f = self.next();
            if f.kind() == wire::ERROR {
                let mut i = In::new(&f.payload);
                panic!("an ERROR: {} {}", i.uv().unwrap_or(0), i.str(1 << 16).unwrap_or_default());
            }
            if f.kind() == map_control::CONTROLLED {
                let mut i = In::new(&f.payload);
                return (i.uv().unwrap(), i32::from(i.u8().unwrap()), i32::from(i.u8().unwrap()));
            }
        }
    }

    /// `MapPlay.play`: a control of `name` on `world` asked for as `id`, and granted.
    fn play(&mut self, id: u64, world: u64, name: &str) {
        self.control_of(id, world, name);
        let (got, state, code) = self.controlled();
        assert_eq!((id, map_control::GRANTED), (got, state), "{name} granted: CONTROLLED {state}, {code}");
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.out.shutdown(Shutdown::Both);
    }
}

/// The custom client's packet: a u16 length counting the opcode, the opcode, the payload (`CustomPackets`).
fn packet(opcode: i32, payload: &[u8]) -> Vec<u8> {
    let length = payload.len() + 1;
    let mut out = vec![(length >> 8) as u8, length as u8, opcode as u8];
    out.extend_from_slice(payload);
    out
}

fn walk(x: i32, y: i32) -> Vec<u8> {
    let mut p = (x as i16).to_be_bytes().to_vec();
    p.extend_from_slice(&(y as i16).to_be_bytes());
    packet(WALK, &p)
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}

/// `MapPlay`'s token: the user's website session's, which may play `control`.
fn token(key_id: i64, key: &[u8], control: &[&str]) -> String {
    MapToken {
        realm: REALM.into(),
        audience: Audience::Owner,
        login: Some("ann-user".into()),
        characters: vec!["Ann".into()],
        group: -1,
        chat: false,
        pms: false,
        details: false,
        follows: Vec::new(),
        control: control.iter().map(|s| s.to_string()).collect(),
        session: Some("s-one".into()),
        checked_ms: now_ms(),
        expires: now_ms() / 1000 + 100,
    }
    .sign(key_id, key)
}

/// Waits for `test` to hold.
fn wait_for(what: &str, mut test: impl FnMut() -> bool) {
    let until = Instant::now() + WAIT;
    while !test() {
        assert!(Instant::now() < until, "{what}: not within {WAIT:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The world, its store on the test's Postgres, its endpoint's port.
struct Played {
    world: WorldThread,
    store: Option<store::WorldStore>,
    endpoint: u16,
    key: (i64, Vec<u8>),
    _pg: pg::Postgres,
    _port: pg::HeldPort,
}

impl Drop for Played {
    fn drop(&mut self) {
        self.world.close();
        if let Some(s) = self.store.take() {
            s.close();
        }
    }
}

impl Played {
    fn boot(name: &str) -> Option<Played> {
        Played::boot_with(name, &[])
    }

    /// The world booted with `more` overrides besides the test's own.
    fn boot_with(name: &str, more: &[(&str, &str)]) -> Option<Played> {
        let data_root = world_common::data_root()?;
        let bin = pg::pg_bin()?;
        let pg = pg::Postgres::start(&bin);
        let port = pg::HeldPort::take();
        let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("map-control-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&logs);
        let kept = logs.join("sleep");
        std::fs::create_dir_all(kept.join("cache").join("colourful")).expect("the cache");
        std::fs::write(kept.join("words"), "asleep\n").expect("the words");
        let picture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../server/tests/vectors/sleep-pictures/binary.png");
        std::fs::copy(picture, kept.join("cache").join("colourful").join("sleep_asleep_0.png")).expect("the picture");
        let endpoint = port.number.to_string();
        let words = kept.join("words").display().to_string();
        let cache = kept.join("cache").display().to_string();
        let overrides: BTreeMap<String, String> = [
            ("server_name", name),
            ("server_port", "0"),
            ("session_id_sender_timer", "0"),
            ("enforce_custom_client_version", "false"),
            ("max_logins_per_second", "1000"),
            ("max_connections_per_second", "1000"),
            ("fastrsc_websocket", "true"),
            ("fastrsc_websocket_port", endpoint.as_str()),
            ("fastrsc_websocket_name", NAME),
            ("upstream_websocket", "false"),
            ("sleepword_words", words.as_str()),
            ("sleepword_cache", cache.as_str()),
            ("sleepword_cache_variants", "1"),
        ]
        .iter()
        .chain(more)
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let world = WorldThread::start(Boot {
            data_root,
            conf: "uranium.conf".to_string(),
            overrides,
            log: Arc::new(ServerLog::open(&logs, name).expect("the log")),
            process: Arc::new(countdown::Process::default()),
            exit: None,
            zone: None,
            content: None,
            engines: None,
            engine_hub: None,
            hosted_owners: None,
            bot_host: None,
        })
        .expect("the world boots");
        let boot = world.call(store::Boot::of).expect("the store's boot");
        let opened = store::WorldStore::open(&pg.host(), "postgres", boot).expect("the world's store");
        let (characters, auctions, clans) = (opened.characters(), opened.auctions(), opened.clans());
        world
            .call(move |server| {
                let skills = SkillTable::of(&server.config);
                let ann = NewCharacter {
                    username: "Ann".into(),
                    password: "unused".into(),
                    creation_ip: "127.0.0.1".into(),
                    last_ip: "203.0.113.9".into(),
                    group_id: 10,
                    x: 120,
                    y: 648,
                    created_at: 1_000,
                    last_login: 1,
                    level: skills.min_levels.clone(),
                    xp: skills.new_xp(),
                };
                characters.create(ann).join().map_err(|e| e.to_string())?;
                server.logins.store_at(characters);
                server.stores_at(Some(auctions), Some(Box::new(clans))).map_err(|e| e.to_string())
            })
            .expect("Ann made and the store attached");
        world.store_attached(opened.characters());
        let key = map_key(&pg);
        world.start_live_ticks(0, 0).expect("the live ticks");
        Some(Played { world, store: Some(opened), endpoint: port.number, key, _pg: pg, _port: port })
    }

    fn link(&self) -> Page {
        let mut p = Page::open(self.endpoint);
        p.hello(&token(self.key.0, &self.key.1, &["Ann"]));
        let f = p.next();
        let mut i = In::new(&f.payload);
        assert_eq!(wire::WELCOME, f.kind(), "welcomed: {} {}", i.uv().unwrap_or(0), i.str(1 << 16).unwrap_or_default());
        p
    }

    /// `MapPlay.launcher`: a bot link signed in by a launcher's session of Ann's user, welcomed.
    fn launcher(&self) -> Page {
        let token = launcher_token(&self._pg);
        let mut p = Page::upgrade(self.endpoint, wire::SUBPROTOCOL);
        let mut b = wire::PREAMBLE.to_vec();
        let mut f = Out::new();
        f.frame(wire::control(wire::HELLO), &Out::with_capacity(64).str("test/1").str(&token).uv(0));
        b.extend_from_slice(f.array());
        p.send(&b);
        let f = p.next();
        let mut i = In::new(&f.payload);
        assert_eq!(wire::WELCOME, f.kind(), "welcomed: {} {}", i.uv().unwrap_or(0), i.str(1 << 16).unwrap_or_default());
        p
    }

    /// What `read` makes of Ann's player; none while she is not in the world.
    fn ann<T: Send + 'static>(
        &self,
        read: impl FnOnce(&fastrsc_server::model::Player) -> T + Send + 'static,
    ) -> Option<T> {
        let hash = fastrsc_server::protocol::names::username_to_hash("Ann");
        self.world
            .call(move |server| Ok(server.world.online_player(hash).map(|p| read(server.world.player(p)))))
            .expect("the world answers")
    }
}

/// A connection to the world's scratch database, the one database the test's Postgres holds but its own.
fn scratch(pg: &pg::Postgres) -> Conn {
    let mut c = Conn::connect(&pg.target("postgres", "scratch")).expect("a connection");
    let found = c
        .query(
            "SELECT datname FROM pg_database WHERE datname NOT IN ('postgres', 'template0', 'template1') \
             AND NOT datistemplate",
            &[],
        )
        .expect("the databases");
    assert_eq!(1, found.len(), "the world's scratch database alone");
    let database = get::string(&found[0], 1).expect("a name");
    Conn::connect(&pg.target(&database, "scratch")).expect("a connection to the world's database")
}

/// `MapPlay.characters`' launcher session: a session token of kind launcher of Ann's user, whose online limit is
/// raised past one, made in the world's scratch database.
fn launcher_token(pg: &pg::Postgres) -> String {
    let mut n = 0;
    let token = session_tokens::mint(&mut |bound| {
        n += 7;
        n % bound
    });
    let mut c = scratch(pg);
    c.query("UPDATE users SET online_limit = 100", &[]).expect("the limit");
    let made = c
        .query(
            "INSERT INTO session_tokens (token_hash, kind, user_id, created_ms, expires_ms, idle_ms) \
             SELECT ?, 'launcher', a.user_id, 0, 9000000000000, 600000 FROM accounts a \
             WHERE lower(a.username) = lower(?) RETURNING 1",
            &[P::Bytes(Some(session_tokens::digest(&token).to_vec())), P::Str(Some("Ann".into()))],
        )
        .expect("the session");
    assert_eq!(1, made.len(), "the session");
    c.commit().expect("the session committed");
    token
}

/// The deployment's map token key (`map_token_keys`), made in the world's scratch database: its id and secret.
fn map_key(pg: &pg::Postgres) -> (i64, Vec<u8>) {
    let mut c = scratch(pg);
    let secret = b"kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk".to_vec();
    let made = c
        .query("INSERT INTO map_token_keys (secret) VALUES (?) RETURNING id", &[P::Bytes(Some(secret.clone()))])
        .expect("the key made");
    c.commit().expect("the key committed");
    (get::long(&made[0], 1).expect("its id"), secret)
}

#[test]
fn a_session_the_map_starts_plays_as_a_client_and_logs_out() {
    let Some(m) = Played::boot("mapplay") else { return };
    let mut l = m.link();
    l.play(0, 1, "Ann");
    wait_for("Ann logged in from the map", || m.ann(|_| ()).is_some());
    assert_eq!(Some(true), m.ann(|p| p.map_controlled), "a session the map started");

    let (x, y) = m.ann(|p| (p.mob.x, p.mob.y)).expect("Ann");
    l.command(0, &walk(x + 3, y));
    wait_for("walked three tiles east", || m.ann(move |p| (p.mob.x, p.mob.y)) == Some((x + 3, y)));

    // A player logs out once ten seconds have passed since the world's clock began, as its combat timer stands.
    let hash = fastrsc_server::protocol::names::username_to_hash("Ann");
    wait_for("Ann may log out", || {
        m.world
            .call(move |s| Ok(s.world.online_player(hash).is_some_and(|p| s.world.can_logout(p, 0))))
            .expect("the world answers")
    });
    l.command(0, &packet(LOGOUT, &[]));
    assert_eq!((0, map_control::ENDED, map_control::LOGGED_OUT), l.controlled(), "logged out: CONTROLLED 2, 0");
    wait_for("Ann out of the world", || m.ann(|_| ()).is_none());
    l.command(0, &walk(x, y));
    l.play(0, 1, "Ann");
    wait_for("the id free again: a new session from the map", || m.ann(|_| ()).is_some());
}

/// Under public_clients_only a session from an address not public is an operator-local account's, its address written
/// on the account nowhere: the account's stored one stands, a deliberate deviation (design §2, D-public-clients).
#[test]
fn an_operator_local_session_records_the_accounts_stored_address() {
    let more = [("public_clients_only", "true"), ("operator_local_accounts", "Ann")];
    let Some(m) = Played::boot_with("maplocal", &more) else { return };
    let mut l = m.link();
    l.play(0, 1, "Ann");
    wait_for("Ann logged in from the map", || m.ann(|_| ()).is_some());
    assert_eq!(Some(true), m.ann(|p| p.operator_local), "an operator-local session");
    assert_eq!(Some("203.0.113.9".to_string()), m.ann(|p| p.recorded_ip().to_string()), "the stored address");
}

#[test]
fn a_launcher_login_on_the_same_world_takes_over_and_the_controls_follow() {
    let Some(m) = Played::boot("maptakeover") else { return };
    let mut l = m.link();
    l.play(0, 1, "Ann");
    wait_for("the map's session", || m.ann(|_| ()).is_some());
    std::thread::sleep(Duration::from_secs(4));
    let mut launcher = m.launcher();
    launcher.control(wire::OPEN, Out::with_capacity(32).uv(0).uv(1).uv(10010).str("Ann").i64(0).bytes(&[]));
    let until = Instant::now() + Duration::from_secs(15);
    let status = loop {
        assert!(Instant::now() < until, "answered once the map's session is out: no OPENED within 15 s");
        let f = launcher.next();
        if f.kind() == wire::ERROR {
            let mut i = In::new(&f.payload);
            panic!("an ERROR: {} {}", i.uv().unwrap_or(0), i.str(1 << 16).unwrap_or_default());
        }
        if !f.data() && f.kind() == wire::OPENED {
            let mut i = In::new(&f.payload);
            assert_eq!(0, i.uv().unwrap(), "channel 0");
            break i.u8().unwrap();
        }
    };
    assert_eq!(wire::OK, status, "the launcher takes it over");
    wait_for("the launcher's session in the world", || m.ann(|p| !p.map_controlled) == Some(true));
    let (x, y) = m.ann(|p| (p.mob.x, p.mob.y)).expect("Ann");
    l.command(0, &walk(x + 2, y));
    wait_for("the map's control now controls the launcher's session", || m.ann(move |p| p.mob.x) == Some(x + 2));
}
