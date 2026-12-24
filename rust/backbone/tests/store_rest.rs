//! The deployment's IP bans and mutes, chat filter lists and login history in its store, as the Java store's tests
//! hold them (`IpSanctionsTest`, `WordListsTest`, `LoginHistoryRowsTest`, `IpSanctionListMigrationTest`), each on a
//! Postgres of its own.
//!
//! The IP bans and mutes are every world's where upstream keeps a world's in its memory and two files of its working
//! directory (RSCPacketFilter.java:94-140): a deliberate deviation (design §2, D-ip-sanctions-shared). The chat filter
//! lists likewise (MessageFilter.java:27-126, :406-431): a deliberate deviation (design §2, D-filter-words-shared).
//! Every change of a kind bumps the kind's version and goes to every world with it, so the worlds apply the kind's
//! changes in their commits' order.

mod common;

use common::Postgres;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::bus::{Bus, Delivery, Endpoint, Mode};
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::partitions;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::{Conn, get};
use fastrsc_backbone::store::ip_sanctions::IpSanctions;
use fastrsc_backbone::store::word_lists::WordLists;
use fastrsc_backbone::store::{PgCharacterStore, RealmDefaults, pg_character_store};
use fastrsc_server::net::packet_filter::Held;
use fastrsc_server::persist::login_history::{Client, CloseRow, End, OpenRow, Refused, Row, Session, Snapshot};
use fastrsc_server::persist::{CharacterStore, NewCharacter, StoreError};
use fastrsc_server::player::word_filter::{Kind, Stored};
use fastrsc_server::social::staff_order::{
    FilterWordsChanged, IpSanctioned, IpSanctionsCleared, IpSanctionsReloaded, Listed, StaffOrder,
};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const WORLD: i32 = 1;

/// A game time, any: the store keeps ends as they are given, apart from its own clock.
const NOW: i64 = 1_794_618_000_123;

/// A database of the test's own, migrated, on `pg`.
fn fresh(pg: &Postgres, name: &str) -> Database {
    let scratch = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, name), "rrestt")
        .expect("a scratch database");
    Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database")
}

/// A connection outside the store's pool, each statement committed as it runs.
fn test_connection(pg: &Postgres, db: &Database) -> Conn {
    let mut c = Conn::connect(&pg.target(&db.config().database, "fastrsc test")).expect("a connection");
    c.set_auto_commit(true).expect("auto-commit");
    c
}

fn exec(pg: &Postgres, db: &Database, sql: &str) {
    test_connection(pg, db).script(sql).expect("the statement");
}

fn rows(pg: &Postgres, db: &Database, sql: &str) -> Vec<Option<String>> {
    let read = test_connection(pg, db).query(sql, &[]).expect("the query");
    read.iter().map(|r| get::opt_string(r, 1).expect("a text")).collect()
}

fn text(pg: &Postgres, db: &Database, sql: &str) -> Option<String> {
    rows(pg, db, sql).into_iter().next().flatten()
}

fn one(pg: &Postgres, db: &Database, sql: &str) -> i64 {
    let read = test_connection(pg, db).query(sql, &[]).expect("the query");
    get::long(&read[0], 1).expect("a number")
}

/// The orders every world has been sent since the last call, as `reader` receives them.
fn sent(reader: &Arc<dyn Endpoint>) -> Vec<StaffOrder> {
    let mut out = Vec::new();
    for d in reader.arrived() {
        if let Delivery::Received(m) = d
            && m.kind == wire::STAFF
        {
            out.push(wire::read_staff(&m.body).expect("a staff order").order);
        }
    }
    out
}

