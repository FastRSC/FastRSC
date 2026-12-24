//! The packet filter's own rules, the Java server's unit tests of `PacketFilter` (`PacketFilterBoundsTest`,
//! `PacketFilterFilesTest`, `PacketFilterSharedTest`, `PacketTimesTest`, `LoginReadRateTest`).

use fastrsc_java::random::{Lcg, Random};
use fastrsc_server::net::disk_lists::DiskLists;
use fastrsc_server::net::packet_filter::{self, Held, Holds, PacketFilter, Shared, Times, World};
use fastrsc_server::persist::Completion;
use fastrsc_server::social::staff_order::{IpSanctioned, IpSanctionsCleared, IpSanctionsReloaded, Listed, StaffOrder};
use fastrsc_world::config::{ConfSettings, ConfigParser, ServerConfig};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("packet-filter-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn config(root: &Path, overrides: &[(&str, &str)]) -> Arc<ServerConfig> {
    let keys: BTreeMap<String, String> = overrides.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    Arc::new(ConfigParser::parse(&ConfSettings::empty().r#override(&keys), root, "test").expect("the conf"))
}

/// One clock for game and wall time, and the lines logged.
struct Clock {
    now: Cell<i64>,
    lines: RefCell<Vec<String>>,
    config: Arc<ServerConfig>,
    max_per_second: Cell<Option<i32>>,
}

impl Clock {
    fn new(config: Arc<ServerConfig>, now: i64) -> Clock {
        Clock { now: Cell::new(now), lines: RefCell::new(Vec::new()), config, max_per_second: Cell::new(None) }
    }

    fn add(&self, ms: i64) {
        self.now.set(self.now.get() + ms);
    }

    fn logged(&self, line: &str) -> bool {
        self.lines.borrow().iter().any(|l| l == line)
    }
}

impl World for Clock {
    fn game_time(&self) -> i64 {
        self.now.get()
    }
    fn wall_time(&self) -> i64 {
        self.now.get()
    }
    fn line(&self, s: &str) {
        self.lines.borrow_mut().push(s.to_string());
    }
    fn max_connections_per_ip(&self) -> i32 {
        self.config.game.max_connections_per_ip
    }
    fn max_connections_per_second(&self) -> i32 {
        self.max_per_second.get().unwrap_or(self.config.game.max_connections_per_second)
    }
}

/// `PacketFilterBoundsTest.connection`'s host.
fn host_of(ordinal: u32) -> String {
    format!("10.1.{}.{}", ordinal >> 8 & 0xFF, ordinal & 0xFF)
}

fn on_disk(name: &str, now: i64) -> (PathBuf, Clock, PacketFilter) {
    let root = scratch(name);
    let config = config(&root, &[]);
    let w = Clock::new(config.clone(), now);
    let mut f = PacketFilter::new(config);
    f.load(&w, Box::new(DiskLists::new(root.clone())));
    (root, w, f)
}

fn read(root: &Path, name: &str) -> String {
    std::fs::read_to_string(root.join(name)).expect("the file")
}

fn map(h: &Holds) -> BTreeMap<String, i64> {
    h.iter().map(|(k, v)| (k.clone(), *v)).collect()
}

fn of(entries: &[(&str, i64)]) -> BTreeMap<String, i64> {
    entries.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

// ---- PacketFilterBoundsTest: what the filter holds per connection and per host stays bounded by what is open and
// recent: a connection's packet times go with it, and the hosts whose attempts aged out are forgotten, with every
// limit answering as before.

/// A config request's connection, closed: its packet time is not kept, a deliberate deviation (design §2, U9).
#[test]
fn a_closed_connections_packet_times_go_with_it() {
    let (_root, w, mut f) = on_disk("bounds-closed", 1_000_000);
    for i in 0..1000 {
        let host = host_of(i);
        assert!(f.admit(&w, i, &host));
        assert!(f.should_allow_packet(&w, i, &host, false));
        f.remove_connection(i, &host);
    }
    assert_eq!(0, f.connections_held());
}

#[test]
fn hosts_whose_attempts_aged_out_are_forgotten_and_the_limits_answer_as_before() {
    let (_root, w, mut f) = on_disk("bounds-aged", 1_000_000);
    for i in 0..1000 {
        let host = host_of(i);
        f.admit(&w, i, &host);
        f.should_allow_login(&w, &host, true);
        f.remove_connection(i, &host);
    }
    f.add_password_attempt(&w, "10.2.0.1");
    f.add_logged_in_player("10.2.0.2", 7);
    f.remove_logged_in_player("10.2.0.2", 7);
    assert_eq!(1002, f.hosts_held());
    f.sweep(&w);
    assert_eq!(1002 - 1, f.hosts_held(), "within the second every attempt is held; the empty logged-in set is not");
    w.add(1000);
    f.sweep(&w);
    assert_eq!(1, f.hosts_held(), "the password guess is held for five minutes");
    assert_eq!(1, f.password_attempts(&w, "10.2.0.1"));
    w.add(5 * 60 * 1000);
    f.sweep(&w);
    assert_eq!(0, f.hosts_held());
    assert_eq!(0, f.connections_per_second(&w, "10.1.0.1"));
    assert_eq!(0, f.password_attempts(&w, "10.2.0.1"));
    assert_eq!(0, f.players_count("10.2.0.2"));
    assert!(f.should_allow_login(&w, "10.1.0.1", true));
    assert!(!f.is_host_ip_banned(&w, "10.1.0.1"));
}

// ---- PacketTimesTest

/// A connection's packet times against a deque of boxed times, the old ones dropped at each count.
#[test]
fn the_times_count_as_the_deque_does() {
    for seed in 0..20 {
        let mut r = Lcg::new(seed);
        let mut times = Times::default();
        let mut deque: VecDeque<i64> = VecDeque::new();
        let mut now: i64 = 1_000_000;
        for step in 0..20_000 {
            // Mostly a tick's packets at one time; on every fourth seed now and then a packet timed before the last,
            // for the unordered path.
            if r.next_int_bound(8) == 0 {
                now += if r.next_int_bound(5) == 0 { 2_000 } else { 640 };
            }
            let t =
                if seed % 4 == 0 && r.next_int_bound(50) == 0 { now - i64::from(r.next_int_bound(1_500)) } else { now };
            for _ in 0..r.next_int_bound(6) {
                times.add(t);
                deque.push_back(t);
            }
            let window = if r.next_boolean() { 1_000 } else { 300_000 };
            deque.retain(|x| now - x < window);
            assert_eq!(deque.len() as i32, times.recent(now, window), "seed {seed}, step {step}");
        }
    }
}

// ---- LoginReadRateTest

/// A host's login reads in a second, held to `login_reads_per_second` or twice `max_logins_per_second`: a
/// deliberate deviation (design §2, D-login-read-rate).
#[test]
fn a_hosts_reads_past_the_rate_are_refused_its_network_counted_once() {
    let root = scratch("read-rate");
    let config = config(&root, &[]);
    let w = Clock::new(config.clone(), 0);
    let mut f = PacketFilter::new(config.clone());
    f.login_reads_per_second = 1;
    let limit = 1.max(2 * config.game.max_logins_per_second);
    for i in 0..limit {
        assert!(f.login_read_allowed(&w, &format!("2001:db8:1:2:0:0:0:{i}")));
    }
    assert!(!f.login_read_allowed(&w, "2001:db8:1:2:ffff:0:0:1"), "the /64's reads are one host's");
    assert!(f.login_read_allowed(&w, "2001:db8:1:3:0:0:0:1"), "another /64");
    assert!(f.login_read_allowed(&w, "127.0.0.1"), "never 127.0.0.1");
    w.add(1_000);
    assert!(f.login_read_allowed(&w, "2001:db8:1:2:0:0:0:1"), "a second later");
    assert_eq!("10.1.2.3", packet_filter::network("10.1.2.3"));
}

// ---- PacketFilterFilesTest: the packet filter's two files (RSCPacketFilter.java:89-343): made when missing,
// rewritten by bans and mutes for good.

#[test]
fn missing_files_are_made_and_nothing_is_read() {
    let (root, w, _f) = on_disk("files-missing", 1_000_000);
    assert_eq!("", read(&root, "ipbans.txt"));
    assert_eq!("", read(&root, "ipmutes.txt"));
    assert!(w.lines.borrow()[0].starts_with("Created new IP bans file at "), "{:?}", w.lines.borrow());
}

fn with_file(name: &str, file: &str, content: &str) -> (PathBuf, Clock, PacketFilter) {
    let root = scratch(name);
    std::fs::write(root.join(file), content).expect("the file is written");
    let config = config(&root, &[]);
    let w = Clock::new(config.clone(), 1_000_000);
    let mut f = PacketFilter::new(config);
    f.load(&w, Box::new(DiskLists::new(root.clone())));
    (root, w, f)
}

#[test]
fn a_ban_for_good_is_appended_and_a_lift_takes_it_out() {
    let (root, w, mut f) = with_file("files-append", "ipbans.txt", "10.0.0.1\n");
    assert!(f.is_host_ip_banned(&w, "10.0.0.1"));
    f.ip_ban_host(&w, "10.0.0.2", -1, "by ipban command");
    assert_eq!("10.0.0.1\n10.0.0.2\n", read(&root, "ipbans.txt"));
    assert!(f.is_host_ip_banned(&w, "10.0.0.2"));
    f.ip_ban_host(&w, "10.0.0.1", 0, "by ipban command");
    assert_eq!("10.0.0.2\n", read(&root, "ipbans.txt"));
    assert!(!f.is_host_ip_banned(&w, "10.0.0.1"));
    assert!(!root.join("ipbans.temp").exists());
}

#[test]
fn a_ban_for_good_of_a_host_banned_for_a_while_is_appended_so_a_reload_holds_it() {
    let (root, w, mut f) = on_disk("files-for-good", 1_000_000);
    f.ip_ban_host(&w, "10.0.0.3", w.now.get() + 60_000, "packets per second limit");
    assert!(f.is_host_ip_banned(&w, "10.0.0.3"));
    // A ban for good of a host banned for a while is appended unless the file has it:
    // a deliberate deviation (design §2, D-sanction-reach).
    f.ip_ban_host(&w, "10.0.0.3", -1, "by ipban command");
    assert_eq!("10.0.0.3\n", read(&root, "ipbans.txt"));
    f.ip_ban_host(&w, "10.0.0.3", w.now.get() + 60_000, "by ipban command");
    f.ip_ban_host(&w, "10.0.0.3", -1, "by ipban command");
    assert_eq!("10.0.0.3\n", read(&root, "ipbans.txt"), "once");
    w.add(120_000);
    f.ip_ban_host(&w, "10.0.0.7", w.now.get() + 60_000, "by ipban command");
    f.reload_ip_bans(&w);
    assert!(f.is_host_ip_banned(&w, "10.0.0.3"), "held for good once the file is read again");
    // A timed ban holds through the reload to its end: a deliberate deviation (design §2, D-sanction-reach).
    assert!(f.is_host_ip_banned(&w, "10.0.0.7"));
    f.ip_mute_host(&w, "10.0.0.7", w.now.get() + 60_000, "by ipmute command");
    f.reload_ip_mutes(&w);
    assert!(f.is_host_ip_muted(&w, "10.0.0.7"));
    // A host the operator takes off the file is lifted at the reload.
    std::fs::write(root.join("ipbans.txt"), "").expect("the file is written");
    f.reload_ip_bans(&w);
    assert!(!f.is_host_ip_banned(&w, "10.0.0.3"));
}

#[test]
fn loopback_is_never_banned_or_muted_but_a_listed_one_is() {
    let (root, w, mut f) = with_file("files-loopback", "ipmutes.txt", "127.0.0.1\n");
    f.ip_ban_host(&w, "127.0.0.1", -1, "by ipban command");
    f.ip_mute_host(&w, "127.0.0.1", -1, "by ipmute command");
    assert!(!f.is_host_ip_banned(&w, "127.0.0.1"));
    assert!(f.is_host_ip_muted(&w, "127.0.0.1"), "a line of the file is read as it stands");
    assert_eq!("127.0.0.1\n", read(&root, "ipmutes.txt"));
    assert!(
        w.logged("Won't IP ban Afman 127.0.0.1, would have been banned permanently for by ipban command"),
        "{:?}",
        w.lines.borrow()
    );
}

#[test]
fn mutes_follow_the_same_rules() {
    let (root, w, mut f) = on_disk("files-mutes", 1_000_000);
    f.ip_mute_host(&w, "10.0.0.4", -1, "by ipmute command");
    f.ip_mute_host(&w, "10.0.0.5", w.now.get() + 1000, "by ipmute command");
    assert_eq!("10.0.0.4\n", read(&root, "ipmutes.txt"));
    assert_eq!(Some(-1), f.ip_mutes().get("10.0.0.4"));
    assert!(f.is_host_ip_muted(&w, "10.0.0.5"));
    w.add(1001);
    assert!(!f.is_host_ip_muted(&w, "10.0.0.5"));
    f.ip_mute_host(&w, "10.0.0.4", 0, "by ipmute command");
    assert_eq!("", read(&root, "ipmutes.txt"));
    assert!(!f.is_host_ip_muted(&w, "10.0.0.4"));
    f.add_admin_host("10.0.0.6");
    f.ip_mute_host(&w, "10.0.0.6", -1, "by ipmute command");
    assert!(!f.is_host_ip_muted(&w, "10.0.0.6"));
}

/// Under public_clients_only no address that is not public is IP banned or muted, as 127.0.0.1 never is: only an
/// operator-local account's session has one. A public one is, and a lift of a ban held from before still goes
/// through. A deliberate deviation (design §2, D-public-clients).
#[test]
fn under_public_clients_only_no_address_but_a_public_one_is_ip_sanctioned() {
    let (root, w, mut f) = with_file("files-public", "ipbans.txt", "10.0.0.1\n");
    f.public_only = true;
    for host in ["10.0.0.9", "192.168.1.5", "0:0:0:0:0:0:0:1", "fd00:0:0:0:0:0:0:0"] {
        f.ip_ban_host(&w, host, -1, "by ipban command");
        f.ip_mute_host(&w, host, w.now.get() + 60_000, "by ipmute command");
        assert!(!f.is_host_ip_banned(&w, host), "{host}");
        assert!(!f.is_host_ip_muted(&w, host), "{host}");
    }
    assert!(
        w.logged("Won't IP ban 10.0.0.9, not a public address (public_clients_only), for by ipban command"),
        "{:?}",
        w.lines.borrow()
    );
    assert_eq!("10.0.0.1\n", read(&root, "ipbans.txt"));
    f.ip_ban_host(&w, "10.0.0.1", 0, "by ipban command");
    assert!(!f.is_host_ip_banned(&w, "10.0.0.1"), "a lift goes through");
    f.ip_ban_host(&w, "5.6.7.8", -1, "by ipban command");
    assert!(f.is_host_ip_banned(&w, "5.6.7.8"));
    f.public_only = false;
    f.ip_ban_host(&w, "10.0.0.9", -1, "by ipban command");
    assert!(f.is_host_ip_banned(&w, "10.0.0.9"), "upstream's: any host but 127.0.0.1");
}

/// A ban or mute of an IPv6 address holds its /56, whatever form it is given in, so a holder's other /64s are held
/// with it; the file keeps the key, and a line in any form is read as its key. A deliberate deviation (design §2, D-ipv6-sanction-prefix).
/// And an address that names no host, or does not read, is never held: a deliberate deviation (design §2, D-related-addresses).
#[test]
fn an_ipv6_hold_covers_its_56_and_an_address_naming_no_host_is_never_held() {
    let (root, w, mut f) = with_file("files-v6", "ipmutes.txt", "2001:0db8:0001:0203::/64\n");
    f.ip_ban_host(&w, "2a01:4f8:1:2a00::17", -1, "by ipban command");
    assert_eq!("2a01:4f8:1:2a00:0:0:0:0\n", read(&root, "ipbans.txt"));
    for host in ["2a01:4f8:1:2a00:0:0:0:0", "2a01:4f8:1:2aff:0:0:0:0", "[2a01:4f8:1:2a17::1]:43594"] {
        assert!(f.is_host_ip_banned(&w, host), "{host}");
    }
    assert!(!f.is_host_ip_banned(&w, "2a01:4f8:1:2b00:0:0:0:0"), "the next /56");
    assert!(f.ip_bans().contains_key("2a01:4f8:1:2a42::9"), "a typed form finds the hold, as ::viewipban looks it up");
    assert!(f.is_host_ip_muted(&w, "2001:db8:1:2ff:0:0:0:0"), "a line read as its key");
    assert_eq!(Some(-1), f.ip_mute_of("2001:db8:1:200:0:0:0:0"));
    f.ip_ban_host(&w, "2a01:4f8:1:2a99::", 0, "by ipban command");
    assert!(!f.is_host_ip_banned(&w, "2a01:4f8:1:2a00:0:0:0:0"), "a lift of any of its /64s lifts it");
    assert_eq!("", read(&root, "ipbans.txt"));
    for host in ["0.0.0.0", "0:0:0:0:0:0:0:0", "not an address"] {
        f.ip_ban_host(&w, host, -1, "by ipban command");
        assert!(!f.is_host_ip_banned(&w, host), "{host}");
    }
    assert!(
        w.logged("Won't IP ban 0.0.0.0, an address that names no host, for by ipban command"),
        "{:?}",
        w.lines.borrow()
    );
    assert_eq!("", read(&root, "ipbans.txt"));
    f.ip_ban_host(&w, "10.1.2.3:43594", w.now.get() + 1000, "by ipban command");
    assert!(f.is_host_ip_banned(&w, "10.1.2.3"), "an IPv4 address with a port is held as the address");
}

// ---- PacketFilterSharedTest: the packet filter of a deployment's world: what every world holds, as the store has
// it, in the two files' place, the store's list under upstream's tests of when a ban for good is written and a lift
// taken out (RSCPacketFilter.java:212, :228), and every ban and mute, a staff command's or the filter's own over a
// limit, handed on to the other worlds with its end, which each holds as it is.
// A deliberate deviation (design §2, D-ip-sanctions-shared).

type Sent = Rc<RefCell<Vec<StaffOrder>>>;
type Store = Rc<RefCell<BTreeMap<String, i64>>>;

struct Deployment {
    sent: Sent,
    store: Store,
}

impl Shared for Deployment {
    fn changed(&mut self, o: IpSanctioned) -> Completion<()> {
        self.sent.borrow_mut().push(StaffOrder::IpSanctioned(o));
        Completion::done(())
    }

    fn told(&mut self, o: StaffOrder) -> Completion<()> {
        self.sent.borrow_mut().push(o);
        Completion::done(())
    }

    fn stored(&mut self, mute: bool, host: &str, then: Box<dyn FnOnce(i64) + Send>) {
        let key = format!("{} {host}", if mute { "mute" } else { "ban" });
        then(self.store.borrow().get(&key).copied().unwrap_or(0));
    }
}

/// A world: its filter, its game clock, and what it hands the deployment.
struct SharedWorld {
    w: Clock,
    sent: Sent,
    /// The store's holds, by kind and host ("ban 10.0.0.1"), which no world has been told of.
    store: Store,
    filter: PacketFilter,
}

/// The store's answer for hosts banned for good and listed.
fn for_good(hosts: &[&str]) -> Held {
    Held {
        held: hosts.iter().map(|h| (h.to_string(), -1)).collect(),
        list: hosts.iter().map(|h| h.to_string()).collect(),
        version: 0,
    }
}

fn held(held: &[(&str, i64)], list: &[&str], version: i64) -> Held {
    Held {
        held: held.iter().map(|(h, u)| (h.to_string(), *u)).collect(),
        list: list.iter().map(|h| h.to_string()).collect(),
        version,
    }
}

impl SharedWorld {
    fn new(config: Arc<ServerConfig>, now: i64, bans: Held, mutes: Held) -> SharedWorld {
        let w = Clock::new(config.clone(), now);
        let sent: Sent = Rc::default();
        let store: Store = Rc::default();
        let mut filter = PacketFilter::new(config);
        filter.load_shared(&w, bans, mutes, Box::new(Deployment { sent: sent.clone(), store: store.clone() }));
        SharedWorld { w, sent, store, filter }
    }

    fn listed(name: &str, now: i64, bans: &[&str], mutes: &[&str]) -> SharedWorld {
        SharedWorld::new(config(&scratch(name), &[]), now, for_good(bans), for_good(mutes))
    }

    /// Hands what this world sent to `other`, as its tick boundary applies it.
    fn deliver(&self, other: &mut SharedWorld) {
        for o in self.sent.borrow_mut().drain(..) {
            match o {
                StaffOrder::IpSanctioned(i) => {
                    other.filter.sanctioned_elsewhere(&i);
                }
                StaffOrder::IpSanctionsCleared(c) => other.filter.cleared_elsewhere(&c),
                StaffOrder::IpSanctionsReloaded(r) => other.filter.reloaded_elsewhere(&r),
                _ => panic!("an order the packet filter never sends"),
            }
        }
    }

    fn reach(&mut self, mute: bool, host: &str) -> i64 {
        let got = Arc::new(Mutex::new(None));
        let put = got.clone();
        self.filter.held_for_reach(mute, host, Box::new(move |v| *put.lock().unwrap() = Some(v)));
        got.lock().unwrap().expect("the reach is answered")
    }
}

fn sanctioned(mute: bool, host: &str, until: i64, list: Listed, version: i64, world: i32) -> IpSanctioned {
    IpSanctioned { mute, host: host.to_string(), until, list, version, world }
}

fn order(mute: bool, host: &str, until: i64, list: Listed) -> StaffOrder {
    StaffOrder::IpSanctioned(sanctioned(mute, host, until, list, 0, 0))
}

#[test]
fn the_stores_list_is_read_in_the_files_place_and_every_staff_change_is_handed_on() {
    let mut one = SharedWorld::listed("shared-one", 1_000_000, &["10.0.0.1"], &["10.0.0.9"]);
    // Another world on the same wall clock, its tick started a little later.
    let mut two = SharedWorld::listed("shared-two", 1_000_300, &["10.0.0.1"], &["10.0.0.9"]);
    assert!(one.filter.is_host_ip_banned(&one.w, "10.0.0.1"));
    assert!(one.filter.is_host_ip_muted(&one.w, "10.0.0.9"));
    assert_eq!(vec!["Loaded 1 banned IPs.", "Loaded 1 muted IPs."], *one.w.lines.borrow());

    one.filter.ip_ban_host(&one.w, "10.0.0.2", -1, "by ipban command");
    one.filter.ip_ban_host(&one.w, "10.0.0.3", one.w.now.get() + 60_000, "by ipban command");
    one.filter.ip_mute_host(&one.w, "10.0.0.4", -1, "by ipmute command");
    assert_eq!(
        vec![
            order(false, "10.0.0.2", -1, Listed::Added),
            order(false, "10.0.0.3", 1_060_000, Listed::Untouched),
            order(true, "10.0.0.4", -1, Listed::Added),
        ],
        *one.sent.borrow()
    );
    one.deliver(&mut two);
    assert_eq!(
        of(&[("10.0.0.1", -1), ("10.0.0.2", -1), ("10.0.0.3", 1_060_000)]),
        map(two.filter.ip_bans()),
        "a ban for a while ends on the other world when it ends on the world that made it"
    );
    assert_eq!(of(&[("10.0.0.9", -1), ("10.0.0.4", -1)]), map(two.filter.ip_mutes()));

    // A ban for good of a host banned for a while first is listed too, and held for good once the list is read
    // again, on every world: a deliberate deviation (design §2, D-sanction-reach).
    two.filter.ip_ban_host(&two.w, "10.0.0.3", -1, "by ipban command");
    assert_eq!(vec![order(false, "10.0.0.3", -1, Listed::Added)], *two.sent.borrow());
    two.deliver(&mut one);
    assert_eq!(Some(-1), one.filter.ip_bans().get("10.0.0.3"));
    one.filter.reload_ip_bans(&one.w);
    one.deliver(&mut two);
    assert_eq!(of(&[("10.0.0.1", -1), ("10.0.0.2", -1), ("10.0.0.3", -1)]), map(one.filter.ip_bans()));
    assert_eq!(map(one.filter.ip_bans()), map(two.filter.ip_bans()));
    two.filter.ip_ban_host(&two.w, "10.0.0.3", 0, "by ipban command");
    two.deliver(&mut one);

    // A lift made on one world lifts it on the other, and leaves both copies of the list.
    two.filter.ip_ban_host(&two.w, "10.0.0.1", 0, "by ipban command");
    assert_eq!(vec![order(false, "10.0.0.1", 0, Listed::Removed)], *two.sent.borrow());
    two.deliver(&mut one);
    assert!(!one.filter.is_host_ip_banned(&one.w, "10.0.0.1"));
    one.filter.reload_ip_bans(&one.w);
    assert!(!one.filter.is_host_ip_banned(&one.w, "10.0.0.1"), "out of the list too");
    one.sent.borrow_mut().clear();

    // clearAllIpBans forgets in memory on every world and leaves the list, which a reload reads again.
    assert_eq!(1, one.filter.clear_all_ip_bans());
    one.deliver(&mut two);
    assert_eq!(of(&[]), map(two.filter.ip_bans()));
    two.filter.reload_ip_bans(&two.w);
    two.deliver(&mut one);
    assert_eq!(of(&[("10.0.0.2", -1)]), map(one.filter.ip_bans()));
    assert_eq!(2, two.filter.clear_all_ip_mutes());
    two.deliver(&mut one);
    assert_eq!(of(&[]), map(one.filter.ip_mutes()));
    one.filter.reload_ip_mutes(&one.w);
    one.deliver(&mut two);
    assert_eq!(of(&[("10.0.0.9", -1), ("10.0.0.4", -1)]), map(two.filter.ip_mutes()));
}

#[test]
fn a_booting_world_holds_what_the_store_holds_a_ban_for_a_while_until_its_end_and_a_reload_reads_the_list() {
    // 10.0.0.6 is held for good and off the list, as a store could hold one banned for good over a ban for a while
    // (RSCPacketFilter.java:212).
    let mut late = SharedWorld::new(
        config(&scratch("shared-late"), &[]),
        7_000_000,
        held(&[("10.0.0.1", -1), ("10.0.0.3", 7_090_000), ("10.0.0.6", -1)], &["10.0.0.1"], 0),
        held(&[("10.0.0.4", 7_030_000)], &[], 0),
    );
    assert_eq!(of(&[("10.0.0.1", -1), ("10.0.0.3", 7_090_000), ("10.0.0.6", -1)]), map(late.filter.ip_bans()));
    assert_eq!(of(&[("10.0.0.4", 7_030_000)]), map(late.filter.ip_mutes()));
    assert_eq!(vec!["Loaded 3 banned IPs.", "Loaded 1 muted IPs."], *late.w.lines.borrow());
    late.w.add(90_000);
    assert!(late.filter.is_host_ip_banned(&late.w, "10.0.0.3"), "to its last millisecond");
    late.w.add(1);
    assert!(!late.filter.is_host_ip_banned(&late.w, "10.0.0.3"));
    // The holds for good made the list's, the timed one kept: a deliberate deviation (design §2, D-sanction-reach).
    late.filter.reload_ip_bans(&late.w);
    assert_eq!(of(&[("10.0.0.1", -1), ("10.0.0.3", 7_090_000)]), map(late.filter.ip_bans()));
}

/// A staff command's reach reads the later of the world's hold and the store's: one the store has before the world
/// is told, and one the world made before the store has it, a deliberate deviation (design §2, D-sanction-reach).
#[test]
fn the_reach_reads_the_later_of_the_worlds_hold_and_the_stores() {
    let mut one = SharedWorld::listed("shared-reach", 1_000_000, &[], &[]);
    one.store.borrow_mut().insert("ban 10.0.0.2".to_string(), -1);
    assert_eq!(-1, one.reach(false, "10.0.0.2"));
    assert!(!one.filter.is_host_ip_banned(&one.w, "10.0.0.2"), "the world not told");
    one.filter.ip_mute_host(&one.w, "10.0.0.3", 1_000_000 + 60_000, "by ipmute command");
    one.store.borrow_mut().insert("mute 10.0.0.3".to_string(), 1_000_000 + 30_000);
    assert_eq!(1_000_000 + 60_000, one.reach(true, "10.0.0.3"));
    assert_eq!(0, one.reach(true, "10.0.0.4"));
}

/// A reload on one world keeps every world's timed holds, as the store keeps them: a deliberate deviation (design §2, D-sanction-reach).
#[test]
fn a_reload_keeps_the_timed_holds_on_every_world() {
    let mut one = SharedWorld::listed("shared-reload-one", 1_000_000, &["10.0.0.1"], &["10.0.0.9"]);
    let mut two = SharedWorld::listed("shared-reload-two", 1_000_300, &["10.0.0.1"], &["10.0.0.9"]);
    let end = 1_000_000 + 30 * 86_400_000;
    one.filter.ip_ban_host(&one.w, "10.0.0.2", end, "by ipban command");
    one.filter.ip_mute_host(&one.w, "10.0.0.3", end, "by ipmute command");
    one.deliver(&mut two);
    two.filter.reload_ip_bans(&two.w);
    two.filter.reload_ip_mutes(&two.w);
    two.deliver(&mut one);
    for w in [&mut one, &mut two] {
        assert_eq!(of(&[("10.0.0.1", -1), ("10.0.0.2", end)]), map(w.filter.ip_bans()));
        assert_eq!(of(&[("10.0.0.9", -1), ("10.0.0.3", end)]), map(w.filter.ip_mutes()));
    }
}

#[test]
fn a_ban_of_the_filters_own_over_a_limit_is_handed_on_as_a_staff_commands_is() {
    let config = config(&scratch("shared-flood"), &[]);
    let mut one = SharedWorld::new(config.clone(), 1_000_000, for_good(&[]), for_good(&[]));
    let mut two = SharedWorld::new(config.clone(), 1_000_300, for_good(&[]), for_good(&[]));
    one.w.max_per_second.set(Some(1));
    assert!(one.filter.should_allow_connection(&one.w, 1, "10.0.0.8", true));
    assert!(!one.filter.should_allow_connection(&one.w, 2, "10.0.0.8", true));
    let flood = i64::from(config.game.network_flood_ip_ban_minutes) * 60_000;
    assert_eq!(vec![order(false, "10.0.0.8", 1_000_000 + flood, Listed::Untouched)], *one.sent.borrow());
    one.deliver(&mut two);
    assert_eq!(of(&[("10.0.0.8", 1_000_000 + flood)]), map(two.filter.ip_bans()));
    assert!(!two.filter.should_allow_connection(&two.w, 3, "10.0.0.8", true));
}

/// The store's version of a kind orders its changes by their commits: a world takes a change, a clear or a reload
/// only past the last version of its kind it holds, from its load on, so every world ends at the kind's latest
/// change, whatever reached it first; the two kinds count apart, and an order with no version is applied as it
/// comes. A deliberate deviation (design §2, D-ip-sanctions-shared).
#[test]
fn a_world_takes_a_kinds_change_only_past_the_last_version_it_holds() {
    let mut w =
        SharedWorld::new(config(&scratch("shared-versions"), &[]), 1_000_000, held(&[], &[], 5), held(&[], &[], 0));
    let f = &mut w.filter;
    assert!(!f.sanctioned_elsewhere(&sanctioned(false, "10.0.0.1", -1, Listed::Added, 5, 1)), "its load had it");
    assert_eq!(of(&[]), map(f.ip_bans()));
    assert!(f.sanctioned_elsewhere(&sanctioned(false, "10.0.0.1", -1, Listed::Added, 6, 1)));
    assert!(!f.sanctioned_elsewhere(&sanctioned(false, "10.0.0.1", -1, Listed::Added, 6, 1)), "twice");
    assert!(f.sanctioned_elsewhere(&sanctioned(false, "10.0.0.1", 0, Listed::Removed, 8, 2)));
    assert!(
        !f.sanctioned_elsewhere(&sanctioned(false, "10.0.0.1", 1_060_000, Listed::Untouched, 7, 1)),
        "a ban committed before the lift, reaching this world after it"
    );
    assert_eq!(of(&[]), map(f.ip_bans()), "the lift, the later commit, holds");

    f.sanctioned_elsewhere(&sanctioned(false, "10.0.0.2", 1_060_000, Listed::Untouched, 10, 1));
    f.cleared_elsewhere(&IpSanctionsCleared { mute: false, version: 9 });
    assert_eq!(of(&[("10.0.0.2", 1_060_000)]), map(f.ip_bans()), "a clear committed before the ban leaves it");
    f.cleared_elsewhere(&IpSanctionsCleared { mute: false, version: 11 });
    assert_eq!(of(&[]), map(f.ip_bans()), "a clear committed after it clears it");
    f.reloaded_elsewhere(&IpSanctionsReloaded { mute: false, version: 11 });
    f.sanctioned_elsewhere(&sanctioned(false, "10.0.0.3", 1_060_000, Listed::Untouched, 0, 0));
    assert_eq!(of(&[("10.0.0.3", 1_060_000)]), map(f.ip_bans()), "one with no version, as it comes");

    assert!(f.sanctioned_elsewhere(&sanctioned(true, "10.0.0.4", -1, Listed::Added, 1, 2)), "mutes count apart");
    assert_eq!(of(&[("10.0.0.4", -1)]), map(f.ip_mutes()));
}

#[test]
fn an_admins_host_and_loopback_are_refused_where_the_command_runs_and_nothing_is_handed_on() {
    let mut one = SharedWorld::listed("shared-admin", 1_000_000, &[], &[]);
    one.filter.add_admin_host("10.0.0.7");
    one.filter.ip_ban_host(&one.w, "10.0.0.7", -1, "by ipban command");
    one.filter.ip_mute_host(&one.w, "127.0.0.1", -1, "by ipmute command");
    assert!(one.sent.borrow().is_empty());
    assert_eq!(of(&[]), map(one.filter.ip_bans()));
}
