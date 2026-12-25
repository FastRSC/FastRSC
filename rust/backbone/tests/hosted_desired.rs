//! The realm's reader of the hosted bots wanted (`HostedDesired`, docs/hosted-engine.md §12.3) running on a Postgres of
//! the test's: its first read at its start, a read at each ring of the doorbell well before its sweep's interval, and
//! a bot's status written back to its row. Its statements are held to the Java reader's in tests/parity.rs.
//! A deliberate deviation (design §2, D-hosted-engine).

mod common;

use common::Postgres;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::hosted_desired::{self, HostedDesired, Status, Wanted};
use fastrsc_backbone::sql::{P, get};
use fastrsc_backbone::store::{PgCharacterStore, RealmDefaults};
use fastrsc_server::login::session_tokens;
use fastrsc_server::net::engine_frames::STATE_RUNNING;
use fastrsc_server::persist::{CharacterStore, NewCharacter};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where the reader hands each bot's status.
type Statuses = Arc<dyn Fn(Status) + Send + Sync>;

/// The hub: world 1 served, each read's bots sent on, and where the statuses go.
struct Hub {
    read: Mutex<Sender<(i32, Vec<Wanted>)>>,
    statuses: Mutex<Option<Statuses>>,
}

impl hosted_desired::Hub for Hub {
    fn world_numbers(&self) -> Vec<i32> {
        vec![1]
    }

    fn want(&self, world: i32, bots: &[Wanted]) {
        let _ = self.read.lock().expect("the hub").send((world, bots.to_vec()));
    }

    fn statuses(&self, to: Statuses) {
        *self.statuses.lock().expect("the hub") = Some(to);
    }

    fn served(&self, _world: i32) -> bool {
        true
    }
}

fn next(read: &Receiver<(i32, Vec<Wanted>)>, within: Duration, what: &str) -> Vec<Wanted> {
    let (world, bots) = read.recv_timeout(within).unwrap_or_else(|_| panic!("{what}: no read within {within:?}"));
    assert_eq!(1, world, "{what}: the world served");
    bots
}

fn one(db: &Database, sql: &str, params: &[P]) -> String {
    let rows = db.tx(|c| Ok(c.query(sql, params)?)).expect("the read");
    get::string(&rows[0], 1).expect("a text")
}

#[test]
fn the_reader_reads_at_its_start_and_each_ring_and_writes_each_status() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let scratch = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc hosted"), "rhosted")
        .expect("a scratch database");
    let db = Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database");
    let deployment = Deployment::new(
        db.clone(),
        Arc::new(fastrsc_backbone::bus::no_bus::NoBus::new(fastrsc_backbone::bus::Mode::Stepped)),
        Duration::from_secs(86_400),
        Duration::from_secs(86_400),
    );
    deployment.define_realm("world").expect("the realm");
    let node = deployment.register(1, "hosted", "world", true).expect("the world registers");
    node.set_log(Arc::new(|_| {}));
    let defaults = RealmDefaults { x: 216, y: 744, level: vec![1; 18], xp: vec![0; 18] };
    let store = PgCharacterStore::new(node.clone(), Some(defaults), 1).expect("the store");
    let made = store
        .create(NewCharacter {
            username: "hosted one".to_string(),
            password: "pw".to_string(),
            creation_ip: "10.0.0.1".to_string(),
            last_ip: "10.0.0.1".to_string(),
            group_id: 0,
            x: 216,
            y: 744,
            created_at: 1_700_000_000,
            last_login: 0,
            level: vec![1; 18],
            xp: vec![0; 18],
        })
        .join()
        .expect("the character");
    db.tx(|c| {
        Ok(c.update(
            &format!("INSERT INTO hosted_bots (character_id, user_id, realm, world, entry, files, ir, ir_sha256, interests, desired, api, sources) SELECT c.id, a.user_id, c.realm, 1, 'main.ts', '{{}}'::jsonb, 'the ir', sha256('the ir'::bytea), 0, 'running', {}, '{{}}'::jsonb FROM characters c JOIN accounts a ON a.id = c.account_id WHERE c.id = ?", hosted_desired::API),
            &[P::Long(made.id)],
        )?)
    })
    .expect("the bot's row");

    let (to, read) = channel();
    let hub = Arc::new(Hub { read: Mutex::new(to), statuses: Mutex::new(None) });
    let desired =
        HostedDesired::start(db.clone(), node.realm_id, hub.clone(), Arc::new(|_| {})).expect("the reader starts");
    let bots = next(&read, Duration::from_secs(30), "the read at its start");
    assert_eq!(1, bots.len(), "the bot wanted");
    let bot = &bots[0];
    assert_eq!((made.id, "hosted one", "the ir"), (bot.id, bot.character.as_str(), &*bot.ir));
    assert!(session_tokens::shaped(&bot.token), "a token's shape: {}", bot.token);
    assert_eq!(
        "hosted",
        one(
            &db,
            "SELECT kind FROM session_tokens WHERE token_hash = ?",
            &[P::Bytes(Some(session_tokens::digest(&bot.token).to_vec()))]
        ),
        "the bot's token kept as a hosted one"
    );

    // A ring: read again at once, not at the sweep's interval.
    let asked = Instant::now();
    db.tx(|c| Ok(c.update("UPDATE hosted_bots SET desired = 'stopped' WHERE character_id = ?", &[P::Long(made.id)])?))
        .expect("the bot stopped");
    let bots = next(&read, Duration::from_secs(30), "the read at the ring");
    assert!(bots.is_empty(), "no bot wanted once its row wants it stopped: {bots:?}");
    assert!(
        asked.elapsed() < Duration::from_millis((hosted_desired::SWEEP_MS / 2) as u64),
        "the ring read at once: {:?}",
        asked.elapsed()
    );

    // A status of the generation the bot was handed at, written back by the writer, in its owner's words: none for
    // one running.
    let told = hub.statuses.lock().expect("the hub").take().expect("the reader takes the statuses");
    told(Status {
        world: 1,
        id: made.id,
        state: STATE_RUNNING,
        end: 0,
        code: 0,
        why: "on its way".to_string(),
        notes: None,
    });
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let state = one(
            &db,
            "SELECT state || '|' || reason || '|' || desired FROM hosted_bots WHERE character_id = ?",
            &[P::Long(made.id)],
        );
        if state == "running||stopped" {
            break;
        }
        assert!(Instant::now() < until, "the status not written: {state}");
        std::thread::sleep(Duration::from_millis(20));
    }
    desired.close();
    store.close();
    node.close();
    db.close();
}
