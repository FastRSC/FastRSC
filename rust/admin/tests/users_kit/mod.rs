//! The users tests' deployment (`Fixtures.pg`), accounts (`AccountsTest.accounts`), website sign-in (`SignIns`) and
//! reads of the store and the bus, on a Postgres of the test's own.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::common::Postgres;
use fastrsc_admin::accounts::{self, Accounts, Clock, Error, MapPolicy, MapSession, RealmRules, Refusal};
use fastrsc_admin::users::{Proved, Users};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_backbone::store::pg_character_store::{PgCharacterStore, RealmDefaults};
use fastrsc_backbone::world_node::Node;
use fastrsc_server::fault::Fault;
use fastrsc_server::persist::CharacterStore;
use fastrsc_server::social::staff_order::StaffOrder;
use tokio_postgres::types::Type;

/// `AccountsTest.NOW`.
pub const NOW: i64 = 1_794_618_000_000;
pub const RADIUM: &str = "radium";
pub const KIMCHI: &str = "kimchi";

/// One Postgres and one deployment at a time: the tests run one after another.
pub static ALONE: Mutex<()> = Mutex::new(());

/// A world, its store, and the character it claimed: released, closed and unregistered at the end.
struct Held {
    node: Node,
    store: Arc<PgCharacterStore>,
    row: Option<i64>,
}

pub struct Kit {
    pg: Postgres,
    pub config: Config,
    pub deployment: Deployment,
    pub accounts: Arc<Accounts>,
    held: Vec<Held>,
    scratch: PathBuf,
}

impl Kit {
    /// A fresh database, a deployment with both realms declared, its bus in the database (`Fixtures.pg`), and the
    /// accounts on `clock` (`AccountsTest.accounts`).
    pub fn up(bin: &Path, name: &str, clock: Clock) -> Kit {
        let pg = Postgres::start(bin);
        let server = Config::of(&pg.host(), "postgres", "postgres", None, name);
        let config = database::scratch(&server, "rusers").expect("a scratch database");
        let db = Database::open_with(config.clone(), &fastrsc_backbone::migrations::all(), &mut |_| {})
            .expect("the database opens");
        let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
        let deployment = Deployment::new(db, bus, Duration::from_secs(30), Duration::from_secs(600));
        deployment.define_realm(RADIUM).expect("radium");
        deployment.define_realm(KIMCHI).expect("kimchi");
        let scratch = std::env::temp_dir().join(format!("users-test-{}-{}", std::process::id(), pg.port.number));
        std::fs::create_dir_all(&scratch).expect("the scratch folder");
        let accounts = accounts_of(&deployment, &scratch, clock);
        Kit { pg, config, deployment, accounts, held: Vec::new(), scratch }
    }

    /// Another accounts on the deployment, on `clock`: another process's, or this one's restarted.
    pub fn accounts_at(&self, clock: Clock) -> Arc<Accounts> {
        accounts_of(&self.deployment, &self.scratch, clock)
    }

    pub fn users(&self) -> &Users {
        self.accounts.users()
    }

    pub fn connect(&self) -> Conn {
        let mut c = Conn::connect(&self.pg.target(&self.config.database, "users test sql")).expect("a connection");
        c.set_auto_commit(true).expect("auto-commit");
        c
    }

    pub fn exec(&self, sql: &str) {
        self.connect().update(sql, &[]).expect("the test's statement runs");
    }

    pub fn one(&self, sql: &str) -> i64 {
        get::long(&self.connect().query(sql, &[]).expect("the read")[0], 1).expect("a number")
    }

    pub fn text(&self, sql: &str) -> String {
        get::string(&self.connect().query(sql, &[]).expect("the read")[0], 1).expect("a text")
    }

