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
use fastrsc_server::net::engine_frames::{END_CLOSED, END_REFUSED, STATE_FAULTED, STATE_RUNNING, STATE_STOPPED};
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

/// A Postgres of the test's with realm `world`, its world 1 registered, and characters `names`, each with a bot wanted
/// running: the database, and what to close after, with the characters' ids.
fn realm_with_bots(pg: &Postgres, names: &[&str]) -> (Database, Vec<i64>, Box<dyn FnOnce()>) {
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
    let mut ids = Vec::new();
    for name in names {
        let made = store
            .create(NewCharacter {
                username: name.to_string(),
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
        ids.push(made.id);
    }
    let close_db = db.clone();
    (
        db,
        ids,
        Box::new(move || {
            store.close();
            node.close();
            close_db.close();
        }),
    )
}

/// Bot `id`'s row as `state|reason|desired`.
fn row(db: &Database, id: i64) -> String {
    one(db, "SELECT state || '|' || reason || '|' || desired FROM hosted_bots WHERE character_id = ?", &[P::Long(id)])
}

fn status(id: i64, state: i32, end: i32, code: i32, why: &str) -> Status {
    Status { world: 1, id, state, end, code, why: why.to_string(), notes: None }
}

#[test]
fn a_bot_held_back_stays_wanted_waiting_and_one_its_owner_its_script_or_a_ban_stopped_stays_stopped() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let (db, ids, close) = realm_with_bots(&pg, &["waits one"]);
    let id = ids[0];
    let write = |s: Status| {
        db.tx(|c| Ok(hosted_desired::written(c, &s, 1, hosted_desired::IDLE_MS)?)).expect("the status written")
    };
    let want = || {
        db.tx(|c| Ok(c.update("UPDATE hosted_bots SET desired = 'running' WHERE character_id = ?", &[P::Long(id)])?))
            .expect("wanted again")
    };

    for (s, shown) in [
        (status(id, STATE_STOPPED, END_CLOSED, 3, "logged out: client time-out"), "Reconnecting"),
        (status(id, STATE_STOPPED, END_CLOSED, 10, "logged out: the world restarted"), "Waiting: world restarting"),
        (status(id, STATE_STOPPED, END_REFUSED, 14, "refused: answer 14"), "Waiting: world full"),
        (status(id, STATE_STOPPED, END_REFUSED, 6, "refused: answer 6"), "Waiting: online limit"),
        (status(id, STATE_STOPPED, END_REFUSED, 16, "refused: answer 16"), "Reconnecting"),
        (status(id, STATE_FAULTED, 0, 0, "tick 4: engine error: a bug"), "Waiting: engine error"),
    ] {
        write(s);
        assert_eq!(format!("starting|{shown}|running"), row(&db, id), "held back, wanted still");
    }

    for (s, shown) in [
        (status(id, STATE_STOPPED, END_REFUSED, 11, "refused: answer 11"), "stopped|Banned|stopped"),
        (status(id, STATE_STOPPED, END_CLOSED, 6, "logged out: banned"), "stopped|Banned|stopped"),
        (status(id, STATE_STOPPED, END_CLOSED, 1, "logged out"), "stopped|Logged out|stopped"),
        (
            status(id, STATE_FAULTED, END_CLOSED, 1, "tick 9: x is not defined"),
            "faulted|Script error: x is not defined|stopped",
        ),
    ] {
        want();
        write(s);
        assert_eq!(shown, row(&db, id), "stopped for good");
    }

    // Its owner stops it as it waits: stopped, with no reason to tell.
    want();
    write(status(id, STATE_STOPPED, END_CLOSED, 3, "logged out: client time-out"));
    db.tx(|c| Ok(c.update("UPDATE hosted_bots SET desired = 'stopped' WHERE character_id = ?", &[P::Long(id)])?))
        .expect("stopped by its owner");
    write(status(id, STATE_STOPPED, END_CLOSED, 3, "logged out: client time-out"));
    assert_eq!("stopped||stopped", row(&db, id));
    close();
}

#[test]
fn a_process_started_again_runs_the_bots_wanted_running_or_waiting_and_no_other() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let (db, ids, close) = realm_with_bots(&pg, &["runs on", "waits on", "stopped one"]);
    let write = |s: Status| {
        db.tx(|c| Ok(hosted_desired::written(c, &s, 1, hosted_desired::IDLE_MS)?)).expect("the status written")
    };
    write(status(ids[0], STATE_RUNNING, 0, 0, ""));
    write(status(ids[1], STATE_STOPPED, END_CLOSED, 3, "logged out: client time-out"));
    write(status(ids[2], STATE_STOPPED, END_CLOSED, 1, "logged out"));
    let realm: i16 = one(&db, "SELECT realm::text FROM hosted_bots WHERE character_id = ?", &[P::Long(ids[0])])
        .parse()
        .expect("a realm");

    // The process started again: a new reader's first read.
    let (to, read) = channel();
    let hub = Arc::new(Hub { read: Mutex::new(to), statuses: Mutex::new(None) });
    let mut sweeper = hosted_desired::Sweeper::new(realm, hub, Arc::default(), hosted_desired::secure_mint());
    hosted_desired::sweep_once(&db, &mut sweeper).expect("the read");
    let mut run: Vec<i64> = next(&read, Duration::from_secs(5), "the first read").iter().map(|b| b.id).collect();
    run.sort_unstable();
    assert_eq!(vec![ids[0], ids[1]], run, "the bot running and the one waiting, not the one stopped");
    close();
}

