//! `SteppedWorld`'s seats: a world of the data root's `uranium.conf` stepped tick by tick in lockstep, its store on a
//! Postgres of the test's, its players seats of one in-memory hosted engine link (docs/hosted-engine.md), each step's
//! entries sent as one COMMANDS frame before the tick. Needs the test data root (`FASTRSC_DATA_ROOT`) and the Postgres
//! binaries (`FASTRSC_PG_BIN`).
//!
//! A deliberate deviation (design §2, D-hosted-engine).

use crate::pg;
use crate::store;
use crate::world_common;
use fastrsc_backbone::sql::{Conn, get};
use fastrsc_server::countdown;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, WorldThread};
use fastrsc_server::login::skill_table::SkillTable;
use fastrsc_server::net::engine_frames::{self as ef, FromServer, el};
use fastrsc_server::net::engine_link::{EngineLink, Peer};
use fastrsc_server::net::engine_links::{EngineLinks, Shared};
use fastrsc_server::persist::NewCharacter;
use fastrsc_server::persist::character_store::CharacterStore;
use fastrsc_server::protocol::hosted_decoder;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// `SteppedWorld.CLOCK_ORIGIN`.
pub const CLOCK_ORIGIN: i64 = 1_794_618_000_000;
const TIMEOUT: Duration = Duration::from_secs(30);
/// The realm of a host of one world (`WorldHost.realm`).
const REALM: &str = "world";

/// A character made before the boot.
pub struct Character<'a> {
    pub name: &'a str,
    pub x: i32,
    pub y: i32,
}

/// `name`'s hosted token: 20 letters and digits, as every login token is (`SteppedWorld.token`).
pub fn token(name: &str) -> String {
    let t = format!("Hosted{name}");
    assert!(t.len() <= 20 && t.bytes().all(|b| b.is_ascii_alphanumeric()), "no token for {name}");
    format!("{t}{}", "x".repeat(20 - t.len()))
}

/// What the world wrote on the link, as the engine reads it.
#[derive(Default)]
struct Told {
    /// The controls of each TICK, `OPENED 3 64` each: kind, seat, code; until [`Stepped::controls`] takes them.
    controls: Vec<String>,
}

struct LinkPeer(Arc<Mutex<Told>>);

impl Peer for LinkPeer {
    fn send(&self, m: FromServer) {
        if let FromServer::Tick(t) = m {
            let mut told = self.0.lock().unwrap();
            for c in &t.controls {
                let kind = match c.kind {
                    el::OPENED => "OPENED",
                    el::REFUSED => "REFUSED",
                    _ => "CLOSED",
                };
                told.controls.push(format!("{kind} {} {}", c.seat, c.code));
            }
        }
    }

    fn close(&self) {}
}

/// The world, its store, its engine link and the seats opened on it.
pub struct Stepped {
    pub world: WorldThread,
    store: Option<store::WorldStore>,
    pg: pg::Postgres,
    link: Arc<EngineLink>,
    /// The engine's end of the link's wire.
    wire: Mutex<el::wire::EngineEnd>,
    pub links: Arc<EngineLinks>,
    told: Arc<Mutex<Told>>,
    /// Each seat's character by its id on the link, in the order opened.
    seats: Vec<(u32, String)>,
    next_seat: AtomicU32,
    /// The entries of the next step, and their count.
    entries: el::Out,
    count: u32,
    _shared: Arc<Shared>,
}

impl Drop for Stepped {
    fn drop(&mut self) {
        self.world.close();
        if let Some(s) = self.store.take() {
            s.close();
        }
    }
}