fn owned(held: &[(&str, i64)]) -> Vec<(String, i64)> {
    held.iter().map(|(h, v)| (h.to_string(), *v)).collect()
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

/// `Held` as a tuple, for comparing: the hosts held, the list, the version.
fn shown(h: Held) -> (Vec<(String, i64)>, Vec<String>, i64) {
    (h.held, h.list, h.version)
}

fn hosts(h: &Held) -> Vec<&str> {
    h.held.iter().map(|(k, _)| k.as_str()).collect()
}

fn of(h: &Held, host: &str) -> Option<i64> {
    h.held.iter().find(|(k, _)| k == host).map(|(_, v)| *v)
}

fn ban(host: &str, until: i64, list: Listed) -> IpSanctioned {
    IpSanctioned { mute: false, host: host.to_string(), until, list, version: 0, world: 0 }
}

fn sanctioned(mute: bool, host: &str, until: i64, list: Listed, version: i64) -> StaffOrder {
    StaffOrder::IpSanctioned(IpSanctioned { mute, host: host.to_string(), until, list, version, world: WORLD })
}

fn words_order(kind: Kind, removed: &[&str], added: &[&str], version: i64) -> StaffOrder {
    StaffOrder::FilterWordsChanged(FilterWordsChanged {
        kind,
        removed: strings(removed),
        added: strings(added),
        version,
        world: WORLD,
    })
}

/// The lines an import logs, kept.
#[derive(Default)]
struct Lines(Mutex<Vec<String>>);

impl Lines {
    fn add(&self, line: &str) {
        self.0.lock().expect("the lines").push(line.to_string());
    }

    fn all(&self) -> Vec<String> {
        self.0.lock().expect("the lines").clone()
    }
}

fn files_in(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .expect("the root")
        .map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn temp_root(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("fastrsc-store-rest-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("the root");
    root
}

// ---- IpSanctionsTest ----

#[test]
fn the_store_holds_what_every_world_holds_and_keeps_the_list_for_the_reloads() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let bus = MemoryBus::new(Mode::Live);
    let reader = bus.join(2, 1).expect("the reader");
    let db = fresh(&pg, "ip sanctions");
    let store = IpSanctions::new(db.clone(), bus.join(WORLD, 1).expect("the bus"), WORLD);
    assert_eq!((vec![], vec![], 0), shown(store.held(false, NOW).expect("held")));
    let _ = store.change(ban("10.0.0.2", -1, Listed::Added));
    let _ = store.change(ban("10.0.0.1", -1, Listed::Added));
    let _ = store.change(IpSanctioned { mute: true, ..ban("10.0.0.1", -1, Listed::Added) });
    let _ = store.change(ban("10.0.0.9", -1, Listed::Added));
    let _ = store.change(ban("10.0.0.9", 0, Listed::Removed));
    let _ = store.change(ban("10.0.0.3", NOW + 60_000, Listed::Untouched));
    // A ban for good of a host banned for a while is held for good and listed, even where the world's copy of the
    // list said it was listed already, and the order sent says so:
    // a deliberate deviation (design §2, D-sanction-reach).
    let _ = store.change(ban("10.0.0.4", NOW + 60_000, Listed::Untouched));
    store.change(ban("10.0.0.4", -1, Listed::Untouched)).join().expect("changed");
    let bans = store.held(false, NOW).expect("held");
    assert_eq!(strings(&["10.0.0.1", "10.0.0.2", "10.0.0.4"]), bans.list);
    assert_eq!(vec!["10.0.0.1", "10.0.0.2", "10.0.0.3", "10.0.0.4"], hosts(&bans));
    assert_eq!(Some(-1), of(&bans, "10.0.0.2"));
    assert_eq!(Some(-1), of(&bans, "10.0.0.4"));
    assert_eq!(Some(NOW + 60_000), of(&bans, "10.0.0.3"), "its end to the millisecond");
    // The reach's read of one host, a deliberate deviation (design §2, D-sanction-reach).
    let read: Vec<i64> = [(false, "10.0.0.2"), (false, "10.0.0.3"), (false, "10.0.0.9"), (true, "10.0.0.1")]
        .into_iter()
        .map(|(mute, host)| store.stored(mute, host).join().expect("stored"))
        .collect();
    assert_eq!(vec![-1, NOW + 60_000, 0, -1], read);
    assert_eq!((owned(&[("10.0.0.1", -1)]), strings(&["10.0.0.1"]), 1), shown(store.held(true, NOW).expect("held")));
    assert_eq!(7, bans.version, "seven changes of the bans");
    let orders = sent(&reader);
    assert_eq!(sanctioned(false, "10.0.0.4", -1, Listed::Added, 7), orders[7], "listed by the store");
    assert_eq!(
        sanctioned(false, "10.0.0.2", -1, Listed::Added, 1),
        orders[0],
        "each change goes to every world with its version and its world"
    );
    assert_eq!(sanctioned(true, "10.0.0.1", -1, Listed::Added, 1), orders[2], "the mutes count apart");
    let versions: Vec<i64> = orders
        .iter()
        .filter_map(|o| match o {
            StaffOrder::IpSanctioned(s) if !s.mute => Some(s.version),
            _ => None,
        })
        .collect();
    assert_eq!(vec![1, 2, 3, 4, 5, 6, 7], versions, "in the order made");

    // A ban held to its end's millisecond, as the filter reads it, and dropped once past it as a world boots.
    assert_eq!(Some(NOW + 60_000), of(&store.held(false, NOW + 60_000).expect("held"), "10.0.0.3"));
    assert_eq!(vec!["10.0.0.1", "10.0.0.2", "10.0.0.4"], hosts(&store.held(false, NOW + 60_001).expect("held")));
    assert_eq!(0, one(&pg, &db, "SELECT count(*) FROM ip_sanctions WHERE host = '10.0.0.3'"));

    // clearAllIpBans holds none and keeps the list; reloadIpBans holds the list for good and keeps the timed holds,
    // a listed host's made for good, the mutes untouched: a deliberate deviation (design §2, D-sanction-reach).
    store.cleared(false).join().expect("cleared");
    assert_eq!(
        (vec![], strings(&["10.0.0.1", "10.0.0.2", "10.0.0.4"]), 8),
        shown(store.held(false, NOW).expect("held"))
    );
    let _ = store.change(ban("10.0.0.5", NOW + 30_000, Listed::Untouched));
    let _ = store.change(ban("10.0.0.1", NOW + 30_000, Listed::Untouched));
    store.reloaded(false).join().expect("reloaded");
    assert_eq!(
        (
            owned(&[("10.0.0.1", -1), ("10.0.0.2", -1), ("10.0.0.4", -1), ("10.0.0.5", NOW + 30_000)]),
            strings(&["10.0.0.1", "10.0.0.2", "10.0.0.4"]),
            11
        ),
        shown(store.held(false, NOW).expect("held"))
    );
    assert_eq!((owned(&[("10.0.0.1", -1)]), strings(&["10.0.0.1"]), 1), shown(store.held(true, NOW).expect("held")));
    assert_eq!(
        vec![
            StaffOrder::IpSanctionsCleared(IpSanctionsCleared { mute: false, version: 8 }),
            sanctioned(false, "10.0.0.5", NOW + 30_000, Listed::Untouched, 9),
            sanctioned(false, "10.0.0.1", NOW + 30_000, Listed::Untouched, 10),
            StaffOrder::IpSanctionsReloaded(IpSanctionsReloaded { mute: false, version: 11 }),
        ],
        sent(&reader),
        "a clear and a reload take the kind's version too"
    );
    store.close();
}

/// A change whose commit fails reaches no world: on a bus outside the database its order is posted once the commit
/// is answered (`Endpoint::post_within`), not as the transaction writes it. The commit fails here on a check that
/// waits for it, as a deferred constraint does.
#[test]
fn a_change_of_an_ip_sanction_whose_commit_fails_reaches_no_world() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let bus = MemoryBus::new(Mode::Live);
    let reader = bus.join(2, 1).expect("the reader");
    let db = fresh(&pg, "ip sanctions failing");
    let store = IpSanctions::new(db.clone(), bus.join(WORLD, 1).expect("the bus"), WORLD);
    exec(
        &pg,
        &db,
        "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused at commit'; END $$",
    );
    exec(
        &pg,
        &db,
        "CREATE CONSTRAINT TRIGGER refuse AFTER INSERT OR UPDATE ON ip_sanctions DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION refuse()",
    );

    assert!(store.change(ban("10.0.0.2", -1, Listed::Added)).join().is_err());

    assert_eq!((vec![], vec![], 0), shown(store.held(false, NOW).expect("held")), "nothing held");
    assert_eq!(Vec::<StaffOrder>::new(), sent(&reader), "no world told");
}

#[test]
fn each_host_of_a_data_roots_files_is_taken_once_and_the_files_are_left() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let root = temp_root("ips");
    let bus = MemoryBus::new(Mode::Live);
    let reader = bus.join(2, 1).expect("the reader");
    let db = fresh(&pg, "ip sanctions");
    let store = IpSanctions::new(db.clone(), bus.join(WORLD, 1).expect("the bus"), WORLD);
    let _ = store.change(ban("10.0.0.2", -1, Listed::Added));
    store.change(ban("10.0.0.1", -1, Listed::Added)).join().expect("changed");
    sent(&reader);

    // No file, or an empty one: nothing taken, nothing said, nothing made.
    let lines = Lines::default();
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    std::fs::write(root.join("ipmutes.txt"), "").expect("written");
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    assert_eq!(Vec::<String>::new(), lines.all());
    assert_eq!(vec!["ipmutes.txt"], files_in(&root));

    let file = "10.0.0.2\n 10.0.0.3 \n\n10.0.0.4\n10.0.0.3\n";
    std::fs::write(root.join("ipbans.txt"), file).expect("written");
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    assert_eq!(strings(&["10.0.0.1", "10.0.0.2", "10.0.0.3", "10.0.0.4"]), store.held(false, NOW).expect("held").list);
    assert_eq!(
        owned(&[("10.0.0.1", -1), ("10.0.0.2", -1), ("10.0.0.3", -1), ("10.0.0.4", -1)]),
        store.held(false, NOW).expect("held").held
    );
    let said = lines.all();
    assert_eq!(1, said.len(), "{said:?}");
    assert!(
        said[0].starts_with("Took the 3 IP bans of ")
            && said[0].ends_with(
                " not taken before into the deployment's store, 2 of them new to it; the file is left as it is"
            ),
        "{said:?}"
    );
    assert_eq!(
        vec![sanctioned(false, "10.0.0.3", -1, Listed::Added, 3), sanctioned(false, "10.0.0.4", -1, Listed::Added, 4)],
        sent(&reader),
        "what every world is told, as changes of the kind"
    );
    assert_eq!(
        file,
        std::fs::read_to_string(root.join("ipbans.txt")).expect("read"),
        "the operator's file is not rewritten"
    );

    // A host lifted since stays lifted at the next boot, the file edited or not; a host new to the file is taken.
    store.change(ban("10.0.0.3", 0, Listed::Removed)).join().expect("changed");
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    assert_eq!(strings(&["10.0.0.1", "10.0.0.2", "10.0.0.4"]), store.held(false, NOW).expect("held").list);
    assert_eq!(1, lines.all().len(), "{:?}", lines.all());
    std::fs::write(root.join("ipbans.txt"), format!("{file}10.0.0.5\n")).expect("written");
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    let now = store.held(false, NOW).expect("held");
    assert_eq!(strings(&["10.0.0.1", "10.0.0.2", "10.0.0.4", "10.0.0.5"]), now.list);
    assert_eq!(vec!["10.0.0.1", "10.0.0.2", "10.0.0.4", "10.0.0.5"], hosts(&now));
    let said = lines.all();
    assert_eq!(2, said.len(), "{said:?}");
    assert!(said[1].starts_with("Took the 1 IP ban of "), "{said:?}");
    assert_eq!(
        vec![sanctioned(false, "10.0.0.3", 0, Listed::Removed, 5), sanctioned(false, "10.0.0.5", -1, Listed::Added, 6)],
        sent(&reader)
    );
    let _ = std::fs::remove_dir_all(&root);
}

