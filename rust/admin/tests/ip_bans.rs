//! `IpBansTest`: the IP bans and IP mutes as the staff pages read and change them (`IpBans`).

#[path = "../../backbone/tests/common/mod.rs"]
mod common;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use common::Postgres;
use fastrsc_admin::accounts::{self, Accounts, Error, RealmRules, Refusal};
use fastrsc_admin::ip_bans::{Held, IpBans, Lists, Sanctioned};
use fastrsc_admin::staff_actor::{StaffActor, test_actors};
use fastrsc_admin::users;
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
use fastrsc_server::social::staff_order::{Listed, StaffOrder};
use fastrsc_server::staff::staff_rules::{ADMIN, MOD, OWNER, SUPER_MOD};
use tokio_postgres::types::Type;

/// `AccountsTest.NOW`.
const NOW: i64 = 1_794_618_000_000;
const RADIUM: &str = "radium";
const KIMCHI: &str = "kimchi";

/// One Postgres and one JVM's worth of memory at a time: the tests run one after another.
static ALONE: Mutex<()> = Mutex::new(());

/// A world holding a character, and the store that claimed it: released, closed and unregistered at the end.
struct Online {
    node: Node,
    store: PgCharacterStore,
    row: i64,
}

struct Fixture {
    pg: Postgres,
    config: Config,
    deployment: Deployment,
    accounts: Arc<Accounts>,
    open: Vec<Online>,
    scratch: std::path::PathBuf,
}

impl Fixture {
    /// `up`: a fresh database, a deployment with both realms declared, its bus in the database (`Fixtures.pg`), and
    /// the accounts on the test's clock (`AccountsTest.accounts`).
    fn up(bin: &std::path::Path) -> Fixture {
        let pg = Postgres::start(bin);
        let server = Config::of(&pg.host(), "postgres", "postgres", None, "ip bans test");
        let config = database::scratch(&server, "ripbans").expect("a scratch database");
        let db = Database::open_with(config.clone(), &fastrsc_backbone::migrations::all(), &mut |_| {})
            .expect("the database opens");
        let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
        let deployment = Deployment::new(db, bus, Duration::from_secs(30), Duration::from_secs(600));
        deployment.define_realm(RADIUM).expect("radium");
        deployment.define_realm(KIMCHI).expect("kimchi");
        let scratch = std::env::temp_dir().join(format!("ip-bans-test-{}-{}", std::process::id(), pg.port.number));
        std::fs::create_dir_all(&scratch).expect("the scratch folder");
        let accounts = Accounts::new(
            deployment.clone(),
            vec![(RADIUM.to_string(), RealmRules::DEFAULT), (KIMCHI.to_string(), RealmRules::DEFAULT)],
            Box::new(|_| Err(accounts::Error::Thrown(Fault::illegal_state("no importer in this test")))),
            Arc::new(|_| None),
            scratch.clone(),
            Arc::new(|| NOW),
        );
        Fixture { pg, config, deployment, accounts, open: Vec::new(), scratch }
    }

    fn ips(&self) -> &IpBans {
        self.accounts.ip_bans()
    }

    fn connect(&self) -> Conn {
        let mut c =
            Conn::connect(&self.pg.target(&self.config.database, "ip bans test sql")).expect("the test's database");
        c.set_auto_commit(true).expect("auto-commit");
        c
    }

    fn exec(&self, sql: &str) {
        self.connect().update(sql, &[]).expect("the test's statement runs");
    }

    fn one(&self, sql: &str) -> i64 {
        get::long(&self.connect().query(sql, &[]).expect("the read")[0], 1).expect("a number")
    }

    fn staff(&self, name: &str, group: i32) -> StaffActor {
        self.accounts.create(name, "hunter22", "0.0.0.0").expect("the account");
        self.accounts.set_group(name, &group.to_string(), group == OWNER).expect("the group");
        let user = self.one(&format!("SELECT user_id FROM accounts WHERE username = '{name}'"));
        test_actors::signed_in(user, name, group, NOW)
    }

    /// `name` logged in on world `world`, its character's login IP `ip`.
    fn online(&mut self, world: i32, name: &str, ip: &str) {
        let node = self.deployment.register(world, &format!("World {world}"), RADIUM, false).expect("the world");
        let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store");
        let loaded = store.load(name).join().expect("the load").expect("the character");
        let row = store.claim(&loaded, false).join().expect("the claim").expect("claimed");
        self.open.push(Online { node, store, row: row.id });
        self.ip(name, ip, "10.9.9.9");
    }