    /// Each row's columns as `String.valueOf(getObject)` gives them, split by a space.
    pub fn query(&self, sql: &str) -> Vec<String> {
        let rows = self.connect().query(sql, &[]).expect("the query");
        rows.iter()
            .map(|r| {
                (1..=r.len())
                    .map(|i| {
                        let ty = r.columns()[i - 1].type_();
                        let v = if *ty == Type::INT2 || *ty == Type::INT4 || *ty == Type::INT8 {
                            get::opt_long(r, i).expect("a number").map(|v| v.to_string())
                        } else if *ty == Type::BOOL {
                            get::opt_bool(r, i).expect("a boolean").map(|v| v.to_string())
                        } else {
                            get::opt_string(r, i).expect("a text")
                        };
                        v.unwrap_or_else(|| "null".to_string())
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    }

    pub fn user_of(&self, account: &str) -> i64 {
        self.one(&format!("SELECT user_id FROM accounts WHERE username = '{account}'"))
    }

    pub fn handle(&self, user: i64) -> String {
        self.text(&format!("SELECT handle FROM users WHERE id = {user}"))
    }

    /// `name` logged in on world `world`: its session's epoch.
    pub fn online(&mut self, world: i32, name: &str) -> i64 {
        let store = self.world(world, &format!("World {world}"));
        let loaded = store.load(name).join().expect("the load").expect("the character");
        let row = store.claim(&loaded, false).join().expect("the claim").expect("claimed");
        self.held.last_mut().expect("the world").row = Some(row.id);
        self.one(&format!(
            "SELECT s.epoch FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = '{name}'"
        ))
    }

    /// A world registered and its store, holding nothing yet: closed at the end.
    pub fn world(&mut self, world: i32, name: &str) -> Arc<PgCharacterStore> {
        let node = self.deployment.register(world, name, RADIUM, false).expect("the world");
        let store = Arc::new(PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store"));
        self.held.push(Held { node, store: store.clone(), row: None });
        store
    }

    /// The store of the world the last [`Kit::online`] logged in on.
    pub fn store(&self) -> Arc<PgCharacterStore> {
        self.held.last().expect("a world").store.clone()
    }

    /// `line` told to the other characters of `account`'s user by the store of the world the last [`Kit::online`]
    /// logged in on, the bus flushed.
    pub fn tell(&self, account: &str, line: &str) {
        let held = self.held.last().expect("a world");
        held.store.tell_other_characters(account, vec![line.to_string()]).join().expect("the lines");
        held.node.endpoint.flush().join().expect("the flush");
    }

    /// The lines the bus holds for players by name (`StaffOrder::Told`): the player and its lines.
    pub fn told(&self) -> Vec<String> {
        self.orders()
            .into_iter()
            .filter_map(|o| match o {
                StaffOrder::Told(t) => Some(format!("{} [{}]", t.username, t.lines.join(", "))),
                _ => None,
            })
            .collect()
    }

    /// The staff orders the bus holds.
    pub fn orders(&self) -> Vec<StaffOrder> {
        let rows = self
            .connect()
            .query("SELECT body FROM bus_messages WHERE kind = ? ORDER BY id", &[P::Int(wire::STAFF)])
            .expect("the bus");
        rows.iter()
            .map(|r| {
                wire::read_staff(&get::bytes(r, 1).expect("a body").expect("a body")).expect("a staff order").order
            })
            .collect()
    }

    /// The account changes the bus holds: the account, its ban, the kick's world and epoch, and the lines its player
    /// is told.
    pub fn changes(&self) -> Vec<String> {
        self.orders()
            .into_iter()
            .filter_map(|o| match o {
                StaffOrder::AccountChanged(a) => Some(format!(
                    "{} ban {} kick {} to {} [{}]",
                    a.state.username,
                    a.state.banned,
                    if a.kick { format!("{}@{}", a.held_world, a.held_epoch) } else { "0@0".to_string() },
                    a.held_world,
                    a.lines.join(", ")
                )),
                _ => None,
            })
            .collect()
    }

    /// The user's mute named as upstream's cache key `key`: its value and the type upstream's cache holds it as (3 a
    /// Long, 2 a Boolean), or none.
    pub fn key(&self, account: &str, key: &str) -> String {
        let column = match key {
            "mute_expires" => "u.mute_until_ms",
            "global_mute" => "u.global_mute_until_ms",
            "shadow_mute" => "u.shadow_mute",
            other => panic!("{other}"),
        };
        let v = self.query(&format!(
            "SELECT {column}, {} FROM accounts a JOIN users u ON u.id = a.user_id WHERE {column} IS NOT NULL AND a.username = '{account}'",
            if key == "shadow_mute" { 2 } else { 3 }
        ));
        v.into_iter().next().unwrap_or_else(|| "none".to_string())
    }

    /// `account`'s character's login and creation IPs set.
    pub fn ips(&self, account: &str, login: &str, creation: &str) {
        self.exec(&format!(
            "UPDATE characters c SET last_ip = '{login}' FROM accounts a WHERE a.id = c.account_id AND a.username = '{account}'"
        ));
        self.exec(&format!("UPDATE accounts SET creation_ip = '{creation}' WHERE username = '{account}'"));
    }

    pub fn down(mut self) {
        for h in self.held.drain(..).rev() {
            if let Some(row) = h.row {
                h.store.release(row).join().expect("the release");
            }
            h.store.close();
            h.node.close();
        }
        self.deployment.close();
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}

/// `AccountsTest.accounts`: both realms under upstream's default rules; no export is imported in these tests.
fn accounts_of(deployment: &Deployment, scratch: &Path, clock: Clock) -> Arc<Accounts> {
    Accounts::new(
        deployment.clone(),
        vec![(RADIUM.to_string(), RealmRules::DEFAULT), (KIMCHI.to_string(), RealmRules::DEFAULT)],
        Box::new(|_| Err(accounts::Error::Thrown(Fault::illegal_state("no importer in this test")))),
        Arc::new(|_| None),
        scratch.to_path_buf(),
        clock,
    )
}

/// `Fixtures.defaults`: the authentic eighteen skills at their starting levels, hits 10 with 4,000 experience.
pub fn defaults() -> RealmDefaults {
    let level = (0..18).map(|i| if i == 3 { 10 } else { 1 }).collect();
    let xp = (0..18).map(|i| if i == 3 { 4000 } else { 0 }).collect();
    RealmDefaults { x: 216, y: 451, level, xp }
}

/// The wall clock, epoch milliseconds.
pub fn wall() -> Clock {
    Arc::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64))
}

/// `refused(kind, e)`: the refusal's message, its kind asserted.
pub fn refused<T: std::fmt::Debug>(kind: Refusal, r: Result<T, Error>) -> String {
    match r {
        Err(Error::Refused(r)) => {
            assert_eq!(kind, r.kind(), "{}", r.message());
            r.message().to_string()
        }
        other => panic!("refused as {kind:?} expected: {other:?}"),
    }
}

/// `SignIns.of`: a website session of an account's user, started as the website's sign-in starts one: the user's
/// Discord login proved, linked by the operator first when the user has none (its subject `account-<name>`), its
/// display name the account's, which the session is then shown by.
pub fn sign_in(accounts: &Accounts, account: &str, peer: &str, user_agent: &str, policy: &MapPolicy) -> MapSession {
    let users = accounts.users();
    let user = users
        .resolve(Some(&format!("account:{account}")))
        .expect("the resolve")
        .unwrap_or_else(|| panic!("no account {account}"));
    let found = users.user(user).expect("the user").logins.into_iter().find(|l| l.provider == "discord");
    let subject = match found {
        Some(l) => l.subject,
        None => {
            let subject = format!("account-{}", fastrsc_java::string::to_lower_case(account));
            users.link(None, user, Some("discord"), Some(&subject), false).expect("the link");
            subject
        }
    };
    let signed = users
        .sign_in_making(&Proved::of("discord", &subject, account, account, ""), false)
        .expect("the sign-in")
        .expect("a user");
    accounts.user_login(signed.user, signed.login, Some(peer), Some(user_agent), policy).expect("the session")
}

/// A test run alone, on a kit made for it on `clock`, taken down after.
pub fn run(name: &str, clock: Clock, test: impl FnOnce(&mut Kit)) {
    let _alone = ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(bin) = super::common::pg_bin() else { return };
    let mut k = Kit::up(&bin, name, clock);
    test(&mut k);
    k.down();
}