// ---- WordListsTest ----

#[test]
fn each_list_in_its_order_and_every_change_a_staff_row_and_an_order_to_every_world() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let bus = MemoryBus::new(Mode::Live);
    let reader = bus.join(2, 1).expect("the reader");
    let db = fresh(&pg, "word lists");
    let store = WordLists::new(db.clone(), bus.join(WORLD, 1).expect("the bus"), WORLD);
    exec(
        &pg,
        &db,
        "WITH u AS (INSERT INTO users (label, rank, password, created_ms) VALUES ('Mod One', 3, 'x', 0) RETURNING id) INSERT INTO accounts (username, username_hash, user_id, created_ws, creation_ip) SELECT 'Mod One', 1, id, 0, '127.0.0.1' FROM u",
    );
    let mod_one = || Some("mod one".to_string());
    assert_eq!(Stored { words: vec![], version: 0 }, store.held(Kind::Bad).expect("held"));
    let _ = store.change(Kind::Bad, vec![], strings(&["foo"]), mod_one());
    let _ = store.change(Kind::Bad, vec![], strings(&["bar", "foo"]), mod_one());
    let _ = store.change(Kind::Bad, strings(&["foo"]), vec![], mod_one());
    let _ = store.change(Kind::Bad, strings(&["nope"]), vec![], mod_one());
    store.change(Kind::Alert, vec![], strings(&["\"ex\\act\""]), None).join().expect("changed");
    assert_eq!(
        Stored { words: strings(&["bar", "foo"]), version: 4 },
        store.held(Kind::Bad).expect("held"),
        "the first foo taken off, a word the list lacks none"
    );
    assert_eq!(
        Stored { words: strings(&["\"ex\\act\""]), version: 1 },
        store.held(Kind::Alert).expect("held"),
        "the lists count apart"
    );
    assert_eq!(Stored { words: vec![], version: 0 }, store.held(Kind::Good).expect("held"));
    assert_eq!(
        vec![
            words_order(Kind::Bad, &[], &["foo"], 1),
            words_order(Kind::Bad, &[], &["bar", "foo"], 2),
            words_order(Kind::Bad, &["foo"], &[], 3),
            words_order(Kind::Bad, &["nope"], &[], 4),
            words_order(Kind::Alert, &[], &["\"ex\\act\""], 1),
        ],
        sent(&reader),
        "each change to every world, with its version"
    );

    assert_eq!(
        vec![
            Some("1 mod one 1 filter_words".to_string()),
            Some("1 mod one 1 filter_words".to_string()),
            Some("1 mod one 1 filter_words".to_string()),
            Some("1 mod one 1 filter_words".to_string()),
            Some("1 - - filter_words".to_string()),
        ],
        rows(
            &pg,
            &db,
            "SELECT world || ' ' || coalesce(issuer, '-') || ' ' || coalesce(issuer_id::text, '-') || ' ' || action FROM staff_actions ORDER BY id"
        ),
        "a staff row a change, by the staff member's account"
    );
    assert_eq!(
        Some("true".to_string()),
        text(
            &pg,
            &db,
            "SELECT (detail = '{\"list\": \"bad\", \"removed\": [], \"added\": [\"bar\", \"foo\"]}'::jsonb)::text FROM staff_actions ORDER BY id OFFSET 1 LIMIT 1"
        )
    );
    assert_eq!(
        Some("\"ex\\act\"".to_string()),
        text(&pg, &db, "SELECT detail -> 'added' ->> 0 FROM staff_actions WHERE detail ->> 'list' = 'alert'")
    );
}

