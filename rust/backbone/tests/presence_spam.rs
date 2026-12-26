//! A player changing its socials many times a tick, on a live Postgres bus: its presence reaches the bus once a
//! tick, and every world is left with the presence the last change made. The changes its session in another realm
//! must apply each reach it. A world posting faster than the database writes waits once its backlog is full, and
//! nothing it posted is lost, its writer taking a bounded batch a transaction.

mod common;
mod fixtures;

use fastrsc_backbone::bus::pg_bus::{BACKLOG, WRITE_MESSAGES};
use fastrsc_backbone::bus::{EVERY_WORLD, Message, Mode};
use fastrsc_backbone::deployment::Node;
use fastrsc_backbone::social::shared_backbone::SharedBackbone;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::{P, get};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::social::backbone::{Arrival, Backbone, LocalPlayers};
use fastrsc_server::social::notice::{Notice, SocialChange};
use fastrsc_server::social::peer::{Presence, World};
use fixtures::{KIMCHI, RADIUM};
use std::cell::RefCell;
use std::rc::Rc;

const TICKS: i64 = 20;
/// The load test's 50 delayed ignores a tick, and one more.
const SPAM: i64 = 51;

struct Players(Rc<RefCell<Vec<Presence>>>);

impl LocalPlayers for Players {
    fn peer(&self, username_hash: i64) -> Option<Presence> {
        self.0.borrow().iter().find(|p| p.username_hash == username_hash).cloned()
    }

    fn players(&self) -> Vec<Presence> {
        self.0.borrow().clone()
    }
}

fn player(name: &str) -> Presence {
    Presence {
        username_hash: username_to_hash(name),
        username: name.to_string(),
        former_name: String::new(),
        block_private: 0,
        friends: vec![username_to_hash("a friend")],
        ignores: Vec::new(),
        is_mod: false,
        has_elevated_privileges: false,
        icon: 0,
        index: 0,
        world: World { number: 0, name: String::new() },
    }
}

fn boundary(b: &mut SharedBackbone, local: &Players) {
    while b.boundary_next(local).is_some() {}
    b.boundary_end(local).expect("the boundary's sweep");
}

fn count(db: &fastrsc_backbone::database::Database, sql: &str, params: &[P]) -> i64 {
    db.tx(|c| Ok(get::long(&c.query(sql, params)?[0], 1)?)).expect("counted")
}

#[test]
fn a_player_spamming_its_ignores_posts_its_presence_once_a_tick() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let db = fresh.open("presence spam");
    let d = fixtures::pg(db.clone(), Mode::Live);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    let three = d.register(3, "Three", KIMCHI, false).expect("three");
    let x = username_to_hash("spammer");
    let backbone =
        |node: &Node| SharedBackbone::new(node, Vec::new(), Box::new(|_| 1), false, true).expect("a backbone");
    let (mut a, mut b, mut c) = (backbone(&one), backbone(&two), backbone(&three));
    let here = Players(Rc::new(RefCell::new(vec![player("spammer")])));
    let twin = Players(Rc::new(RefCell::new(vec![player("spammer")])));
    let nobody = Players(Rc::default());
    // The name's session on kimchi, then its session on radium, each online everywhere.
    c.publish_elsewhere(&Notice::LoggedIn { username_hash: x }, twin.peer(x));
    three.endpoint.flush().join().expect("three written");
    one.endpoint.catch_up().join().expect("one read");
    boundary(&mut a, &here);
    assert!(a.sessions_elsewhere(x, true).len() == 1, "one sees the twin on kimchi");
    a.publish_elsewhere(&Notice::LoggedIn { username_hash: x }, here.peer(x));
    for tick in 0..TICKS {
        boundary(&mut a, &here);
        for i in 0..SPAM {
            let enemy = 1000 + tick * 100 + i - i % 2;
            let change = {
                let mut me = here.0.borrow_mut();
                if i % 2 == 0 {
                    me[0].ignores.push(enemy);
                    SocialChange::IgnoreAdded { hash: enemy, former_hash: 0 }
                } else {
                    me[0].ignores.retain(|&h| h != enemy);
                    SocialChange::IgnoreRemoved { hash: enemy }
                }
            };
            a.socials_changed(x);
            a.twins(x, Notice::Socials { username_hash: x, change }, here.peer(x));
        }
        a.tick_end();
    }
    one.endpoint.flush().join().expect("one written");
    let presences =
        count(&db, "SELECT count(*) FROM bus_messages WHERE from_world = 1 AND kind = ?", &[P::Int(wire::PRESENCE)]);
    assert!(presences <= TICKS + 2, "the login's presence and one a tick, not one a change: {presences}");
    let twins = count(
        &db,
        "SELECT count(*) FROM bus_messages WHERE from_world = 1 AND to_world = 3 AND kind = ?",
        &[P::Int(wire::NOTICE_ONE)],
    );
    assert_eq!(TICKS * SPAM, twins, "every change reaches the twin");

    let mut last = here.0.borrow()[0].ignores.clone();
    last.sort_unstable();
    assert_eq!(TICKS as usize, last.len());
    two.endpoint.catch_up().join().expect("two read");
    boundary(&mut b, &nobody);
    let seen = b.online_elsewhere(x).expect("the spammer online on two");
    assert_eq!(last, seen.ignores, "two reads the last change's ignores");
    let kept = db
        .tx(|c| {
            Ok(get::bytes(
                &c.query(
                    "SELECT body FROM bus_state WHERE kind = ? AND key = ? AND scope = ?",
                    &[P::Int(wire::PRESENCE), P::Long(x), P::Short(one.realm_id)],
                )?[0],
                1,
            )?)
        })
        .expect("the kept presence")
        .expect("a body");
    assert_eq!(last, wire::read_presence(&kept).expect("a presence").ignores, "a world joining later reads it too");
    let mut changes = 0;
    three.endpoint.catch_up().join().expect("three read");
    while let Some(arrival) = c.boundary_next(&twin) {
        changes += i64::from(matches!(arrival, Arrival::One { notice: Notice::Socials { .. }, .. }));
    }
    assert_eq!(TICKS * SPAM, changes, "three applies every change");
}

