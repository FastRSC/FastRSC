//! The bus's partitions (V47__bus_partitions.sql, `pg_bus::prune`): the prune drops whole partitions; a world behind
//! a dropped one starts over from a snapshot, and one that read it reads on; a world up and behind holds its partition
//! back for a retention more; a change to a name's socials that its account has not stored outlives its partition.

mod common;
mod fixtures;

use fastrsc_backbone::bus::message::ALL_WORLDS;
use fastrsc_backbone::bus::pg_bus;
use fastrsc_backbone::bus::{Delivery, EVERY_WORLD, Endpoint, Message, Mode};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::store::{PgCharacterStore, RealmDefaults};
use fastrsc_server::persist::NewCharacter;
use fastrsc_server::persist::character_store::CharacterStore;
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::social::notice::SocialChange;
use fixtures::{Fresh, RADIUM};
use std::sync::Arc;
use std::time::Duration;

const KEEP: Duration = Duration::from_secs(600);

fn text(to: i32, s: &str) -> Message {
    Message::of(to, 7, s.as_bytes().to_vec())
}

/// What arrived, as text: each message by sender and body, each resync with the bodies its snapshot keeps.
fn arrived(e: &dyn Endpoint) -> Vec<String> {
    e.arrived()
        .into_iter()
        .map(|d| match d {
            Delivery::Received(m) => format!("{}:{}", m.from, String::from_utf8_lossy(&m.body)),
            Delivery::WorldDown { world, .. } => format!("down {world}"),
            Delivery::Resync(s) => format!(
                "resync {}",
                s.state.iter().map(|m| String::from_utf8_lossy(&m.body).into_owned()).collect::<Vec<_>>().join(",")
            ),
        })
        .collect()
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// The partitions of `bus_messages`, by name.
fn partitions(fresh: &Fresh) -> String {
    fresh
        .text("SELECT string_agg(c.relname, ',' ORDER BY c.relname) FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid WHERE i.inhparent = 'bus_messages'::regclass")
        .unwrap_or_default()
}

fn prune(d: &Deployment) -> u64 {
    let mut c = d.db().connection().expect("a connection");
    let pruned = pg_bus::prune(&mut c, KEEP).expect("pruned");
    c.commit().expect("committed");
    pruned
}

fn posted_ago(fresh: &Fresh, minutes: i32) {
    fresh.exec(&format!("UPDATE bus_messages SET posted_at = now() - interval '{minutes} minutes'"));
}

/// The prune drops the partition whose messages are all past the retention, deleting no row: the writes after it go
/// to the next partition. World two, which had read none of it, starts over from a snapshot of what the bus keeps
/// and reads on; world three, which had read all of it, reads on with no resync.
#[test]
fn a_world_behind_a_dropped_partition_starts_over_and_one_that_read_it_reads_on() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let d = fixtures::pg(fresh.open("bus drop"), Mode::Stepped);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    let three = d.register(3, "Three", RADIUM, false).expect("three");
    one.endpoint.post(text(EVERY_WORLD, "kept").keyed(9, 0, 1, false));
    one.endpoint.post(text(EVERY_WORLD, "old"));
    one.endpoint.flush().join().expect("flushed");
    three.endpoint.catch_up().join().expect("caught up");
    assert_eq!(arrived(&*three.endpoint), strings(&["1:kept", "1:old"]));
    assert_eq!(partitions(&fresh), "bus_messages_0,bus_messages_1");
    posted_ago(&fresh, 60);
    assert_eq!(prune(&d), 2);
    assert_eq!(partitions(&fresh), "bus_messages_1,bus_messages_2", "the old partition dropped, the next made");
    one.endpoint.post(text(EVERY_WORLD, "new"));
    one.endpoint.flush().join().expect("flushed");
    assert_eq!(fresh.text("SELECT tableoid::regclass::text FROM bus_messages").as_deref(), Some("bus_messages_1"));
    two.endpoint.catch_up().join().expect("caught up");
    assert_eq!(arrived(&*two.endpoint), strings(&["resync kept", "1:new"]));
    three.endpoint.catch_up().join().expect("caught up");
    assert_eq!(arrived(&*three.endpoint), strings(&["1:new"]));
    for w in [one, two, three] {
        w.close();
    }
    d.close();
}