/// A change whose commit fails reaches no world, as an IP sanction's.
#[test]
fn a_change_of_a_word_list_whose_commit_fails_reaches_no_world() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let bus = MemoryBus::new(Mode::Live);
    let reader = bus.join(2, 1).expect("the reader");
    let db = fresh(&pg, "word lists failing");
    let store = WordLists::new(db.clone(), bus.join(WORLD, 1).expect("the bus"), WORLD);
    exec(
        &pg,
        &db,
        "CREATE FUNCTION refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused at commit'; END $$",
    );
    exec(
        &pg,
        &db,
        "CREATE CONSTRAINT TRIGGER refuse AFTER INSERT ON filter_words DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION refuse()",
    );
    assert!(store.change(Kind::Bad, vec![], strings(&["foo"]), None).join().is_err());
    assert_eq!(Stored { words: vec![], version: 0 }, store.held(Kind::Bad).expect("held"));
    assert_eq!(Vec::<StaffOrder>::new(), sent(&reader), "no world told");
}

#[test]
fn each_word_of_a_data_roots_files_is_taken_once_and_the_files_are_left() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let root = temp_root("words");
    let bus = MemoryBus::new(Mode::Live);
    let reader = bus.join(2, 1).expect("the reader");
    let db = fresh(&pg, "word lists");
    let store = WordLists::new(db.clone(), bus.join(WORLD, 1).expect("the bus"), WORLD);
    store.change(Kind::Bad, vec![], strings(&["bar"]), None).join().expect("changed");
    sent(&reader);

    // No file, or one with no word upstream's load keeps: nothing taken, nothing said, nothing made.
    let lines = Lines::default();
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    std::fs::write(root.join("goodwords.txt"), "ab\n").expect("written");
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    assert_eq!(Vec::<String>::new(), lines.all());
    assert_eq!(vec!["goodwords.txt"], files_in(&root));

    // Each line as upstream's load keeps it: lower-cased, three characters or more (MessageFilter.java:40-92).
    let file = "Foo\nab\nbar\nfoo\nQux\n";
    std::fs::write(root.join("badwords.txt"), file).expect("written");
    std::fs::write(root.join("alertwords.txt"), "\"exact\"\n").expect("written");
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    assert_eq!(
        Stored { words: strings(&["bar", "foo", "foo", "qux"]), version: 2 },
        store.held(Kind::Bad).expect("held"),
        "a word as many times as the file holds it, less those the list holds"
    );
    assert_eq!(strings(&["\"exact\""]), store.held(Kind::Alert).expect("held").words);
    let said = lines.all();
    assert_eq!(2, said.len(), "{said:?}");
    let bad = root.join("badwords.txt");
    assert!(
        said[0].starts_with(&format!("Took the 3 badwords of {}", bad.display()))
            && said[0].ends_with(
                " not taken before into the deployment's store, putting 3 lines on its list; the file is left as it is"
            ),
        "{}",
        said[0]
    );
    assert!(said[1].starts_with("Took the 1 alertword of "), "{}", said[1]);
    assert_eq!(
        vec![words_order(Kind::Bad, &[], &["foo", "foo", "qux"], 2), words_order(Kind::Alert, &[], &["\"exact\""], 1)],
        sent(&reader),
        "what every world is told, as changes of the lists"
    );
    assert_eq!(file, std::fs::read_to_string(&bad).expect("read"), "the operator's file is not rewritten");
    assert_eq!(
        vec![Some(format!("bad {}", bad.display()))],
        rows(
            &pg,
            &db,
            "SELECT detail ->> 'list' || ' ' || (detail ->> 'file') FROM staff_actions WHERE jsonb_exists(detail, 'file') AND detail ->> 'list' = 'bad'"
        )
    );

    // A word taken off since stays off at the next boot; a word new to the file is taken.
    store.change(Kind::Bad, strings(&["foo"]), vec![], Some("mod".to_string())).join().expect("changed");
    sent(&reader);
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    assert_eq!(strings(&["bar", "foo", "qux"]), store.held(Kind::Bad).expect("held").words);
    assert_eq!(2, lines.all().len(), "{:?}", lines.all());
    assert_eq!(Vec::<StaffOrder>::new(), sent(&reader), "a boot that takes nothing tells no world");
    std::fs::write(&bad, format!("{file}newword\n")).expect("written");
    store.import_files(&root, &|l| lines.add(l)).expect("imported");
    assert_eq!(strings(&["bar", "foo", "qux", "newword"]), store.held(Kind::Bad).expect("held").words);
    let said = lines.all();
    assert!(said.last().expect("a line").starts_with("Took the 1 badword of "), "{said:?}");
    assert_eq!(vec![words_order(Kind::Bad, &[], &["newword"], 4)], sent(&reader));
    assert_eq!(Vec::<String>::new(), store.held(Kind::Good).expect("held").words);
    let _ = std::fs::remove_dir_all(&root);
}