    fn ip(&self, account: &str, login: &str, creation: &str) {
        self.exec(&format!(
            "UPDATE characters c SET last_ip = '{login}' FROM accounts a WHERE a.id = c.account_id AND a.username = '{account}'"
        ));
        self.exec(&format!("UPDATE accounts SET creation_ip = '{creation}' WHERE username = '{account}'"));
    }

    /// Each row's columns as `String.valueOf(getObject)` gives them, split by a space.
    fn query(&self, sql: &str) -> Vec<String> {
        let rows = self.connect().query(sql, &[]).expect("the query");
        rows.iter()
            .map(|r| {
                (1..=r.len())
                    .map(|i| {
                        let ty = r.columns()[i - 1].type_();
                        let v = if *ty == Type::INT2 || *ty == Type::INT4 || *ty == Type::INT8 {
                            get::opt_long(r, i).expect("a number").map(|v| v.to_string())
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

    /// The orders the bus holds: each IP sanction's kind, host, end, list change and version; each kick's account.
    fn orders(&self) -> Vec<String> {
        let rows = self
            .connect()
            .query("SELECT body FROM bus_messages WHERE kind = ? ORDER BY id", &[P::Int(wire::STAFF)])
            .expect("the bus");
        let mut out = Vec::new();
        for r in &rows {
            let body = get::bytes(r, 1).expect("a body").expect("a body");
            match wire::read_staff(&body).expect("a staff order").order {
                StaffOrder::IpSanctioned(i) => out.push(format!(
                    "{}{} {} {} v{} w{}",
                    if i.mute { "mute " } else { "ban " },
                    i.host,
                    i.until,
                    listed(i.list),
                    i.version,
                    i.world
                )),
                StaffOrder::AccountChanged(a) if a.kick && a.held_world != 0 => {
                    out.push(format!("kick {}", a.state.username))
                }
                _ => {}
            }
        }
        out
    }

    fn down(mut self) {
        for o in self.open.drain(..).rev() {
            o.store.release(o.row).join().expect("the release");
            o.store.close();
            o.node.close();
        }
        self.deployment.close();
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}

/// `Fixtures.defaults`: the authentic eighteen skills at their starting levels, hits 10 with 4,000 experience.
fn defaults() -> RealmDefaults {
    let level = (0..18).map(|i| if i == 3 { 10 } else { 1 }).collect();
    let xp = (0..18).map(|i| if i == 3 { 4000 } else { 0 }).collect();
    RealmDefaults { x: 216, y: 451, level, xp }
}

/// The Java enum's name.
fn listed(l: Listed) -> &'static str {
    match l {
        Listed::Added => "ADDED",
        Listed::Removed => "REMOVED",
        Listed::Untouched => "UNTOUCHED",
    }
}

fn refused<T: std::fmt::Debug>(kind: Refusal, r: Result<T, Error>) -> String {
    match r {
        Err(Error::Refused(r)) => {
            assert_eq!(kind, r.kind(), "{}", r.message());
            r.message().to_string()
        }
        other => panic!("refused as {kind:?} expected: {other:?}"),
    }
}

fn s(host: &str, until: i64, account: Option<&str>, shown: bool) -> Sanctioned {
    Sanctioned { host: host.to_string(), until, account: account.map(str::to_string), shown }
}

fn held(host: Option<&str>, until: i64) -> Held {
    Held { host: host.map(str::to_string), until }
}

fn texts(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn run(test: impl FnOnce(&mut Fixture)) {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(bin) = common::pg_bin() else { return };
    let mut f = Fixture::up(&bin);
    test(&mut f);
    f.down();
}

/// `::ipban`'s rules and effect: the capability (Super Moderator's), below Admin no lift, none for good and none past
/// a day; the host held until its end, the list kept for good changed by a ban for good and its lift, every world
/// told, a staff row each; the read shows those held.
#[test]
fn an_ip_ban_follows_the_commands_rules() {
    run(|f| {
        let m = f.staff("Heron", MOD);
        let smod = f.staff("Kestrel", SUPER_MOD);
        let admin = f.staff("Owl", ADMIN);
        let ips = f.ips();
        refused(Refusal::Forbidden, ips.set(&m, false, Some("10.1.1.1"), 60, Some("")));
        refused(Refusal::Forbidden, ips.lists(&m));
        assert_eq!(
            "You are not allowed to unban users.",
            refused(Refusal::Forbidden, ips.set(&smod, false, Some("10.1.1.1"), 0, Some("")))
        );
        assert_eq!(
            "You are not allowed to permanently mute users.",
            refused(Refusal::Forbidden, ips.set(&smod, true, Some("10.1.1.1"), -1, Some("")))
        );
        assert_eq!(
            "You are not allowed to ban for more than a day.",
            refused(Refusal::Forbidden, ips.set(&smod, false, Some("10.1.1.1"), 1441, Some("")))
        );
        refused(Refusal::Rules, ips.set(&smod, false, Some("127.0.0.1"), 60, Some("")));

        assert_eq!(
            s("10.1.1.1", NOW + 3_600_000, None, true),
            ips.set(&smod, false, Some("10.1.1.1"), 60, Some("spam")).expect("the ban")
        );
        assert_eq!(
            s("10.2.2.2", -1, None, true),
            ips.set(&admin, false, Some("10.2.2.2"), -1, Some("")).expect("the ban")
        );
        assert_eq!(
            s("10.4.4.4", NOW + 600_000, None, true),
            ips.set(&smod, true, Some("10.4.4.4"), 10, Some("")).expect("the mute")
        );
        assert_eq!(
            Lists {
                bans: vec![held(Some("10.1.1.1"), NOW + 3_600_000), held(Some("10.2.2.2"), -1)],
                mutes: vec![held(Some("10.4.4.4"), NOW + 600_000)],
            },
            ips.lists(&admin).expect("the lists")
        );
        assert_eq!(texts(&["10.2.2.2"]), f.query("SELECT host FROM ip_sanction_list WHERE kind = 'ban'"));
        assert_eq!(
            s("10.2.2.2", 0, None, true),
            ips.set(&admin, false, Some("10.2.2.2"), 0, Some("")).expect("the lift")
        );
        assert_eq!(Vec::<String>::new(), f.query("SELECT host FROM ip_sanction_list"));
        assert_eq!(
            vec![
                format!("ban 10.1.1.1 {} UNTOUCHED v1 w0", NOW + 3_600_000),
                "ban 10.2.2.2 -1 ADDED v2 w0".to_string(),
                format!("mute 10.4.4.4 {} UNTOUCHED v1 w0", NOW + 600_000),
                "ban 10.2.2.2 0 REMOVED v3 w0".to_string(),
            ],
            f.orders()
        );
        assert_eq!(
            texts(&[
                "ipban Kestrel 10.1.1.1 spam s-Kestrel",
                "ipban Owl 10.2.2.2 null s-Owl",
                "ipmute Kestrel 10.4.4.4 null s-Kestrel",
                "ipban Owl 10.2.2.2 null s-Owl",
            ]),
            f.query(
                "SELECT action, issuer, detail ->> 'ip', detail ->> 'reason', detail ->> 'session' FROM staff_actions WHERE action IN ('ipban', 'ipmute') ORDER BY id"
            )
        );

        // A host banned for a while and then for good is listed, so a reload holds it still:
        // a deliberate deviation (design §2, D-sanction-reach).
        ips.set(&admin, false, Some("10.1.1.1"), -1, Some("")).expect("the ban");
        assert_eq!(texts(&["10.1.1.1"]), f.query("SELECT host FROM ip_sanction_list"));
        assert_eq!(Some("ban 10.1.1.1 -1 ADDED v4 w0".to_string()), f.orders().pop());
    });
}

/// An account's name stands for its address: its login IP, or its creation IP where it never logged in; a
/// webclient-only one and no such account refused. A ban kicks the account where it plays; staff at or above the staff
/// member's rank, online, refused. A mute's lift lifts the mutes of the accounts last logged in from the host.
#[test]
fn an_accounts_name_stands_for_its_address() {
    run(|f| {
        let smod = f.staff("Kestrel", SUPER_MOD);
        let admin = f.staff("Owl", ADMIN);
        for name in ["Rex", "Wolf", "Far", "Boss"] {
            f.accounts.create(name, "hunter22", "0.0.0.0").expect("the account");
        }
        f.accounts.set_group("Boss", &SUPER_MOD.to_string(), false).expect("the group");
        f.online(1, "Rex", "10.2.2.2");
        f.online(2, "Boss", "10.5.5.5");
        f.ip("Wolf", "0.0.0.0", "10.3.3.3");
        f.ip("Far", "0.0.0.0", "127.0.0.1");
        let ips = f.ips();

        assert_eq!(
            s("10.2.2.2", NOW + 3_600_000, Some("Rex"), false),
            ips.set(&smod, false, Some("rex"), 60, Some("")).expect("the ban")
        );
        assert_eq!(
            vec![format!("ban 10.2.2.2 {} UNTOUCHED v1 w0", NOW + 3_600_000), "kick Rex".to_string()],
            f.orders()
        );
        assert_eq!(
            s("10.3.3.3", NOW + 3_600_000, Some("Wolf"), false),
            ips.set(&smod, true, Some("Wolf"), 60, Some("")).expect("the mute")
        );
        assert_eq!(
            "Far was a webclient-only player.",
            refused(Refusal::Rules, ips.set(&smod, false, Some("Far"), 60, Some("")))
        );
        assert_eq!(
            "No player found with the username Nobody.",
            refused(Refusal::NotFound, ips.set(&smod, false, Some("Nobody"), 60, Some("")))
        );
        assert_eq!(
            "You can not ban a staff member of equal or greater rank.",
            refused(Refusal::Forbidden, ips.set(&smod, false, Some("Boss"), 60, Some("")))
        );
        f.accounts.create("Kite", "hunter22", "0.0.0.0").expect("the account");
        f.accounts.set_group("Kite", &SUPER_MOD.to_string(), false).expect("the group");
        f.ip("Kite", "10.6.6.6", "10.6.6.6");
        assert_eq!(
            "You can not mute a staff member of equal or greater rank.",
            refused(Refusal::Forbidden, ips.set(&smod, true, Some("Kite"), 60, Some(""))),
            "offline too, on the stored rank"
        );
        assert_eq!(
            s("10.6.6.6", NOW + 3_600_000, Some("Kite"), true),
            ips.set(&admin, true, Some("Kite"), 60, Some("")).expect("the mute"),
            "an Admin sees the address"
        );

        f.accounts.mute("Rex", 60, false).expect("the mute");
        ips.set(&admin, true, Some("10.2.2.2"), 0, Some("")).expect("the lift");
        assert_eq!(
            texts(&["0"]),
            f.query("SELECT u.mute_until_ms FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Rex'")
        );
    });
}

/// Below Admin a host held past what they may give is not shortened, a lift being refused already: a Super Moderator
/// does not turn an Admin's IP ban for good into one of a minute, a deliberate deviation (design §2, D-sanction-reach).
/// A ban for good needs a fresh sign-in; a length past ten years is one for good.
#[test]
fn a_longer_ip_sanction_is_never_shortened_below_admin() {
    run(|f| {
        let smod = f.staff("Kestrel", SUPER_MOD);
        let admin = f.staff("Owl", ADMIN);
        let stale = test_actors::signed_in(admin.user_id(), "Owl", ADMIN, NOW - users::STEP_UP_MS - 1);
        let ips = f.ips();
        assert_eq!(
            "sign in again to do this",
            refused(Refusal::StepUp, ips.set(&stale, false, Some("10.1.1.1"), -1, Some("")))
        );
        assert_eq!(
            -1,
            ips.set(&stale, true, Some("10.1.1.1"), i64::MAX, Some("")).expect("the mute").until,
            "a mute for good needs none"
        );
        refused(Refusal::StepUp, ips.set(&stale, false, Some("10.1.1.1"), users::FOR_GOOD_PAST + 1, Some("")));
        ips.set(&admin, false, Some("10.1.1.1"), -1, Some("")).expect("the ban");
        assert_eq!(
            "IP 10.1.1.1 has a longer ban in force.",
            refused(Refusal::InForce, ips.set(&smod, false, Some("10.1.1.1"), 1, Some("")))
        );
        assert_eq!(
            "IP 10.1.1.1 has a longer mute in force.",
            refused(Refusal::InForce, ips.set(&smod, true, Some("10.1.1.1"), 1, Some("")))
        );
        ips.set(&admin, false, Some("10.2.2.2"), 3000, Some("")).expect("the ban");
        refused(Refusal::InForce, ips.set(&smod, false, Some("10.2.2.2"), 1440, Some("")));
        ips.set(&admin, false, Some("10.2.2.2"), 600, Some("")).expect("the ban");
        assert_eq!(
            NOW + 60 * 60_000,
            ips.set(&smod, false, Some("10.2.2.2"), 60, Some("")).expect("the ban").until,
            "one they could give, shortened as ::ipban lets it"
        );
        assert_eq!(NOW + 60_000, ips.set(&admin, false, Some("10.2.2.2"), 1, Some("")).expect("the ban").until);
        assert_eq!(
            texts(&["-1 -1"]),
            f.query(
                "SELECT (SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = 'ban' AND host = '10.1.1.1'), (SELECT coalesce(expires_ms, -1) FROM ip_sanctions WHERE kind = 'mute' AND host = '10.1.1.1')"
            )
        );
    });
}

/// The hosts held are addresses: listed to those who see addresses, and to others each with its end alone, so a host
/// found by an account's name stays hidden.
#[test]
fn the_hosts_held_are_listed_to_those_who_see_addresses() {
    run(|f| {
        let smod = f.staff("Kestrel", SUPER_MOD);
        let admin = f.staff("Owl", ADMIN);
        let ips = f.ips();
        ips.set(&smod, true, Some("10.1.1.1"), 1, Some("")).expect("the mute");
        assert_eq!(Lists { bans: vec![], mutes: vec![held(None, NOW + 60_000)] }, ips.lists(&smod).expect("the lists"));
        assert_eq!(
            Lists { bans: vec![], mutes: vec![held(Some("10.1.1.1"), NOW + 60_000)] },
            ips.lists(&admin).expect("the lists")
        );
    });
}

/// A host is held by its key: an IPv6 address by its /56, in whatever form it is typed, and a mute's lift lifts the
/// mutes of the accounts last logged in from any /64 of it, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
/// An address that names no host is never held; under public_clients_only nor is one not public, as on the worlds, a
/// deliberate deviation (design §2, D-related-addresses).
#[test]
fn a_host_is_held_by_its_key_and_only_an_address_that_relates() {
    run(|f| {
        let admin = f.staff("Owl", ADMIN);
        let ips = f.ips();
        let host = |t: &str| ips.set(&admin, false, Some(t), 60, Some("")).expect("the ban").host;
        assert_eq!(
            s("2a01:4f8:1:2a00:0:0:0:0", NOW + 3_600_000, None, true),
            ips.set(&admin, false, Some("2a01:4f8:1:2a17::99"), 60, Some("")).expect("the ban")
        );
        assert_eq!(texts(&["2a01:4f8:1:2a00:0:0:0:0"]), f.query("SELECT host FROM ip_sanctions WHERE kind = 'ban'"));
        assert_eq!("2a01:4f8:1:2a00:0:0:0:0", host("2a01:04f8:0001:2a42::/64"), "a /64, as the website wrote one");
        assert_eq!("2a01:4f8:1:2a00:0:0:0:0", host("2a01:4f8:1:2a00::/56"));
        assert_eq!("2a01:4f8:1:2a00:0:0:0:0", host("[2a01:4f8:1:2a00::1]:443"));
        assert_eq!(
            "An IPv6 ban holds the /56 an address is in: 2a01:4f8:1::/48 names a wider range, or no prefix.",
            refused(Refusal::Rules, ips.set(&admin, false, Some("2a01:4f8:1::/48"), 60, Some("")))
        );
        assert_eq!(
            "An IPv4 ban holds one address: 10.0.0.0/24 names a range.",
            refused(Refusal::Rules, ips.set(&admin, false, Some("10.0.0.0/24"), 60, Some("")))
        );
        assert_eq!(
            "2a01:zz::1 is not an IP address or a username.",
            refused(Refusal::Rules, ips.set(&admin, false, Some("2a01:zz::1"), 60, Some("")))
        );
        assert_eq!(
            "0.0.0.0 is never IP banned: it names no host",
            refused(Refusal::Rules, ips.set(&admin, false, Some("0.0.0.0"), 60, Some("")))
        );
        refused(Refusal::Rules, ips.set(&admin, true, Some("::"), 60, Some("")));

        f.accounts.create("Rex", "hunter22", "0.0.0.0").expect("the account");
        f.online(1, "Rex", "2a01:4f8:1:2aff:0:0:0:0");
        let ips = f.ips();
        f.accounts.mute("Rex", 60, false).expect("the mute");
        ips.set(&admin, true, Some("2a01:4f8:1:2a00::"), 0, Some("")).expect("the lift");
        assert_eq!(
            texts(&["0"]),
            f.query("SELECT u.mute_until_ms FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.username = 'Rex'"),
            "another /64 of the /56"
        );

        assert_eq!(
            "10.1.1.1",
            ips.set(&admin, false, Some("10.1.1.1"), 60, Some("")).expect("the ban").host,
            "upstream's: any address but 127.0.0.1"
        );
        f.accounts.public_clients_only();
        assert_eq!(
            "10.1.1.2 is never IP banned: not a public address",
            refused(Refusal::Rules, ips.set(&admin, false, Some("10.1.1.2"), 60, Some("")))
        );
        f.ip("Rex", "10.7.7.7", "0.0.0.0");
        assert_eq!(
            "Rex was a webclient-only player.",
            refused(Refusal::Rules, ips.set(&admin, false, Some("Rex"), 60, Some(""))),
            "an account seen at no public address"
        );
        assert_eq!("5.6.7.9", ips.set(&admin, false, Some("5.6.7.9"), 60, Some("")).expect("the ban").host);
    });
}
