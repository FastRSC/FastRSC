//! A world on its own's store on a Postgres of the test's: its scratch database made, used through the store's
//! interface and dropped.

mod common;

use common::Postgres;
use fastrsc_backbone::one_world::OneWorld;
use fastrsc_backbone::sql::P;
use fastrsc_backbone::store::RealmDefaults;
use fastrsc_server::persist::{CharacterStore, NewCharacter};

fn databases(pg: &Postgres) -> Vec<String> {
    let mut c = fastrsc_backbone::sql::Conn::connect(&pg.target("postgres", "fastrsc test")).expect("a connection");
    let rows = c.query(
        "SELECT datname FROM pg_database WHERE datname NOT IN ('postgres', 'template0', ?) ORDER BY 1",
        &[P::Str(Some("template1".to_string()))],
    );
    rows.expect("the databases").iter().map(|r| fastrsc_backbone::sql::get::string(r, 1).expect("a name")).collect()
}

#[test]
fn a_world_on_its_own_makes_its_scratch_database_and_drops_it() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let defaults = || RealmDefaults { x: 216, y: 744, level: vec![1; 18], xp: vec![0; 18] };
    let world = OneWorld::open(&pg.host(), "postgres", "embedded1", true, defaults()).expect("the world's store");
    let scratch = world.database().to_string();
    assert!(databases(&pg).contains(&scratch), "the scratch database {scratch} among {:?}", databases(&pg));

    assert_eq!(Vec::<String>::new(), world.store().usernames().join().expect("the usernames"));
    let new = NewCharacter {
        username: "alice".into(),
        password: "pw".into(),
        creation_ip: "127.0.0.1".into(),
        last_ip: "127.0.0.1".into(),
        group_id: 10,
        x: 216,
        y: 744,
        created_at: 1,
        last_login: 0,
        level: vec![1; 18],
        xp: vec![0; 18],
    };
    world.store().create(new).join().expect("the character made");
    assert_eq!(vec!["alice".to_string()], world.store().usernames().join().expect("the usernames"));

    // A second world beside it has a database of its own, from the same template.
    let second = OneWorld::open(&pg.host(), "postgres", "embedded2", true, defaults()).expect("a second world's store");
    assert_ne!(scratch, second.database());
    assert_eq!(Vec::<String>::new(), second.store().usernames().join().expect("the usernames"));
    second.close().expect("dropped");

    world.close().expect("dropped");
    let left = databases(&pg);
    assert!(!left.contains(&scratch), "the scratch database is dropped: {left:?}");
    assert_eq!(1, left.len(), "only the schema's template stays: {left:?}");
}