/// The store out of reach as a world boots fails the boot, as the IP sanctions' does: the import and the load of
/// either fail with the database out of reach, before the world takes a player.
#[test]
fn the_store_out_of_reach_at_a_boot_fails_it_as_the_ip_sanctions_do() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let root = temp_root("closed");
    let bus = MemoryBus::new(Mode::Live);
    let db = fresh(&pg, "word lists closed");
    std::fs::write(root.join("badwords.txt"), "foo\n").expect("written");
    std::fs::write(root.join("ipbans.txt"), "10.0.0.1\n").expect("written");
    let words = WordLists::new(db.clone(), bus.join(WORLD, 1).expect("the bus"), WORLD);
    let ips = IpSanctions::new(db.clone(), bus.join(WORLD, 1).expect("the bus"), WORLD);
    db.close();
    let boots: Vec<(&str, Result<(), StoreError>)> = vec![
        ("the words' import", words.import_files(&root, &|_| {})),
        ("the words' load", words.held(Kind::Bad).map(|_| ())),
        ("the IP sanctions' import", ips.import_files(&root, &|_| {})),
        ("the IP sanctions' load", ips.held(false, 0).map(|_| ())),
    ];
    for (what, boot) in boots {
        let e = boot.expect_err(what);
        assert!(e.out_of_reach(), "{what}: {e:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

// ---- LoginHistoryRowsTest ----

fn client() -> Client {
    Client {
        ip: Some("::ffff:10.1.2.3".to_string()),
        port: 50_123,
        web_socket: true,
        tls: Some(true),
        user_agent: Some("Mozilla/5.0".to_string()),
        origin: Some("https://example.org".to_string()),
        forwarded_for: Some("203.0.113.9".to_string()),
        family: Some("custom".to_string()),
        version: 10010,
        android: true,
        uid: Some(42),
        hash: Some("maphash".to_string()),
    }
}

fn at(x: i32) -> Option<Snapshot> {
    Some(Snapshot {
        x,
        y: 648,
        combat: Some(3),
        total: 27,
        coins: Some(100),
        wealth: Some(5_000),
        played_ms: Some(90_000),
    })
}

fn opened(session: Session, character_id: i64, at_x: i32) -> OpenRow {
    OpenRow {
        session,
        character_id,
        username: "Alice".to_string(),
        client: client(),
        reconnect: false,
        response: 64,
        at: at(at_x),
    }
}

fn open(session: Session, character_id: i64, at_x: i32) -> Row {
    Row::Open(opened(session, character_id, at_x))
}

fn defaults() -> RealmDefaults {
    let level = (0..18).map(|i| if i == 3 { 10 } else { 1 }).collect();
    let xp = (0..18).map(|i| if i == 3 { 4000 } else { 0 }).collect();
    RealmDefaults { x: 216, y: 451, level, xp }
}

/// A deployment on `db` with both realms declared, its bus in the database (`Fixtures.pg`).
fn deployment(db: &Database) -> Deployment {
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
    let d = Deployment::new(db.clone(), bus, Duration::from_secs(30), Duration::from_secs(600));
    d.define_realm("radium").expect("the realm");
    d.define_realm("kimchi").expect("the realm");
    d
}

fn alice(store: &PgCharacterStore) -> i64 {
    let d = defaults();
    store
        .create(NewCharacter {
            username: "Alice".to_string(),
            password: "pw".to_string(),
            creation_ip: "10.0.0.1".to_string(),
            last_ip: "0.0.0.0".to_string(),
            group_id: 10,
            x: 216,
            y: 451,
            created_at: 1_000,
            last_login: 0,
            level: d.level,
            xp: d.xp,
        })
        .join()
        .expect("Alice")
        .id
}

#[test]
fn sessions_and_refusals_are_written_and_closed() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "login history rows test");
    let d = deployment(&db);
    let three = d.register(3, "Three", "radium", false).expect("the world");
    three.set_log(Arc::new(|_| {}));
    let store = PgCharacterStore::new(three.clone(), Some(defaults()), 2).expect("the store");
    let alice = alice(&store);
    let sink = store.login_history().expect("the store keeps a login history");
    let s1 = Session { seq: 1, login_ms: 1_000_000 };
    let s2 = Session { seq: 2, login_ms: 2_000_000 };
    let bare = Client {
        ip: Some("not an address".to_string()),
        port: 1,
        web_socket: false,
        tls: None,
        user_agent: None,
        origin: None,
        forwarded_for: None,
        family: None,
        version: 177,
        android: false,
        uid: None,
        hash: None,
    };
    sink.write(&[
        open(s1, alice, 120),
        Row::Close(CloseRow { session: s1, logout_ms: 1_060_000, end: End::Logout, detail: None, at: at(121) }),
        Row::Open(OpenRow { reconnect: true, ..opened(s2, alice, 121) }),
        Row::Refused(Refused {
            at_ms: 1_500_000,
            name: "ALICE".to_string(),
            character_id: alice,
            client: client(),
            reconnect: false,
            response: 3,
        }),
        Row::Refused(Refused {
            at_ms: 1_600_000,
            name: "nobody\0".to_string(),
            character_id: 0,
            client: bare,
            reconnect: false,
            response: 7,
        }),
    ])
    .expect("written");
    assert_eq!(2, one(&pg, &db, "SELECT count(*) FROM game_session_log"));
    let account = format!("(SELECT account_id FROM characters WHERE id = {alice})");
    assert_eq!(
        Some(format!(
            "1000000|1060000|logout|f|120|121|3|27|100|5000|90000|{}|1|3|{}|Alice|10.1.2.3|50123|t|t|Mozilla/5.0|https://example.org|203.0.113.9|custom|10010|t|42|maphash|f|64",
            three.instance, three.realm_id
        )),
        text(
            &pg,
            &db,
            &format!(
                "SELECT concat_ws('|', login_ms, logout_ms, logout_reason, logout_estimated, login_x, logout_x, logout_combat, logout_total, logout_coins, logout_wealth, logout_played_ms, instance, seq, world, realm, username, net, port, websocket, tls, user_agent, origin, forwarded_for, client_family, client_version, android, client_uid, client_hash, reconnect, response) FROM game_session_log WHERE seq = 1 AND account_id = {account}"
            )
        )
    );
    assert_eq!(
        Some("::ffff:10.1.2.3".to_string()),
        text(&pg, &db, "SELECT ip FROM game_session_log WHERE seq = 1"),
        "the address as the socket gave it"
    );
    assert_eq!(None, text(&pg, &db, "SELECT logout_ms::text FROM game_session_log WHERE seq = 2"), "still open");

    // Asked again after its commit's answer was lost: the session written already stands.
    sink.write(&[open(s1, alice, 120)]).expect("written");
    assert_eq!(2, one(&pg, &db, "SELECT count(*) FROM game_session_log"));
    assert_eq!(
        Some("logout".to_string()),
        text(&pg, &db, "SELECT logout_reason::text FROM game_session_log WHERE seq = 1")
    );

    sink.write(&[Row::Close(CloseRow {
        session: s2,
        logout_ms: 1_999_000,
        end: End::ConnectionLost,
        detail: Some("detail".to_string()),
        at: None,
    })])
    .expect("written");
    assert_eq!(
        Some("2000000|connection_lost|detail|f|t|t".to_string()),
        text(
            &pg,
            &db,
            "SELECT concat_ws('|', logout_ms, logout_reason, logout_detail, logout_estimated, logout_x IS NULL AND logout_total IS NULL, reconnect) FROM game_session_log WHERE seq = 2"
        ),
        "a close in a later batch updates the row, never before its login"
    );

    let account_id = text(&pg, &db, &format!("SELECT {account}::text")).expect("an account");
    assert_eq!(
        Some(format!("ALICE|{account_id}|{alice}|invalid_credentials|3|10.1.2.3")),
        text(
            &pg,
            &db,
            "SELECT concat_ws('|', name, account_id, character_id, refusal, response, host(net)) FROM login_refusals WHERE at_ms = 1500000"
        )
    );
    assert_eq!(
        Some("nobody\u{FFFD}|attempts_exceeded|not an address|t".to_string()),
        text(
            &pg,
            &db,
            "SELECT concat_ws('|', name, refusal, ip, account_id IS NULL AND character_id IS NULL AND net IS NULL) FROM login_refusals WHERE at_ms = 1600000"
        )
    );

    // A row the database refuses for what it holds is dropped with a line, the rest of its batch written.
    let said = Arc::new(Mutex::new(Vec::<String>::new()));
    let kept = said.clone();
    three.set_log(Arc::new(move |l| kept.lock().expect("the log").push(l.to_string())));
    let no_ip = Client { ip: None, ..client() };
    sink.write(&[
        Row::Refused(Refused {
            at_ms: 1_700_000,
            name: "no ip".to_string(),
            character_id: 0,
            client: no_ip,
            reconnect: false,
            response: 3,
        }),
        Row::Refused(Refused {
            at_ms: 1_800_000,
            name: "kept".to_string(),
            character_id: 0,
            client: client(),
            reconnect: false,
            response: 4,
        }),
    ])
    .expect("written");
    assert_eq!(1, one(&pg, &db, "SELECT count(*) FROM login_refusals WHERE at_ms >= 1700000"));
    let said = said.lock().expect("the log").clone();
    assert_eq!(1, said.len(), "{said:?}");
    assert!(
        said[0].starts_with("login history: a row refused, dropped: RefusedRow[atMs=1700000, name=no ip, characterId=0, client=Client[ip=null, "),
        "{said:?}"
    );
    store.close();
    three.close();
    d.close();
}

