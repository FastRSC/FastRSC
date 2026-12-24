//! AccountsTest: the operator's account changes on a deployment's database, as the command line and the admin API
//! make them.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
#[path = "../../backbone/tests/fixtures/mod.rs"]
mod fixtures;

use fastrsc_admin::accounts::{Accounts, Error, GroupChange, Mute, NameCheck, RealmRules, Refusal, Rename, Session};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::store::pg_character_store::{PgCharacterStore, RealmDefaults};
use fastrsc_backbone::world_node::Node;
use fastrsc_server::fault::Fault;
use fastrsc_server::login::passwords;
use fastrsc_server::persist::character_store::{CharacterStore, UserFlags};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::social::staff_order::StaffOrder;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

pub const NOW: i64 = 1_794_618_000_000;

/// The test's deployment and accounts on a fresh database, with a directory of its own (`@TempDir`).
struct Test {
    fresh: fixtures::Fresh,
    deployment: Deployment,
    accounts: Arc<Accounts>,
    dir: PathBuf,
    _alone: std::sync::MutexGuard<'static, ()>,
}

impl Drop for Test {
    fn drop(&mut self) {
        self.deployment.close();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `AccountsTest.accounts`: both realms under upstream's rules, on `clock`. The importer is never reached here: the
/// export test makes its own.
fn accounts_on(d: &Deployment, scratch: PathBuf, clock: Arc<AtomicI64>) -> Arc<Accounts> {
    Accounts::new(
        d.clone(),
        vec![(fixtures::RADIUM.to_string(), RealmRules::DEFAULT), (fixtures::KIMCHI.to_string(), RealmRules::DEFAULT)],
        Box::new(|_| Err(Error::Thrown(Fault::illegal_state("no importer in this test")))),
        Arc::new(|_| None),
        scratch,
        Arc::new(move || clock.load(Ordering::SeqCst)),
    )
}

fn up() -> Option<Test> {
    let alone = fixtures::alone();
    let pg = fixtures::server()?;
    let fresh = fixtures::fresh(&pg);
    let deployment = fixtures::pg(fresh.open("accounts test"), Mode::Stepped);
    let dir =
        std::env::temp_dir().join(format!("fastrsc-accounts-test-{}-{}", std::process::id(), fresh.config.database));
    std::fs::create_dir_all(&dir).expect("the test's directory");
    let accounts = accounts_on(&deployment, dir.clone(), Arc::new(AtomicI64::new(NOW)));
    Some(Test { fresh, deployment, accounts, dir, _alone: alone })
}

fn defaults() -> RealmDefaults {
    let level = (0..18).map(|i| if i == 3 { 10 } else { 1 }).collect();
    let xp = (0..18).map(|i| if i == 3 { 4000 } else { 0 }).collect();
    RealmDefaults { x: 216, y: 451, level, xp }
}

fn refusal<T: std::fmt::Debug>(r: Result<T, Error>) -> Refusal {
    match r {
        Err(Error::Refused(r)) => r.kind(),
        other => panic!("not refused: {other:?}"),
    }
}

fn why<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
    match r {
        Err(Error::Refused(r)) => r.message().to_string(),
        other => panic!("not refused: {other:?}"),
    }
}

/// A world of the realm, and the account logged in on it: its session held, its character made.
struct Online {
    node: Node,
    store: PgCharacterStore,
    id: i64,
    group_id: i32,
}

impl Drop for Online {
    fn drop(&mut self) {
        self.store.release(self.id).join().expect("released");
        self.store.close();
        self.node.close();
    }
}

impl Test {
    /// Each row of `sql` as its columns' text joined by a space, `null` for SQL's null (`String.valueOf` of JDBC's
    /// objects: a boolean `true` or `false`, jsonb as its text).
    fn query(&self, sql: &str) -> Vec<String> {
        let wrapped = format!(
            "SELECT (SELECT string_agg(coalesce(e.value, 'null'), ' ' ORDER BY e.o) FROM json_each_text(row_to_json(q)) WITH ORDINALITY AS e (key, value, o)) FROM ({sql}) q"
        );
        let db = self.deployment.db();
        db.tx(|c| {
            let mut out = Vec::new();
            for r in c.query(&wrapped, &[])? {
                out.push(fastrsc_backbone::sql::get::opt_string(&r, 1)?.unwrap_or_default());
            }
            Ok(out)
        })
        .unwrap_or_else(|e| panic!("{sql}: {e:?}"))
    }