impl Stepped {
    /// `SteppedWorld.boot`: `uranium.conf` in lockstep under `seed` with `overrides` on top, on a scratch database
    /// holding `characters`, each with a hosted token kept; the link opened and greeted first, so it takes the first
    /// accept ordinal. None where the test's inputs are missing in the public mode.
    pub fn boot(name: &str, seed: i64, overrides: &[(&str, &str)], characters: &[Character]) -> Option<Stepped> {
        let data_root = world_common::data_root()?;
        let bin = pg::pg_bin()?;
        let pg = pg::Postgres::start(&bin);
        let logs = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("stepped-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&logs);
        let seed = seed.to_string();
        let origin = CLOCK_ORIGIN.to_string();
        let mut all: BTreeMap<String, String> = [
            ("server_port", "0"),
            ("server_name", "stepped"),
            ("test_capability", "true"),
            ("lockstep", "true"),
            ("boot_seed", seed.as_str()),
            ("clock_origin", origin.as_str()),
            ("max_players_per_ip", "2000"),
            // A run outlasts the idle alert's five minutes of game time: nobody is logged out for standing still.
            ("idle_timer", "0"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        all.extend(overrides.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let shared = Arc::new(Shared::default());
        let world = WorldThread::start(Boot {
            data_root,
            conf: "uranium.conf".to_string(),
            overrides: all,
            log: Arc::new(ServerLog::open(&logs, name).expect("the log")),
            process: Arc::new(countdown::Process::default()),
            exit: None,
            zone: None,
            content: None,
            engines: Some((shared.clone(), REALM.to_string())),
            engine_hub: None,
            hosted_owners: None,
            bot_host: None,
        })
        .expect("the world boots");
        let boot = world.call(store::Boot::of).expect("the store's boot");
        let opened = store::WorldStore::open(&pg.host(), "postgres", boot).expect("the world's store");
        let (characters_store, auctions, clans) = (opened.characters(), opened.auctions(), opened.clans());
        let made: Vec<(String, i32, i32)> = characters.iter().map(|c| (c.name.to_string(), c.x, c.y)).collect();
        world
            .call(move |server| {
                let skills = SkillTable::of(&server.config);
                for (name, x, y) in made {
                    let c = NewCharacter {
                        username: name,
                        password: "unused".into(),
                        creation_ip: "127.0.0.1".into(),
                        last_ip: "127.0.0.1".into(),
                        group_id: 10,
                        x,
                        y,
                        created_at: 0,
                        last_login: 1,
                        level: skills.min_levels.clone(),
                        xp: skills.new_xp(),
                    };
                    characters_store.create(c).join().map_err(|e| e.to_string())?;
                }
                server.logins.store_at(characters_store);
                server.stores_at(Some(auctions), Some(Box::new(clans))).map_err(|e| e.to_string())
            })
            .expect("the characters made and the store attached");
        world.store_attached(opened.characters());
        for c in characters {
            assert!(keep_token(&opened.characters(), c.name), "a token for {}", c.name);
        }
        let links = shared.hub(REALM).expect("the world's engine links");
        let number = links.world_numbers()[0];
        let told = Arc::new(Mutex::new(Told::default()));
        let ordinal = world.transport().take_ordinal() as i32;
        let link = links.open(el::wire::Trusted::grant(), Box::new(LinkPeer(told.clone())), number, ordinal);
        let s = Stepped {
            world,
            store: Some(opened),
            pg,
            link,
            wire: Mutex::new(el::wire::EngineEnd::new()),
            links,
            told,
            seats: Vec::new(),
            next_seat: AtomicU32::new(0),
            entries: el::Out::default(),
            count: 0,
            _shared: shared,
        };
        s.feed(ef::HELLO as u8, el::Out::default().u16(el::PROTOCOL).0.as_slice());
        Some(s)
    }

    /// A connection to the world's scratch database.
    pub fn database(&self) -> Conn {
        let mut c = Conn::connect(&self.pg.target("postgres", "scratch")).expect("a connection");
        let found = c
            .query(
                "SELECT datname FROM pg_database WHERE datname NOT IN ('postgres', 'template0', 'template1') \
                 AND NOT datistemplate",
                &[],
            )
            .expect("the databases");
        assert_eq!(1, found.len(), "the world's scratch database alone");
        let database = get::string(&found[0], 1).expect("a name");
        Conn::connect(&self.pg.target(&database, "scratch")).expect("a connection to the world's database")
    }

    /// `SteppedWorld.login` of a seat: its OPEN, between ticks, with its hosted token, `address` its user's and its bot
    /// caring about `interests`.
    pub fn open(&mut self, name: &str, interests: u16, address: &str) {
        let id = self.next_seat.fetch_add(1, Ordering::SeqCst) + 1;
        let mut body = el::Out::default();
        body.str(name).str(&token(name)).str(address).u16(interests);
        let mut entry = el::Out::default();
        entry.u8(el::OPEN).u32(id).u16(body.0.len() as u16).bytes(&body.0);
        self.write_commands(&entry.0, 1);
        self.seats.push((id, name.to_string()));
    }

    fn write_commands(&self, entries: &[u8], count: u32) {
        let mut body = el::Out::default();
        body.u16(1).u32(1).u32(count).bytes(entries);
        self.feed(ef::COMMANDS as u8, &body.0);
    }

    /// The engine's frame of `kind` and `body`, on the link's wire.
    fn feed(&self, kind: u8, body: &[u8]) {
        let mut b = Vec::new();
        self.wire.lock().unwrap().write(kind, body, &mut b).expect("a frame the wire carries");
        self.link.feed(&b);
    }

    /// The seat's keepalive, HEARTBEAT, with the next step's commands.
    fn heartbeat(&mut self, name: &str) {
        let id = self.seats.iter().find(|(_, n)| n == name).expect("a seat").0;
        let body = [hosted_decoder::HEARTBEAT as u8];
        self.entries.u8(el::COMMAND).u32(id).u16(body.len() as u16).bytes(&body);
        self.count += 1;
    }

    /// One tick: the seats' commands go as one COMMANDS frame, then the world ticks.
    pub fn step(&mut self) {
        if self.count > 0 {
            let e = std::mem::take(&mut self.entries);
            self.write_commands(&e.0, self.count);
            self.count = 0;
        }
        assert_eq!(Ok(true), self.world.tick(TIMEOUT), "the tick ran");
    }

    /// The names of the seats' characters logged in.
    pub fn online(&self) -> Vec<String> {
        let names: Vec<String> = self.seats.iter().map(|(_, n)| n.clone()).collect();
        self.world
            .call(move |server| {
                Ok(names
                    .into_iter()
                    .filter(|n| {
                        let hash = fastrsc_server::protocol::names::username_to_hash(n);
                        server.world.online_player(hash).is_some_and(|p| server.world.player(p).logged_in)
                    })
                    .collect())
            })
            .expect("the world answers")
    }

    /// `SteppedWorld.loginAll`: steps until every seat is logged in, within `most` ticks, each logged-in one
    /// heartbeating every tick.
    pub fn login_all(&mut self, most: usize) {
        for _ in 0..most {
            let online = self.online();
            if online.len() == self.seats.len() {
                return;
            }
            for name in &online {
                self.heartbeat(name);
            }
            self.step();
        }
        assert_eq!(
            self.seats.len(),
            self.online().len(),
            "every seat logged in within {most} ticks: {:?}",
            self.controls()
        );
    }

    /// The controls the link wrote since the last call, `OPENED 3 64` each: kind, seat, code.
    pub fn controls(&self) -> Vec<String> {
        std::mem::take(&mut self.told.lock().unwrap().controls)
    }

    /// What `read` makes of `name`'s player, between ticks.
    pub fn player<T: Send + 'static>(
        &self,
        name: &str,
        read: impl FnOnce(&fastrsc_server::model::Player) -> T + Send + 'static,
    ) -> T {
        let hash = fastrsc_server::protocol::names::username_to_hash(name);
        self.world
            .call(move |server| {
                let p = server.world.online_player(hash).ok_or_else(|| "not in the world".to_string())?;
                Ok(read(server.world.player(p)))
            })
            .expect("the player")
    }
}

/// `GameServer.hostedToken`: `name`'s hosted token kept, open for a day (GameServer.java:3231-3241).
fn keep_token(store: &Arc<dyn CharacterStore>, name: &str) -> bool {
    store.keep_hosted_token(name, &token(name), 86_400_000, 86_400_000).join().expect("the token kept")
}