#[test]
fn the_instance_going_down_closes_what_it_left_open_and_the_upkeep_closes_the_orphans() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "login history rows test");
    let d = deployment(&db);
    let three = d.register(3, "Three", "radium", false).expect("the world");
    three.set_log(Arc::new(|_| {}));
    let store = PgCharacterStore::new(three.clone(), Some(defaults()), 2).expect("the store");
    let alice = alice(&store);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("the clock").as_millis() as i64;
    // The migration made this month's partitions, so no row lands in the default one, which would keep its month's
    // from being made.
    let month = text(&pg, &db, "SELECT to_char(now() AT TIME ZONE 'UTC', 'YYYYMM')").expect("the month");
    for table in ["game_session_log", "login_refusals"] {
        assert_eq!(1, one(&pg, &db, &format!("SELECT count(*) FROM pg_class WHERE relname = '{table}_{month}'")));
    }
    store
        .login_history()
        .expect("a login history")
        .write(&[open(Session { seq: 1, login_ms: now - 60_000 }, alice, 120)])
        .expect("written");
    let beat = one(&pg, &db, "SELECT (extract(epoch FROM heartbeat) * 1000)::bigint FROM worlds WHERE number = 3");
    let again = d.register(3, "Three", "radium", true).expect("the world again");
    again.set_log(Arc::new(|_| {}));
    assert_eq!(
        Some(format!("{beat}|server_stop|t")),
        text(
            &pg,
            &db,
            &format!(
                "SELECT concat_ws('|', logout_ms, logout_reason, logout_estimated) FROM game_session_log WHERE instance = {}",
                three.instance
            )
        ),
        "closed at the old instance's last heartbeat"
    );

    // Written by the old instance's writer after it went down: no going down is left to close it.
    store
        .login_history()
        .expect("a login history")
        .write(&[open(Session { seq: 2, login_ms: now - 30_000 }, alice, 120)])
        .expect("written");
    {
        let live = PgCharacterStore::new(again.clone(), Some(defaults()), 1).expect("the store");
        live.login_history()
            .expect("a login history")
            .write(&[open(Session { seq: 1, login_ms: now - 10_000 }, alice, 120)])
            .expect("written");
        live.close();
    }
    let p = partitions::upkeep(&db, Some(now / 1000), None, None, &|_| {}).expect("the upkeep");
    assert_eq!(1, p.closed, "the orphan alone: the up instance's session stays open");
    assert_eq!(
        Some("server_stop|t".to_string()),
        text(&pg, &db, "SELECT concat_ws('|', logout_reason, logout_estimated) FROM game_session_log WHERE seq = 2")
    );
    assert_eq!(
        1,
        one(
            &pg,
            &db,
            &format!("SELECT count(*) FROM game_session_log WHERE logout_ms IS NULL AND instance = {}", again.instance)
        )
    );
    assert_eq!(
        Some(format!("game_session_log_{month}")),
        text(&pg, &db, "SELECT DISTINCT tableoid::regclass::text FROM game_session_log")
    );
    store
        .login_history()
        .expect("a login history")
        .write(&[Row::Refused(Refused {
            at_ms: now,
            name: "x".to_string(),
            character_id: 0,
            client: client(),
            reconnect: false,
            response: 4,
        })])
        .expect("written");
    assert_eq!(
        Some(format!("login_refusals_{month}")),
        text(&pg, &db, "SELECT tableoid::regclass::text FROM login_refusals")
    );
    again.close();
    store.close();
    three.close();
    d.close();
}