    fn bodies(&self, kind: i32) -> Vec<(i32, i32, Vec<u8>)> {
        let db = self.deployment.db();
        db.tx(|c| {
            let mut out = Vec::new();
            for r in c.query(
                &format!("SELECT from_world, to_world, body FROM bus_messages WHERE kind = {kind} ORDER BY id"),
                &[],
            )? {
                out.push((
                    fastrsc_backbone::sql::get::int(&r, 1)?,
                    fastrsc_backbone::sql::get::int(&r, 2)?,
                    fastrsc_backbone::sql::get::bytes(&r, 3)?.unwrap_or_default(),
                ));
            }
            Ok(out)
        })
        .expect("the bus read")
    }

    /// The account messages the bus holds, as every running world reads them.
    fn announced(&self) -> Vec<String> {
        self.bodies(wire::ACCOUNT)
            .into_iter()
            .map(|(from, to, body)| {
                let a = wire::read_account(&body).expect("an account message");
                format!("{from}>{to} {}/{}/{}/{}", a.realm, a.username, a.former_name, a.group_id)
            })
            .collect()
    }

    /// The account changes the bus holds, as every running world reads them: sender and addressee, the account's
    /// name, former name, rank, version and ban after the change, the name it had before a rename, and the kick's
    /// world and epoch.
    fn changes(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (from, to, body) in self.bodies(wire::STAFF) {
            let o = wire::read_staff(&body).expect("a staff message");
            let StaffOrder::AccountChanged(a) = &o.order else { continue };
            let st = &a.state;
            out.push(format!(
                "{from}>{to} {}/{}/{}/{}/v{}/ban {}/was {}/kick {}",
                o.realm,
                st.username,
                st.former_name,
                st.rank,
                st.version,
                st.banned,
                a.previous_name.as_deref().unwrap_or("null"),
                if a.kick { format!("{}@{}", a.held_world, a.held_epoch) } else { "0@0".to_string() }
            ));
        }
        out
    }

    /// The renames the bus holds parked with the world holding the player: sender and addressee, the names, the holder.
    fn parked(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (from, to, body) in self.bodies(wire::STAFF) {
            if let StaffOrder::RenameParked(p) = wire::read_staff(&body).expect("a staff message").order {
                out.push(format!(
                    "{from}>{to} {}>{} type {} at {}@{}: {} lines",
                    p.rename.old_name,
                    p.rename.new_name,
                    p.rename.change_type,
                    p.held_world,
                    p.held_epoch,
                    p.lines.len()
                ));
            }
        }
        out
    }

    fn store(&self, world: i32, name: &str) -> (Node, PgCharacterStore) {
        let node = self.deployment.register(world, name, fixtures::RADIUM, false).expect("the world");
        node.set_log(Arc::new(|_| {}));
        let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store");
        (node, store)
    }

    fn online(&self, world: i32, name: &str) -> Online {
        let (node, store) = self.store(world, &format!("World {world}"));
        let loaded = store.load(name).join().expect("loaded").expect("the character");
        let row = store.claim(&loaded, false).join().expect("claimed").expect("the claim");
        Online { node, store, id: row.id, group_id: row.group_id }
    }