#[test]
fn a_bot_logged_out_idle_waits_a_back_off_doubling_with_each_in_a_row_kept_in_its_row_through_a_restart() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let (db, ids, close) = realm_with_bots(&pg, &["idles", "works"]);
    let id = ids[0];
    let write = |s: Status| {
        db.tx(|c| Ok(hosted_desired::written(c, &s, 1, hosted_desired::IDLE_MS)?)).expect("the status written")
    };
    let sql = |q: &str| db.tx(|c| Ok(c.update(q, &[P::Long(id)])?)).expect("the row changed");
    let idle_out = || {
        write(status(id, STATE_RUNNING, 0, 0, ""));
        write(status(id, STATE_STOPPED, END_CLOSED, 2, "logged out: idle"));
    };
    let read = |what: &str| {
        let realm: i16 = one(&db, "SELECT realm::text FROM hosted_bots WHERE character_id = ?", &[P::Long(id)])
            .parse()
            .expect("a realm");
        let (to, read) = channel();
        let hub = Arc::new(Hub { read: Mutex::new(to), statuses: Mutex::new(None) });
        let mut sweeper = hosted_desired::Sweeper::new(realm, hub, Arc::default(), hosted_desired::secure_mint());
        hosted_desired::sweep_once(&db, &mut sweeper).expect("the read");
        let mut run: Vec<i64> = next(&read, Duration::from_secs(5), what).iter().map(|b| b.id).collect();
        run.sort_unstable();
        run
    };
    write(status(ids[1], STATE_RUNNING, 0, 0, ""));

    // Each idle logout soon after it came in waits twice as long as the last, the first the world's idle_timer.
    for (n, wait) in [(1, "5m"), (2, "10m"), (3, "20m"), (4, "40m"), (5, "1h20m"), (6, "2h40m"), (7, "4h"), (8, "4h")] {
        idle_out();
        assert_eq!(format!("starting|Waiting: idle (retry in {wait})|running"), row(&db, id), "idle logout {n}");
        assert_eq!(
            n.to_string(),
            one(&db, "SELECT idle_logouts::text FROM hosted_bots WHERE character_id = ?", &[P::Long(id)])
        );
    }

    // A process started again, or its realm rebooted, reads it not while it waits; its counter stays.
    assert_eq!(vec![ids[1]], read("a read as it waits"), "the idle one waits out its back-off");
    sql("UPDATE hosted_bots SET idle_until = now() - interval '1 second' WHERE character_id = ?");
    assert_eq!(vec![ids[0], ids[1]], read("a read once its back-off passed"), "run again once it passed");
    idle_out();
    assert_eq!("starting|Waiting: idle (retry in 4h)|running", row(&db, id), "its run kept through the restart");

    // A stay in its world of twice the idle_timer breaks the run.
    write(status(id, STATE_RUNNING, 0, 0, ""));
    sql("UPDATE hosted_bots SET online_at = now() - interval '10 minutes 1 second' WHERE character_id = ?");
    write(status(id, STATE_STOPPED, END_CLOSED, 2, "logged out: idle"));
    assert_eq!("starting|Waiting: idle (retry in 5m)|running", row(&db, id), "the run broken by a long stay");
    idle_out();
    assert_eq!("starting|Waiting: idle (retry in 10m)|running", row(&db, id));

    // Its owner's start, a generation of its own, ends the wait and the run.
    sql("UPDATE hosted_bots SET generation = generation + 1 WHERE character_id = ?");
    assert_eq!(vec![ids[0], ids[1]], read("a read after its owner's start"), "its owner's start runs it at once");
    close();
}