// ---- IpSanctionListMigrationTest ----

/// `V19__ip_sanction_list_for_good`: a host held for good and not listed, as a ban for good of a host held for a
/// while left it, is listed, so a reload holds it still; a timed hold is not, and a listed host stays as it is.
#[test]
fn every_host_held_for_good_is_listed() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let empty = {
        let mut c = Conn::connect(&pg.target("postgres", "fastrsc test")).expect("a connection");
        c.set_auto_commit(true).expect("auto-commit");
        c.update("CREATE DATABASE migrated", &[]).expect("a database");
        Database::reader(Config::of(&pg.host(), "migrated", "postgres", None, "fastrsc test"))
    };
    exec(
        &pg,
        &empty,
        "CREATE TABLE schema_migrations (name text PRIMARY KEY, applied_at timestamptz NOT NULL DEFAULT now(), checksum text)",
    );
    for (name, script) in fastrsc_backbone::migrations::all() {
        if name == "V19__ip_sanction_list_for_good" {
            break;
        }
        exec(&pg, &empty, script);
        exec(
            &pg,
            &empty,
            &format!(
                "INSERT INTO schema_migrations (name, checksum) VALUES ('{name}', '{}')",
                database::checksum(script)
            ),
        );
    }
    exec(
        &pg,
        &empty,
        "INSERT INTO ip_sanctions (kind, host, expires_ms) VALUES ('ban', '10.0.0.1', NULL), ('ban', '10.0.0.2', NULL), ('ban', '10.0.0.3', 5000), ('mute', '10.0.0.4', NULL)",
    );
    exec(&pg, &empty, "INSERT INTO ip_sanction_list (kind, host) VALUES ('ban', '10.0.0.2'), ('ban', '10.0.0.9')");
    empty.close();
    let db = Database::open_with(
        Config::of(&pg.host(), "migrated", "postgres", None, "migrated"),
        &fastrsc_backbone::migrations::all(),
        &mut |_| {},
    )
    .expect("migrated");
    let d = deployment(&db);
    assert_eq!(
        Some("ban 10.0.0.1, ban 10.0.0.2, ban 10.0.0.9, mute 10.0.0.4".to_string()),
        text(&pg, &db, "SELECT string_agg(kind || ' ' || host, ', ' ORDER BY kind, host) FROM ip_sanction_list")
    );
    d.close();
}

/// A character no session holds read with its save sequence and written over, as a staff edit of a stored character
/// reads and writes it (`StaffEdits`).
#[test]
fn a_stored_character_is_read_and_written_over() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let db = fresh(&pg, "stored character test");
    let d = deployment(&db);
    let three = d.register(3, "Three", "radium", false).expect("the world");
    three.set_log(Arc::new(|_| {}));
    let store = PgCharacterStore::new(three.clone(), Some(defaults()), 2).expect("the store");
    let alice = alice(&store);
    let mut c = test_connection(&pg, &db);
    c.set_auto_commit(false).expect("a transaction");
    let stored =
        pg_character_store::read_stored(&mut c, alice, store.cache_keys()).expect("read").expect("Alice's stored row");
    assert_eq!(alice, stored.row.id);
    let mut next = stored.row.clone();
    next.fatigue = 1_234;
    pg_character_store::write_stored(&mut c, store.cache_keys(), &stored, &next).expect("written");
    c.commit().expect("committed");
    assert_eq!(1_234, one(&pg, &db, &format!("SELECT fatigue FROM characters WHERE id = {alice}")));
}
