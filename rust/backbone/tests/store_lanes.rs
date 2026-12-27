//! A store lane under a spam of a held character's writes alone, its lane held up by the character's row locked
//! elsewhere: the queued write alone of a kind takes on each later one of that kind asked before the character's next
//! other task, so the lane holds a write alone a kind however many are asked; each is answered as the write that took
//! it on, and what is stored is what every write leaves in the order it was asked, across a save between them, the
//! final save, a session taken by another world, and the store's close.

mod common;
mod fixtures;

use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment::Node;
use fastrsc_backbone::sql::P;
use fastrsc_backbone::store::{PgCharacterStore, RealmDefaults};
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::character_row::JavaKey;
use fastrsc_server::persist::character_store::{CharacterStore, ToSave};
use fastrsc_server::persist::{CacheMap, CharacterRow, Completion, NewCharacter, RowRef, StoreError};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

const LEVELS: [i32; 18] = [1, 1, 1, 10, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
const XP: [i32; 18] = [0, 0, 0, 4616, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// How many of each kind a spam asks.
const SPAM: i32 = 2000;

/// The most tasks a held-up lane holds under the spam: the write in flight aside, one write alone a kind.
const MOST_QUEUED: usize = 8;

fn defaults() -> RealmDefaults {
    RealmDefaults { x: 216, y: 744, level: LEVELS.to_vec(), xp: XP.to_vec() }
}

/// `name`'s character made and held by `store`'s world.
fn held(store: &PgCharacterStore, name: &str) -> RowRef {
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
            level: LEVELS.to_vec(),
            xp: XP.to_vec(),
        })
        .join()
        .expect("the character is made");
    let read = store.load_for_login(name, None).join().expect("the login reads").expect("a character");
    store.claim(&read.row, false).join().expect("the claim answers").expect("the character is held")
}

fn cache(n: i32) -> CacheMap {
    CacheMap::from([(JavaKey("spam".to_string()), CacheValue::Int(n))])
}

/// The character `id`'s row locked by a transaction of the test's until the sender is dropped or sent to; with
/// `then`, run in that transaction before it commits.
fn locked(db: &Database, id: i64, then: Option<&'static str>) -> (Sender<()>, JoinHandle<()>) {
    let (ready, is_ready) = channel::<()>();
    let (release, released) = channel::<()>();
    let db = db.clone();
    let holder = std::thread::spawn(move || {
        db.tx(|c| {
            c.query("SELECT 1 FROM characters WHERE id = ? FOR UPDATE", &[P::Long(id)])?;
            let _ = ready.send(());
            let _ = released.recv();
            if let Some(sql) = then {
                c.update(sql, &[P::Long(id)])?;
            }
            Ok(())
        })
        .expect("the test's lock");
    });
    is_ready.recv().expect("the row is locked");
    (release, holder)
}

/// Every kind of write alone asked `SPAM` times of `id`, the last of each asked last.
fn spam(store: &PgCharacterStore, id: i64) -> Vec<Completion<()>> {
    let mut asked = Vec::new();
    for n in 0..SPAM {
        asked.push(store.save_cache(id, cache(n)));
        asked.push(store.save_max_skill(id, 3, 10 + n % 90));
        asked.push(store.stamp_login(id, i64::from(n), &format!("10.0.{}.{}", n / 256, n % 256)));
    }
    asked
}

fn world(name: &str) -> (fixtures::Fresh, Database, Node, PgCharacterStore) {
    let pg = fixtures::server().expect("a Postgres");
    let fresh = fixtures::fresh(&pg);
    let db = fresh.open(name);
    let deployment = fixtures::pg(db.clone(), Mode::Stepped);
    let node = deployment.register(1, "One", fixtures::RADIUM, false).expect("the world registers");
    node.set_log(Arc::new(|_| {}));
    let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store opens");
    (fresh, db, node, store)
}

fn assert_last_of_each(row: &CharacterRow) {
    let last = SPAM - 1;
    assert_eq!(cache(last), row.cache, "the cache the last write of it asked");
    assert_eq!(10 + last % 90, row.max_level[3], "the maximum asked last");
    assert_eq!(i64::from(last), row.last_login, "the login stamp asked last");
    assert_eq!(format!("10.0.{}.{}", last / 256, last % 256), row.last_ip);
}

