//! `HostedOwnersTest`'s translation, on a Postgres of the test's: the owners' watch of a realm's hosted bots
//! (`HostedOwners`, docs/hosted-engine.md §13) sends a page its login's bots at once, as the owner's list reads them,
//! and again at each change of its user's rows, without a poll; another login's page hears nothing of them, and a page
//! that stopped watching is sent nothing. What is sent is written as the JVM's mapper writes it.
//! A deliberate deviation (design §2, D-hosted-engine).

#![cfg(feature = "host")]

mod common;

use common::Postgres;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::hosted_bots::{self, Bot};
use fastrsc_backbone::hosted_owners::{self, HostedOwners};
use fastrsc_backbone::sql::{P, get};
use fastrsc_backbone::store::{PgCharacterStore, RealmDefaults};
use fastrsc_map::json::{Node, Value};
use fastrsc_server::net::map_links::Owners;
use fastrsc_server::persist::{CharacterStore, NewCharacter};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// `{"bots": [Bot], "running"}` as Jackson writes it (`JsonMapper.writeValueAsString` of a `LinkedHashMap` holding a
/// `List<HostedBots.Bot>` and a long), from the JVM.
const JACKSON: &str = r#"{"bots":[{"realm":"radium","character":"Alice","world":1,"entry":"main.ts","files":{"main.ts":3,"a.ts":1},"program":"00ff","running":true,"generation":2,"state":"running","reason":"","stateMs":1234,"api":10,"updateError":"","lastStatus":"{\"md\":true,\"lines\":[]}"}],"running":1}"#;

#[test]
fn a_page_is_sent_as_the_jvms_mapper_writes_it() {
    let b = Bot {
        realm: "radium".to_string(),
        character: "Alice".to_string(),
        world: 1,
        entry: "main.ts".to_string(),
        files: vec![("main.ts".to_string(), 3), ("a.ts".to_string(), 1)],
        program: "00ff".to_string(),
        running: true,
        generation: 2,
        state: "running".to_string(),
        reason: String::new(),
        state_ms: 1234,
        api: 10,
        update_error: String::new(),
        last_status: Some("{\"md\":true,\"lines\":[]}".to_string()),
    };
    assert_eq!(JACKSON, hosted_owners::sent(&[b], 1).to_json());
}

fn next(q: &Receiver<Value>) -> Node {
    let v = q.recv_timeout(Duration::from_secs(10)).expect("the page is sent its bots");
    Node::parse(&v.to_json()).expect("its JSON")
}

#[test]
fn a_page_is_sent_its_logins_bots_at_once_and_at_each_change_of_them_alone() {
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let scratch = database::scratch(&Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc hosted"), "rowners")
        .expect("a scratch database");
    let db = Database::open_with(scratch, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database");
    let deployment = Deployment::new(
        db.clone(),
        Arc::new(fastrsc_backbone::bus::no_bus::NoBus::new(fastrsc_backbone::bus::Mode::Stepped)),
        Duration::from_secs(86_400),
        Duration::from_secs(86_400),
    );
    deployment.define_realm("radium").expect("the realm");
    let node = deployment.register(1, "owners", "radium", true).expect("the world registers");
    node.set_log(Arc::new(|_| {}));
    let defaults = RealmDefaults { x: 216, y: 744, level: vec![1; 18], xp: vec![0; 18] };
    let store = PgCharacterStore::new(node.clone(), Some(defaults), 1).expect("the store");
    let make = |name: &str| {
        store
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
            .expect("the character")
    };
    let wren = make("Wren");
    make("Ash");
    db.tx(|c| {
        Ok(c.update(
            &format!("INSERT INTO hosted_bots (character_id, user_id, realm, world, entry, files, ir, ir_sha256, interests, desired, api, sources) SELECT c.id, a.user_id, c.realm, 1, 'main.ts', '{{\"main.ts\": 1}}'::jsonb, 'the ir', sha256('the ir'::bytea), 0, 'running', {}, '{{\"main.ts\": \"main\"}}'::jsonb FROM characters c JOIN accounts a ON a.id = c.account_id WHERE c.id = ?", hosted_bots::API),
            &[P::Long(wren.id)],
        )?)
    })
    .expect("the bot's row");
    let user = db
        .tx(|c| Ok(c.query("SELECT user_id FROM hosted_bots WHERE character_id = ?", &[P::Long(wren.id)])?))
        .map(|r| get::long(&r[0], 1).expect("a user"))
        .expect("the bot's user");
    let listed = |names: &[&str]| {
        let names: HashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
        db.snapshot(|c| {
            Ok(hosted_owners::sent(&hosted_bots::list(c, user, node.realm_id, &names)?, hosted_bots::running(c, user)?))
        })
        .map(|v| Node::parse(&v.to_json()).expect("its JSON"))
        .expect("the owner's list")
    };

    let owners = HostedOwners::start(db.clone(), node.realm_id, Arc::new(|_| {})).expect("the watch starts");
    let (to_wren, wren_q) = channel();
    let (to_ash, ash_q) = channel();
    let to_wren = std::sync::Mutex::new(to_wren);
    let to_ash = std::sync::Mutex::new(to_ash);
    let stop = owners.watch(
        vec!["Wren".to_string()],
        Arc::new(move |v| {
            let _ = to_wren.lock().expect("the page").send(v);
        }),
    );
    let _ash = owners.watch(
        vec!["Ash".to_string()],
        Arc::new(move |v| {
            let _ = to_ash.lock().expect("the page").send(v);
        }),
    );

    let first = next(&wren_q);
    assert_eq!(listed(&["Wren"]), first, "the bots as the owner's list has them");
    assert_eq!(1, first.path("bots").size());
    assert_eq!(0, next(&ash_q).path("bots").size(), "another login's page: none of Wren's");

    db.tx(|c| Ok(c.update("UPDATE hosted_bots SET state = 'running', reason = '', state_at = now()", &[])?))
        .expect("the bot running");
    let running = next(&wren_q);
    assert_eq!("running", running.path("bots").at(0).path("state").as_string_or(""), "{running:?}");
    assert!(ash_q.recv_timeout(Duration::from_millis(500)).is_err(), "Ash's page hears nothing of Wren's bots");

    db.tx(|c| {
        Ok(c.update("UPDATE hosted_bots SET update_error = 'Your latest version of main.ts does not compile'", &[])?)
    })
    .expect("the bot's latest version found not to compile");
    let late = next(&wren_q);
    assert_eq!(
        "Your latest version of main.ts does not compile",
        late.path("bots").at(0).path("updateError").as_string_or(""),
        "{late:?}"
    );

    stop();
    db.tx(|c| Ok(c.update("UPDATE hosted_bots SET state = 'faulted', reason = 'x', state_at = now()", &[])?))
        .expect("the bot faulted");
    assert!(wren_q.recv_timeout(Duration::from_millis(500)).is_err(), "a page that stopped watching is sent nothing");
    owners.close();
    store.close();
    node.close();
    db.close();
}