/// A world up whose last beat reported it behind a partition past the retention holds it back: it reads all of it,
/// losing nothing, and once its beat reports it read the partition goes. A world behind for twice the retention holds
/// nothing back, and starts over from a snapshot.
#[test]
fn a_world_up_and_behind_holds_its_partition_back_for_a_retention_more() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let d = fixtures::pg(fresh.open("bus hold"), Mode::Stepped);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    let three = d.register(3, "Three", RADIUM, false).expect("three");
    // To every world, its sender too, so that world one reads through them.
    one.endpoint.post(text(ALL_WORLDS, "a"));
    one.endpoint.post(text(ALL_WORLDS, "b"));
    one.endpoint.flush().join().expect("flushed");
    one.endpoint.catch_up().join().expect("caught up");
    assert_eq!(arrived(&*one.endpoint), strings(&["1:a", "1:b"]));
    for w in [&one, &two, &three] {
        w.heartbeat().expect("a beat");
    }
    posted_ago(&fresh, 15);
    assert_eq!(prune(&d), 0, "held back by worlds two and three");
    assert_eq!(partitions(&fresh), "bus_messages_0,bus_messages_1,bus_messages_2");
    two.endpoint.catch_up().join().expect("caught up");
    assert_eq!(arrived(&*two.endpoint), strings(&["1:a", "1:b"]), "everything, no resync");
    two.heartbeat().expect("a beat");
    assert_eq!(prune(&d), 0, "still held back by world three");
    posted_ago(&fresh, 25);
    assert_eq!(prune(&d), 2, "world three is behind for twice the retention");
    assert_eq!(partitions(&fresh), "bus_messages_1,bus_messages_2");
    three.endpoint.catch_up().join().expect("caught up");
    assert_eq!(arrived(&*three.endpoint), strings(&["resync "]));
    for w in [one, two, three] {
        w.close();
    }
    d.close();
}

fn defaults() -> RealmDefaults {
    let mut level = vec![1; 18];
    level[3] = 10;
    let mut xp = vec![0; 18];
    xp[3] = 4616;
    RealmDefaults { x: 216, y: 744, level, xp }
}

fn made(store: &PgCharacterStore, name: &str) {
    let d = defaults();
    store
        .create(NewCharacter {
            username: name.to_string(),
            password: "pass".to_string(),
            creation_ip: "10.0.0.1".to_string(),
            last_ip: "10.0.0.1".to_string(),
            group_id: 0,
            x: 216,
            y: 744,
            created_at: 1_700_000_000,
            last_login: 0,
            level: d.level,
            xp: d.xp,
        })
        .join()
        .expect("the character is made");
}

/// The ignores a login of `name` holds once claimed: the stored ones and the bus's changes after them.
fn ignores_at_login(store: &PgCharacterStore, name: &str) -> Vec<i64> {
    let read = store.load_for_login(name, None).join().expect("the login reads").expect("a character");
    let held = store.claim(&read.row, false).join().expect("the claim answers").expect("the character is held");
    held.ignores.iter().map(|i| i.hash).collect()
}

/// A change to a name's socials that its account's stored ones do not hold outlives the partition it was in: the prune
/// keeps it under the account, and a login makes it on top of the stored ones (a deliberate deviation, design §2,
/// D-socials-every-realm). One its account stored goes with its partition, and a kept one goes once a save stores it.
#[test]
fn a_change_to_the_socials_not_stored_outlives_its_partition() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let d = fixtures::pg(fresh.open("bus socials"), Mode::Stepped);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    one.set_log(Arc::new(|_| {}));
    let store = PgCharacterStore::new(one.clone(), Some(defaults()), 1).expect("the store opens");
    made(&store, "alice");
    made(&store, "bob");
    let (alice, bob) = (username_to_hash("alice"), username_to_hash("bob"));
    let ignore = |who: i64, whom: i64| {
        wire::socials(who, 0, &SocialChange::IgnoreAdded { hash: whom, former_hash: 0 }).expect("a change")
    };
    one.endpoint.post(ignore(alice, bob));
    one.endpoint.post(ignore(bob, alice));
    one.endpoint.flush().join().expect("flushed");
    // Bob's account stores his change, as his save would.
    fresh.exec("UPDATE accounts SET socials_version = (SELECT max(id) FROM bus_messages) WHERE username = 'bob'");
    posted_ago(&fresh, 60);
    let rows = u64::try_from(fresh.one("SELECT count(*) FROM bus_messages")).expect("a count");
    assert_eq!(prune(&d), rows - 1, "every row dropped but Alice's change, which is kept");
    assert_eq!(partitions(&fresh), "bus_messages_1,bus_messages_2");
    assert_eq!(
        fresh
            .text("SELECT string_agg(a.username, ',') FROM bus_socials s JOIN accounts a ON a.id = s.account_id")
            .as_deref(),
        Some("alice")
    );
    assert_eq!(ignores_at_login(&store, "alice"), vec![bob], "Alice's change made at her login");
    assert_eq!(ignores_at_login(&store, "bob"), Vec::<i64>::new(), "Bob's stored list, the change not in it");
    fresh.exec("UPDATE accounts SET socials_version = (SELECT max(id) FROM bus_socials) WHERE username = 'alice'");
    prune(&d);
    assert_eq!(fresh.one("SELECT count(*) FROM bus_socials"), 0, "stored, no longer kept");
    store.close();
    one.close();
    d.close();
}