    fn one(&self, sql: &str) -> i64 {
        self.query(sql).first().unwrap_or_else(|| panic!("no row: {sql}")).parse().expect("a number")
    }
}

/// An account is made as a registration makes one: the name by the rules in every realm and free, the password hashed
/// as a login checks it, the session free, every running world told; with no realm's world booted yet it has no
/// character, and the first world's boot makes it there, never logged in.
#[test]
fn an_account_is_made_that_a_login_takes() {
    let Some(t) = up() else { return };
    let a = t.accounts.create("Iron Lynx", "hunter22", "10.1.2.3").expect("made");
    assert_eq!("Iron Lynx", a.username);
    assert_eq!(NOW / 1000, a.created_at);
    assert_eq!("10.1.2.3", a.creation_ip);
    assert!(a.characters.is_empty());
    assert!(a.sessions.is_empty());
    assert_eq!(
        vec![format!("{} 10", username_to_hash("Iron Lynx"))],
        t.query("SELECT username_hash, u.rank FROM accounts a JOIN users u ON u.id = a.user_id")
    );
    assert_eq!(
        vec!["0"],
        t.query("SELECT count(*) FROM game_sessions"),
        "a session is a character's, made at its first claim"
    );
    assert_eq!(vec!["0>0 /Iron Lynx//10"], t.announced());

    {
        let (node, store) = t.store(1, "One");
        let login = store.login_data("iron lynx").join().expect("read").expect("the login");
        assert!(login.password.starts_with("$2y$10$"), "{}", login.password);
        assert!(passwords::check("hunter22", &login.salt, &login.password).expect("checked"));
        assert!(!passwords::check("hunter23", &login.salt, &login.password).expect("checked"));
        let first = store.load("Iron Lynx").join().expect("loaded").expect("the character");
        assert_eq!(0, first.last_login, "a first login opens the appearance screen");
        assert!(store.claim(&first, false).join().expect("claimed").is_some());
        store.close();
        node.close();
    }

    assert_eq!(Refusal::Taken, refusal(t.accounts.create("IRON LYNX", "hunter22", "0.0.0.0")));
    assert_eq!("Mod Bob is not allowed", why(t.accounts.create("Mod Bob", "hunter22", "0.0.0.0")));
    assert_eq!("Global is not allowed", why(t.accounts.create("Global", "hunter22", "0.0.0.0")));
    assert_eq!("a name is two to twelve characters", why(t.accounts.create("x", "hunter22", "0.0.0.0")));
    assert_eq!(
        "a name holds letters, digits and single spaces, with none at either end",
        why(t.accounts.create("a_b", "hunter22", "0.0.0.0"))
    );
    assert_eq!("a password is 4 to 20 characters", why(t.accounts.create("Fine Name", "abc", "0.0.0.0")));
    assert_eq!("a password is 4 to 20 characters", why(t.accounts.create("Fine Name", &"a".repeat(21), "0.0.0.0")));
    assert_eq!("a password has no space at either end", why(t.accounts.create("Fine Name", " abcd", "0.0.0.0")));
    assert_eq!(
        NameCheck { name: "Fine Name".to_string(), available: true, reason: None },
        t.accounts.name_check("Fine Name").expect("checked")
    );
    assert_eq!(
        NameCheck { name: "iron lynx".to_string(), available: false, reason: Some("iron lynx is taken".to_string()) },
        t.accounts.name_check("iron lynx").expect("checked")
    );
    assert_eq!(
        NameCheck { name: "Admin".to_string(), available: false, reason: Some("Admin is not allowed".to_string()) },
        t.accounts.name_check("Admin").expect("checked")
    );
}

/// A name only an Admin gives is refused to a create and a name check unless the operator says it gives it, whatever
/// its case; told so, the account is made and a login takes it.
/// A deliberate deviation (design §2, D-admin-only-names).
#[test]
fn a_name_only_an_admin_gives_is_made_only_when_the_operator_says_so() {
    let Some(t) = up() else { return };
    let tail = " is given only by an Admin or the operator: --admin-only (adminOnly in the admin API)";
    for name in ["shar", "Shar", "SHAR", "sHaR"] {
        assert_eq!(format!("{name}{tail}"), why(t.accounts.create(name, "hunter22", "0.0.0.0")));
        assert_eq!(
            NameCheck { name: name.to_string(), available: false, reason: Some(format!("{name}{tail}")) },
            t.accounts.name_check(name).expect("checked")
        );
    }
    assert!(t.query("SELECT username FROM accounts").is_empty());
    assert_eq!(
        NameCheck { name: "Shar".to_string(), available: true, reason: None },
        t.accounts.name_check_given("Shar", true).expect("checked")
    );
    assert_eq!(
        NameCheck { name: "Sharp".to_string(), available: true, reason: None },
        t.accounts.name_check("Sharp").expect("checked")
    );
    assert_eq!("Mod Bob is not allowed", why(t.accounts.create_given("Mod Bob", "hunter22", "0.0.0.0", true)));

    let a = t.accounts.create_given("Shar", "hunter22", "10.1.2.3", true).expect("made");
    assert_eq!("Shar", a.username);
    {
        let (node, store) = t.store(1, "One");
        let login = store.login_data("shar").join().expect("read").expect("the login");
        assert!(passwords::check("hunter22", &login.salt, &login.password).expect("checked"));
        let first = store.load("Shar").join().expect("loaded").expect("the character");
        assert!(store.claim(&first, false).join().expect("claimed").is_some());
        store.release(first.id).join().expect("released");
        store.close();
        node.close();
    }
    assert_eq!(Refusal::Taken, refusal(t.accounts.create_given("SHAR", "hunter22", "0.0.0.0", true)));
}

/// A rename to a name only an Admin gives is refused unless the operator says it gives it, whatever its case.
/// A deliberate deviation (design §2, D-admin-only-names).
#[test]
fn a_rename_to_a_name_only_an_admin_gives_is_made_only_when_the_operator_says_so() {
    let Some(t) = up() else { return };
    let tail = " is given only by an Admin or the operator: --admin-only (adminOnly in the admin API)";
    t.accounts.create("Bob", "hunter22", "0.0.0.0").expect("made");
    for name in ["shar", "Shar", "SHAR"] {
        assert_eq!(format!("{name}{tail}"), why(t.accounts.rename("Bob", name, false, Some(""), "operator")));
        assert_eq!(format!("{name}{tail}"), why(t.accounts.rename("Bob", name, true, Some(""), "a moderator")));
    }
    assert_eq!(vec!["Bob"], t.query("SELECT username FROM accounts"));
    assert_eq!(
        rename("Bob", "Shar", 0, "Bob", false),
        t.accounts.rename_given("Bob", "Shar", false, Some(""), "operator", true).expect("renamed")
    );
    assert_eq!(vec!["Shar Bob"], t.query("SELECT username, former_name FROM accounts"));
}

fn rename(from: &str, to: &str, change_type: i32, former_name: &str, at_logout: bool) -> Rename {
    Rename { from: from.to_string(), to: to.to_string(), change_type, former_name: former_name.to_string(), at_logout }
}

fn group_change(username: &str, before: i32, after: i32) -> GroupChange {
    GroupChange { username: username.to_string(), before, after }
}

/// A password and a rename of an account a world holds the session of are made, not refused: the password at once,
/// as only a login reads it and no world writes it back; the rename parked with the holder, which runs it after the
/// player's final save and tells it upstream's online lines (Moderator.java:603-618). The group and a mute are the
/// account's, made whoever is online, the world holding the player told. The held session's epoch stays, so its
/// world's saves go on; a rename of a free session moves it on, so a login that read the character first reads it
/// again.
#[test]
fn a_password_and_a_rename_of_an_online_account_are_made_where_it_is_held() {
    let Some(t) = up() else { return };
    t.accounts.create("Bob", "hunter22", "0.0.0.0").expect("made");
    {
        let _online = t.online(1, "Bob");
        let held = t.one("SELECT epoch FROM game_sessions");
        t.accounts.set_password("Bob", "newpass1").expect("set");
        assert_eq!(
            rename("Bob", "Robert", 0, "Bob", true),
            t.accounts.rename("Bob", "Robert", false, Some(""), "operator").expect("renamed")
        );
        assert_eq!(vec![format!("0>-1 Bob>Robert type 0 at 1@{held}: 2 lines")], t.parked());
        assert_eq!(vec!["Bob"], t.query("SELECT username FROM accounts"), "renamed only once the holder has saved");
        assert_eq!(group_change("Bob", 10, 3), t.accounts.set_group("bob", "3", false).expect("set"));
        assert_eq!(
            Mute { until: NOW + 3_600_000, global_only: false },
            t.accounts.mute("Bob", 60, false).expect("muted")
        );
        assert_eq!(vec![held.to_string()], t.query("SELECT epoch FROM game_sessions"));
        assert_eq!(
            vec![
                "0>-1 /Bob//10/v1/ban 0/was null/kick 0@0",
                "0>-1 /Bob//3/v2/ban 0/was null/kick 0@0",
                "0>-1 /Bob//3/v3/ban 0/was null/kick 0@0"
            ],
            t.changes()
        );
        let seen = t.accounts.lookup("BOB").expect("looked up");
        assert_eq!(vec![Session { world: 1, world_name: "World 1".to_string(), live: true }], seen.sessions);
        assert_eq!(3, seen.group);
        assert_eq!(NOW + 3_600_000, seen.mute_expires);
    }
    {
        let (node, store) = t.store(2, "Two");
        let login = store.login_data("Bob").join().expect("read").expect("the login");
        assert!(passwords::check("newpass1", &login.salt, &login.password).expect("checked"));
        store.close();
        node.close();
    }
    let epoch = t.one("SELECT epoch FROM game_sessions");
    assert_eq!(
        rename("Bob", "Robert", 0, "Bob", false),
        t.accounts.rename("Bob", "Robert", false, Some(""), "operator").expect("renamed")
    );
    assert_eq!(vec![(epoch + 1).to_string()], t.query("SELECT epoch FROM game_sessions"));
    assert_eq!("no account is named Nobody", why(t.accounts.set_password("Nobody", "newpass1")));
    assert_eq!(Refusal::NotFound, refusal(t.accounts.lookup("Nobody")));
}

/// A login that read the character before a change goes on with the change: the claim takes the account's state as
/// it stands then.
#[test]
fn a_login_that_read_before_a_change_claims_the_changed_character() {
    let Some(t) = up() else { return };
    t.accounts.create("Bob", "hunter22", "0.0.0.0").expect("made");
    {
        let first = t.online(1, "Bob");
        assert_eq!(10, first.group_id);
    }
    let (node, store) = t.store(2, "Two");
    let read = store.load_for_login("Bob", None).join().expect("read").expect("the login").row;
    let g = t.accounts.set_group("Bob", "3", false).expect("set");
    let claimed = store.claim(&read, false).join().expect("claimed").expect("the claim");
    assert_eq!(g.after, claimed.group_id);
    store.release(claimed.id).join().expect("released");

    let read = store.load_for_login("Bob", None).join().expect("read").expect("the login").row;
    assert!(read.user_flags.mute_expires.is_none());
    t.accounts.mute("Bob", 60, false).expect("muted");
    let claimed = store.claim(&read, false).join().expect("claimed").expect("the claim");
    assert!(claimed.user_flags.mute_expires.is_some(), "{:?}", claimed.user_flags);
    store.release(claimed.id).join().expect("released");
    store.close();
    node.close();
}

/// A rename of an account whose session a world with a stale heartbeat holds is refused: that world may never run it.
#[test]
fn a_rename_held_by_a_stale_world_is_refused() {
    let Some(t) = up() else { return };
    t.accounts.create("Stale", "hunter22", "0.0.0.0").expect("made");
    let _online = t.online(3, "Stale");
    t.fresh.exec("UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 3");
    assert_eq!(
        "Stale's session is still held by world 3 (World 3), whose heartbeat is stale or which is down: try again once the deployment frees it (expiry_seconds)",
        why(t.accounts.rename("Stale", "Stalwart", false, Some(""), "operator"))
    );
}

/// A ban of an account online is made, and the worlds are told with it to log the player out where its session is
/// held (GameDatabase.java:467-469); the held session's epoch stays, so its world's saves go on. A lift is made too and
/// kicks no one, nor does a ban of an account offline; every world is told each change.
#[test]
fn a_ban_of_an_online_account_is_made_and_its_world_told_to_log_it_out() {
    let Some(t) = up() else { return };
    t.accounts.create("Bob", "hunter22", "0.0.0.0").expect("made");
    t.accounts.create("Carol", "hunter22", "0.0.0.0").expect("made");
    t.accounts.ban("Carol", -1, Some("operator")).expect("banned");
    let epoch;
    {
        let _online = t.online(1, "Bob");
        epoch = t.one("SELECT epoch FROM game_sessions WHERE world = 1");
        t.accounts.ban("Bob", -1, Some("operator")).expect("banned");
        t.accounts.ban("Bob", 60, Some("operator")).expect("banned");
        assert_eq!(1, t.accounts.unban("Bob").expect("lifted"));
        assert_eq!(vec![epoch.to_string()], t.query("SELECT epoch FROM game_sessions WHERE world = 1"));
    }
    assert_eq!(
        vec!["Bob 0", "Carol -1"],
        t.query(
            "SELECT a.username, u.banned_until_ms FROM accounts a JOIN users u ON u.id = a.user_id ORDER BY a.username"
        )
    );
    assert_eq!(
        vec![
            "0>-1 /Carol//10/v1/ban -1/was null/kick 0@0".to_string(),
            format!("0>-1 /Bob//10/v1/ban -1/was null/kick 1@{epoch}"),
            format!("0>-1 /Bob//10/v2/ban {}/was null/kick 1@{epoch}", NOW + 3_600_000),
            "0>-1 /Bob//10/v3/ban 0/was null/kick 0@0".to_string()
        ],
        t.changes()
    );
}

/// `::setgroup`'s limits with the operator as the Owner: a group by id or name among upstream's, none made an Owner
/// and no Owner changed without saying so; the account's rank, in every realm, with or without a character, the
/// running worlds told and the staff log written.
#[test]
fn a_group_follows_setgroups_limits() {
    let Some(t) = up() else { return };
    let a = &t.accounts;
    a.create("Bob", "hunter22", "0.0.0.0").expect("made");
    assert_eq!(group_change("Bob", 10, 8), a.set_group("bob", "player moderator", false).expect("set"));
    drop(t.online(1, "Bob"));
    assert_eq!(group_change("Bob", 8, 1), a.set_group("Bob", "1", false).expect("set"));
    assert!(why(a.set_group("Bob", "0", false)).starts_with("no one is made an Owner without --owner"));
    assert!(why(a.set_group("Bob", "Owner", false)).starts_with("no one is made an Owner"));
    assert_eq!(group_change("Bob", 1, 0), a.set_group("Bob", "0", true).expect("set"));
    assert!(why(a.set_group("Bob", "10", false)).starts_with("Bob is an Owner: their group changes only with --owner"));
    assert_eq!(group_change("Bob", 0, 10), a.set_group("Bob", "10", true).expect("set"));
    assert!(why(a.set_group("Bob", "4", false)).starts_with("Invalid group_id or group_name: 4"));
    assert_eq!(Refusal::NotFound, refusal(a.set_group("Nobody", "1", false)));
    assert_eq!(vec!["10 4"], t.query("SELECT u.rank, a.version FROM accounts a JOIN users u ON u.id = a.user_id"));
    assert_eq!(vec!["0>0 /Bob//10"], t.announced());
    assert_eq!(
        vec![
            "0>-1 /Bob//8/v1/ban 0/was null/kick 0@0",
            "0>-1 /Bob//1/v2/ban 0/was null/kick 0@0",
            "0>-1 /Bob//0/v3/ban 0/was null/kick 0@0",
            "0>-1 /Bob//10/v4/ban 0/was null/kick 0@0"
        ],
        t.changes()
    );
    assert_eq!(
        vec![
            "0 setgroup operator 1 {\"rank\": 8, \"from_rank\": 10}",
            "0 setgroup operator 2 {\"rank\": 1, \"from_rank\": 8}",
            "0 setgroup operator 3 {\"rank\": 0, \"from_rank\": 1}",
            "0 setgroup operator 4 {\"rank\": 10, \"from_rank\": 0}"
        ],
        t.query("SELECT world, action, issuer, version, detail::text FROM staff_actions ORDER BY id")
    );
    let (node, store) = t.store(2, "Two");
    a.set_group("Bob", "3", false).expect("set");
    assert_eq!(3, store.load("Bob").join().expect("loaded").expect("the character").group_id);
    store.close();
    node.close();
}

/// A ban is the account's, in every realm, as a login reads it, each replacing the one before; unban lifts it. The
/// staff log keeps who made each.
#[test]
fn bans_are_read_by_a_login() {
    let Some(t) = up() else { return };
    let a = &t.accounts;
    a.create("Bob", "hunter22", "0.0.0.0").expect("made");
    let for_good = a.ban("Bob", -1, Some("operator")).expect("banned");
    assert_eq!(-1, for_good.until);
    assert_eq!(Refusal::Rules, refusal(a.ban("Bob", 0, Some("operator"))));
    assert_eq!(Refusal::NotFound, refusal(a.ban("Nobody", 5, Some("operator"))));
    {
        let (node, store) = t.store(1, "One");
        let banned = |s: &PgCharacterStore| s.login_data("Bob").join().expect("read").expect("the login").banned;
        assert_eq!(-1, banned(&store));
        let hour = a.ban("Bob", 60, Some("website")).expect("banned");
        assert_eq!(NOW + 3_600_000, hour.until);
        assert_eq!(NOW + 3_600_000, banned(&store));
        assert_eq!(1, a.unban("Bob").expect("lifted"));
        assert_eq!(0, banned(&store));
        store.close();
        node.close();
    }
    assert_eq!(0, a.unban("Bob").expect("lifted"), "it holds none");
    assert_eq!(vec!["0"], t.query("SELECT u.banned_until_ms FROM accounts a JOIN users u ON u.id = a.user_id"));
    // jsonb keeps an object's keys shorter first.
    assert_eq!(
        vec![
            "ban operator {\"kick_world\": 0, \"banned_until_ms\": -1}".to_string(),
            format!("ban website {{\"kick_world\": 0, \"banned_until_ms\": {}}}", NOW + 3_600_000),
            "unban operator {\"banned_until_ms\": 0}".to_string(),
            "unban operator {\"banned_until_ms\": 0}".to_string()
        ],
        t.query("SELECT action, issuer, detail::text FROM staff_actions ORDER BY id")
    );
}

/// An offline mute: both of the user's mutes, in every realm, or global chat's alone; 0 lifts it. A load of its
/// character takes them.
#[test]
fn a_mute_is_the_users() {
    let Some(t) = up() else { return };
    let a = &t.accounts;
    let mute_keys =
        || t.query("SELECT u.mute_until_ms, u.global_mute_until_ms FROM accounts a JOIN users u ON u.id = a.user_id");
    a.create("Bob", "hunter22", "0.0.0.0").expect("made");
    assert_eq!(Mute { until: NOW + 600_000, global_only: false }, a.mute("Bob", 10, false).expect("muted"));
    assert_eq!(vec![format!("{} {}", NOW + 600_000, NOW + 600_000)], mute_keys());
    drop(t.online(1, "Bob"));
    a.mute("Bob", -1, true).expect("muted");
    assert_eq!(vec![format!("{} -1", NOW + 600_000)], mute_keys());
    a.mute("Bob", 0, false).expect("lifted");
    assert_eq!(vec!["0 0"], mute_keys());
    assert_eq!(Refusal::NotFound, refusal(a.mute("Nobody", 10, false)));
    assert_eq!(Refusal::Rules, refusal(a.mute("Bob", -2, false)));
    let (node, store) = t.store(2, "Two");
    let row = store.load("Bob").join().expect("loaded").expect("the character");
    assert_eq!(
        UserFlags { mute_expires: Some(0), global_mute: Some(0), shadow_mute: None, map_hidden: false },
        row.user_flags
    );
    store.close();
    node.close();
}

/// `::rename` of an offline account: the account, its friends entries and ignores elsewhere, its former names; the
/// former name a voluntary change leaves, an inappropriate one keeping the earlier; refused for a reserved or held
/// name and for a clan member. A lister online is no bar: its world follows in memory, and its session's epoch stays,
/// so its saves go on, while a free lister's moves on.
#[test]
fn a_rename_moves_the_name_everywhere_it_is_listed() {
    let Some(t) = up() else { return };
    let a = &t.accounts;
    a.create("Bob", "hunter22", "0.0.0.0").expect("made");
    a.create("Alice", "hunter22", "0.0.0.0").expect("made");
    a.create("Carol", "hunter22", "0.0.0.0").expect("made");
    let bob = username_to_hash("Bob");
    t.fresh.exec(&format!(
        "INSERT INTO account_friends (account_id, ord, hash, name, former_name) SELECT id, 0, {bob}, 'Bob', '' FROM accounts WHERE username = 'Alice'"
    ));
    t.fresh.exec(&format!(
        "INSERT INTO account_ignores (account_id, hash, nth, ord, former_hash) SELECT id, {bob}, 0, 0, 0 FROM accounts WHERE username = 'Carol'"
    ));
    assert_eq!("Mod Bob is not allowed", why(a.rename("Bob", "Mod Bob", false, Some(""), "operator")));
    assert_eq!("The name \"carol\" is already in use.", why(a.rename("Bob", "carol", false, Some(""), "operator")));
    let robert = username_to_hash("Robert");
    let epochs = "SELECT s.epoch, coalesce((SELECT max(epoch) FROM game_sessions t JOIN accounts j ON j.id = t.account_id WHERE j.username = 'Carol'), 0) FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.username = 'Alice'";
    {
        let _online = t.online(1, "Alice");
        let first = t.query(epochs);
        let before: Vec<&str> = first[0].split(' ').collect();
        assert_eq!(
            rename("Bob", "Robert", 0, "Bob", false),
            a.rename("Bob", "Robert", false, Some("asked"), "operator").expect("renamed")
        );
        assert_eq!(vec![format!("{} {}", before[0], before[1].parse::<i64>().expect("a number") + 1)], t.query(epochs));
    }
    assert_eq!(
        vec![format!("{robert} Robert Bob")],
        t.query("SELECT f.hash, f.name, f.former_name FROM account_friends f")
    );
    assert_eq!(vec![format!("{robert} {bob}")], t.query("SELECT hash, former_hash FROM account_ignores"));
    assert_eq!(
        vec![format!("Robert Bob {robert}")],
        t.query("SELECT username, former_name, username_hash FROM accounts WHERE username = 'Robert'")
    );
    assert_eq!(
        vec![format!("Bob 0 {} operator asked", NOW / 1000)],
        t.query("SELECT former_name, change_type, changed_ws, changed_by, reason FROM account_former_names")
    );
    assert_eq!(
        rename("Robert", "ROBERT", 2, "Bob", false),
        a.rename("robert", "ROBERT", false, Some(""), "operator").expect("renamed")
    );
    assert_eq!(
        rename("ROBERT", "Rob", 1, "Bob", false),
        a.rename("ROBERT", "Rob", true, Some("offensive"), "operator").expect("renamed")
    );
    assert_eq!(vec!["Rob Bob"], t.query("SELECT name, former_name FROM account_friends"));
    assert_eq!(
        vec!["Bob 0", "Robert 2", "ROBERT 1"],
        t.query("SELECT former_name, change_type FROM account_former_names ORDER BY ord")
    );
    assert_eq!(
        NameCheck { name: "Bob".to_string(), available: true, reason: None },
        a.name_check("Bob").expect("checked")
    );
    assert_eq!("0>-1 /Rob/Bob/10/v3/ban 0/was ROBERT/kick 0@0", t.changes().last().expect("a change"));

    t.fresh.exec(
        "INSERT INTO clans (id, name, tag, leader, kick_setting, invite_setting, allow_search_join, version) VALUES (1, 'Knights', 'KN', 'Carol', 1, 1, 2, 1)",
    );
    t.fresh.exec(
        "INSERT INTO clan_members (clan_id, ord, account_id, username, rank) SELECT 1, 0, id, username, 1 FROM accounts WHERE username = 'Carol'",
    );
    assert_eq!(
        "Carol is in the clan Knights, which every clan world holds by name: they leave it before a rename",
        why(a.rename("Carol", "Caroline", false, Some(""), "operator"))
    );
}

/// A lookup reads the account, its group, ban and mutes, its characters, former names and imports.
#[test]
fn a_lookup_shows_the_account() {
    let Some(t) = up() else { return };
    let a = &t.accounts;
    a.create("Bob", "hunter22", "1.2.3.4").expect("made");
    drop(t.online(1, "Bob"));
    a.set_group("Bob", "3", false).expect("set");
    a.mute("Bob", -1, true).expect("muted");
    a.ban("Bob", 30, Some("website")).expect("banned");
    a.rename("Bob", "Robert", false, Some(""), "operator").expect("renamed");
    let found = a.lookup("robert").expect("looked up");
    assert_eq!("Robert", found.username);
    assert_eq!("Bob", found.former_name);
    assert_eq!(NOW / 1000, found.created_at);
    assert_eq!("1.2.3.4", found.creation_ip);
    assert!(found.sessions.is_empty());
    assert_eq!(3, found.group);
    assert_eq!("Moderator", found.group_name);
    assert_eq!(0, found.mute_expires);
    assert_eq!(-1, found.global_mute);
    assert_eq!(NOW + 1_800_000, found.banned_until);
    assert_eq!(1, found.characters.len());
    let c = &found.characters[0];
    assert_eq!(fixtures::RADIUM, c.realm);
    assert_eq!(vec![c.id.to_string()], t.query("SELECT id FROM characters"));
    assert_eq!("Bob", found.former_names[0].name);
    assert!(found.imports.is_empty());
}