#[test]
fn a_post_past_the_backlog_waits_for_the_writer_and_nothing_is_lost() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let db = fresh.open("backlog");
    let d = fixtures::pg(db.clone(), Mode::Live);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    // The writer's first write waits on world one's row, which this transaction holds until told to let go.
    let (locked, let_go) = (std::sync::mpsc::channel(), std::sync::mpsc::channel::<()>());
    let holder = {
        let db = fresh.open("the row's holder");
        std::thread::spawn(move || {
            db.tx(|c| {
                c.query("SELECT 1 FROM worlds WHERE number = 1 FOR UPDATE", &[])?;
                locked.0.send(()).expect("the test waits");
                let_go.1.recv().expect("the test lets go");
                Ok(())
            })
            .expect("the row held");
        })
    };
    locked.1.recv().expect("the row is held");
    const MB: usize = 1 << 20;
    let posts = BACKLOG / MB + 8;
    let posted = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let poster = {
        let (endpoint, posted) = (one.endpoint.clone(), posted.clone());
        std::thread::spawn(move || {
            for i in 0..posts {
                endpoint.post(Message::of(EVERY_WORLD, 7, vec![i as u8; MB]));
                posted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        })
    };
    std::thread::sleep(std::time::Duration::from_secs(2));
    let waiting = posted.load(std::sync::atomic::Ordering::SeqCst);
    assert!(!poster.is_finished(), "a post past the backlog waits");
    assert!(waiting <= BACKLOG / MB + 1, "the backlog stops a post once full: {waiting} posted");
    assert!(one.endpoint.backlog() <= BACKLOG + 2 * MB, "the backlog is within its bound: {}", one.endpoint.backlog());
    let_go.0.send(()).expect("the holder lets go");
    holder.join().expect("the holder");
    poster.join().expect("every post made");
    one.endpoint.flush().join().expect("written");
    assert_eq!(0, one.endpoint.backlog());
    let written = count(&db, "SELECT count(*) FROM bus_messages WHERE from_world = 1 AND kind = 7", &[]);
    assert_eq!(posts as i64, written, "every post written, in the end");
}

/// The heartbeat beats on the sender's row of `worlds`, which each write's transaction holds.
#[test]
fn ten_thousand_messages_are_written_a_thousand_a_transaction() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let db = fresh.open("a big batch");
    let d = fixtures::pg(db.clone(), Mode::Stepped);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    for i in 0..10_000 {
        one.endpoint.post(Message::of(EVERY_WORLD, 7, format!("m{i}").into_bytes()));
    }
    one.endpoint.flush().join().expect("every post written");
    let written = count(&db, "SELECT count(*) FROM bus_messages WHERE from_world = 1 AND kind = 7", &[]);
    assert_eq!(10_000, written);
    let batches = count(&db, "SELECT bus_batch FROM worlds WHERE number = 1", &[]);
    assert_eq!((10_000 / WRITE_MESSAGES) as i64, batches, "the writer's transactions");
}