#[test]
fn a_spam_of_writes_alone_holds_a_write_a_kind_and_stores_the_last_of_each() {
    if fixtures::server().is_none() {
        return;
    }
    let (_fresh, db, node, store) = world("store lanes spam test");
    let row = held(&store, "alice");
    let (release, holder) = locked(&db, row.id, None);
    let asked = spam(&store, row.id);
    let depth: usize = store.lane_depths().iter().sum();
    assert!(depth <= MOST_QUEUED, "{} writes alone asked, {depth} queued", asked.len());
    drop(release);
    holder.join().expect("the test's lock lets go");
    for (n, done) in asked.into_iter().enumerate() {
        done.join().unwrap_or_else(|e| panic!("write {n}: {e:?}"));
    }
    store.lanes_drained();
    let stored = store.load("alice").join().expect("the read").expect("the character");
    assert_last_of_each(&stored);
    store.close();
    node.close();
}

/// A save queued between writes alone writes the row as the world had it then: the writes alone asked after it
/// are written after it, not taken on by those before it.
#[test]
fn writes_alone_asked_after_a_save_are_written_after_it_and_the_final_save_last() {
    if fixtures::server().is_none() {
        return;
    }
    let (_fresh, db, node, store) = world("store lanes order test");
    let row = held(&store, "bob");
    let (release, holder) = locked(&db, row.id, None);
    let mut asked: Vec<Completion<()>> = (0..100).map(|n| store.save_cache(row.id, cache(n))).collect();
    let mut played = (*row).clone();
    played.cache = cache(100);
    played.x += 1;
    let save = store.save_all(vec![ToSave::of(Arc::new(played.clone()), false, false)]).expect("the save is asked");
    asked.extend(save.saves);
    asked.extend((101..200).map(|n| store.save_cache(row.id, cache(n))));
    assert!(store.lane_depths().iter().sum::<usize>() <= MOST_QUEUED, "a write alone before the save, one after");
    drop(release);
    holder.join().expect("the test's lock lets go");
    for done in asked {
        done.join().expect("each write commits");
    }
    store.lanes_drained();
    let stored = store.load("bob").join().expect("the read").expect("the character");
    assert_eq!(cache(199), stored.cache, "the last write alone, after the save");
    assert_eq!(played.x, stored.x, "the save's own fields");

    let (release, holder) = locked(&db, row.id, None);
    let before: Vec<Completion<()>> = (200..300).map(|n| store.save_cache(row.id, cache(n))).collect();
    let mut last = (*stored).clone();
    last.cache = cache(300);
    let final_save = store.save_and_release(Arc::new(last));
    let after = store.save_cache(row.id, cache(301));
    drop(release);
    holder.join().expect("the test's lock lets go");
    for done in before {
        done.join().expect("each write before the final save commits");
    }
    final_save.join().expect("the final save commits");
    assert!(after.join().is_err(), "no write after the final save");
    let stored = store.load("bob").join().expect("the read").expect("the character");
    assert_eq!(cache(300), stored.cache, "the final save's, written last");
    store.close();
    node.close();
}

/// Another world's claim of the session while the writes wait: the lane writes none of them, and every one of
/// them, each the later ones of its kind took on, is answered as the session lost.
#[test]
fn writes_alone_taken_on_are_refused_with_the_session_another_world_took() {
    if fixtures::server().is_none() {
        return;
    }
    let (fresh, db, node, store) = world("store lanes fence test");
    let row = held(&store, "carol");
    let before = fresh.one(&format!("SELECT save_seq FROM characters WHERE id = {}", row.id));
    let (release, holder) = locked(&db, row.id, Some("UPDATE characters SET holder = holder + 1 WHERE id = ?"));
    let asked = spam(&store, row.id);
    drop(release);
    holder.join().expect("the test's lock commits the other world's claim");
    for (n, done) in asked.into_iter().enumerate() {
        match done.join() {
            Err(StoreError::SessionLost(_)) => {}
            other => panic!("write {n}: {other:?}, not the session lost"),
        }
    }
    assert_eq!(before, fresh.one(&format!("SELECT save_seq FROM characters WHERE id = {}", row.id)), "nothing written");
    store.close();
    node.close();
}

/// The store's close runs what is queued: the writes alone taken on are stored, and a store opened after reads them.
#[test]
fn writes_alone_taken_on_are_stored_by_the_close() {
    if fixtures::server().is_none() {
        return;
    }
    let (_fresh, db, node, store) = world("store lanes close test");
    let row = held(&store, "dave");
    let (release, holder) = locked(&db, row.id, None);
    let asked = spam(&store, row.id);
    let letting_go = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(release);
        holder.join().expect("the test's lock lets go");
    });
    store.close();
    letting_go.join().expect("the lock let go");
    for (n, done) in asked.into_iter().enumerate() {
        done.join().unwrap_or_else(|e| panic!("write {n}: {e:?}"));
    }
    let after = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store opens again");
    let stored = after.load("dave").join().expect("the read").expect("the character");
    assert_last_of_each(&stored);
    after.close();
    node.close();
}
