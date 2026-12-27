//! `RSCPacketFilter`: the network's and the logins' limits per IP, their rates on game time (design §2: the
//! reference's lockstep patches read `getServer().now()` where upstream reads the wall clock,
//! RSCPacketFilter.java:363-680), a ban's or mute's end on wall time, which every world of a deployment reads alike.
//! Game thread only. A rate counts the events of its host or connection less than a second (password guesses five
//! minutes) of game time old; game time stands still within a tick, so every event between two ticks counts at the
//! same instant. `127.0.0.1` and the hosts an admin logged in from are exempt where upstream exempts them.

use crate::persist::Completion;
use crate::social::staff_order::{IpSanctioned, IpSanctionsCleared, IpSanctionsReloaded, Listed, StaffOrder};
use fastrsc_addresses::client_addresses;
use fastrsc_java::map::{HashMap, HashSet, LinkedHashSet};
use fastrsc_java::string;
use fastrsc_world::config::ServerConfig;
use std::collections::VecDeque;
use std::sync::Arc;

pub const LOCALHOST: &str = "127.0.0.1";
const SECOND: i64 = 1000;
const FIVE_MINUTES: i64 = 5 * 60 * 1000;

const BAN_FILE: &str = "ipbans.txt";
const BAN_TEMP_FILE: &str = "ipbans.temp";
const MUTE_FILE: &str = "ipmutes.txt";
const MUTE_TEMP_FILE: &str = "ipmutes.temp";

/// What the filter reads of its world at each call: the clocks, where its lines go, as upstream's logger would write
/// them, and `MAX_CONNECTIONS_PER_IP` and `MAX_CONNECTIONS_PER_SECOND` as they stand: fields of upstream's config that
/// `::smcpi` and `::smcps` set in play (Admins.java:405-427) and each new connection reads
/// (RSCPacketFilter.java:397-398).
pub trait World {
    /// The world's game time, ms, which the rate limits' windows count on.
    fn game_time(&self) -> i64;
    /// The world's wall time, ms, which a ban's or mute's end is.
    fn wall_time(&self) -> i64;
    fn line(&self, s: &str);
    fn max_connections_per_ip(&self) -> i32;
    fn max_connections_per_second(&self) -> i32;
}

/// What reading a list file gave.
pub enum ListRead {
    /// None was there: one was made, empty, at this absolute path.
    Created(String),
    Lines(Vec<String>),
}

/// The data root, upstream's working directory, where `ipbans.txt` and `ipmutes.txt` live: the host's files. A
/// failure's text is the host's, for the log.
pub trait Lists {
    /// The file as the filter names it in a line.
    fn path(&self, name: &str) -> String;
    /// `File.createNewFile`, then the file's lines where one was there already.
    fn read(&self, name: &str) -> Result<ListRead, String>;
    /// Whether a line of the file answers `is`; a file that cannot be read has none.
    fn has(&self, name: &str, is: &dyn Fn(&str) -> bool) -> bool;
    /// The file with `line` appended, written through `temp` moved over it.
    fn append(&self, name: &str, temp: &str, line: &str) -> Result<(), String>;
    /// The file without the lines answering `drop`, written through `temp` moved over it.
    fn without(&self, name: &str, temp: &str, drop: &dyn Fn(&str) -> bool) -> Result<(), String>;
}

/// The two lists kept in memory, each empty until written: a host with no files, or a test's.
#[derive(Default)]
pub struct MemoryLists {
    files: std::cell::RefCell<std::collections::BTreeMap<String, Vec<String>>>,
}

impl MemoryLists {
    /// The lines of `name`, none for a file never made.
    pub fn lines(&self, name: &str) -> Option<Vec<String>> {
        self.files.borrow().get(name).cloned()
    }

    pub fn write(&self, name: &str, lines: &[&str]) {
        self.files.borrow_mut().insert(name.to_string(), lines.iter().map(|l| l.to_string()).collect());
    }
}

impl Lists for MemoryLists {
    fn path(&self, name: &str) -> String {
        name.to_string()
    }

    fn read(&self, name: &str) -> Result<ListRead, String> {
        let mut files = self.files.borrow_mut();
        match files.get(name) {
            Some(lines) => Ok(ListRead::Lines(lines.clone())),
            None => {
                files.insert(name.to_string(), Vec::new());
                Ok(ListRead::Created(name.to_string()))
            }
        }
    }

    fn has(&self, name: &str, is: &dyn Fn(&str) -> bool) -> bool {
        self.files.borrow().get(name).is_some_and(|lines| lines.iter().any(|l| is(l)))
    }

    fn append(&self, name: &str, _temp: &str, line: &str) -> Result<(), String> {
        match self.files.borrow_mut().get_mut(name) {
            Some(lines) => {
                lines.push(line.to_string());
                Ok(())
            }
            None => Err(format!("no {name}")),
        }
    }

    fn without(&self, name: &str, _temp: &str, drop: &dyn Fn(&str) -> bool) -> Result<(), String> {
        match self.files.borrow_mut().get_mut(name) {
            Some(lines) => {
                lines.retain(|l| !drop(l));
                Ok(())
            }
            None => Err(format!("no {name}")),
        }
    }
}

/// The bans or mutes as a booting world of a deployment takes them (`IpSanctionList.Held`): each host held on every
/// world, -1 for good, else its end in wall ms; the hosts kept for good, upstream's file, which a reload puts back;
/// and the kind's version these are as of.
pub struct Held {
    pub held: Vec<(String, i64)>,
    pub list: Vec<String>,
    pub version: i64,
}

/// A deployment's side of the IP bans and mutes, a deliberate deviation (design §2, D-ip-sanctions-shared): upstream
/// keeps one world's in its memory and two files of its working directory (RSCPacketFilter.java:94-140, :198-323).
pub trait Shared {
    /// A ban or mute made, lifted or made for good on this world, a staff command's or the filter's own over a
    /// limit: the store holds the host as `o` says and its list takes what `o.list` says, and the change, with the
    /// kind's version, goes to every world, this one among them. The world's own filter has the change already.
    /// The write, which the filter hands its [`Write`] (`IpSanctionList.change`, GameServer.java:466).
    fn changed(&mut self, o: IpSanctioned) -> Completion<()>;

    /// `clearAllIpBans`, `clearAllIpMutes` and the reloads on this world, as [`Shared::changed`]
    /// (`IpSanctionList.cleared` and `reloaded`, GameServer.java:470-477).
    fn told(&mut self, o: StaffOrder) -> Completion<()>;

    /// How the store holds the host's ban or mute (`IpSanctionList.stored`), off the calling thread: `then` is run
    /// with it. A staff command's reach test reads it, so a hold made on another world or the website counts before
    /// this world is told of it, a deliberate deviation (design §2, D-sanction-reach).
    fn stored(&mut self, mute: bool, host: &str, then: Box<dyn FnOnce(i64) + Send>);
}

/// A change's write handed to the server's [`Write`]; with none, a filter on its own in a test, joined here.
fn written(write: &Option<Write>, f: Completion<()>, what: &str) {
    match write {
        Some(write) => write(f, what),
        None => {
            let _ = f.join();
        }
    }
}

/// The key a host's ban or mute is held by: [`client_addresses::sanction_key`], an IPv6 address by its /56, so every
/// form of one address, and every /64 of one site, is one hold; text that does not read, trimmed.
/// A deliberate deviation (design §2, D-ipv6-sanction-prefix).
pub fn key(host: &str) -> String {
    client_addresses::sanction_key(host).unwrap_or_else(|| string::trim(host).to_string())
}

/// The later of two ends, -1 (for good) the latest (`SanctionReach.later`).
fn longer(a: i64, b: i64) -> i64 {
    if a == -1 || b == -1 { -1 } else { a.max(b) }
}

/// A host's holds, each by its [`key`]: whatever form of an address a caller looks one up, puts or removes by, a
/// staff command's typed one among them, is the key's.
/// A deliberate deviation (design §2, D-ipv6-sanction-prefix).
#[derive(Default)]
pub struct Holds(HashMap<String, i64>);

impl Holds {
    /// None at once while nothing is held: a packet's test on a world with no bans works out no key.
    pub fn get(&self, host: &str) -> Option<i64> {
        if self.0.is_empty() {
            return None;
        }
        self.0.get(&key(host)).copied()
    }

    pub fn contains_key(&self, host: &str) -> bool {
        !self.0.is_empty() && self.0.contains_key(&key(host))
    }

    pub fn get_or_default(&self, host: &str, otherwise: i64) -> i64 {
        self.get(host).unwrap_or(otherwise)
    }

    pub fn remove(&mut self, host: &str) -> Option<i64> {
        self.0.remove(&key(host))
    }

    pub fn put(&mut self, host: &str, until: i64) -> Option<i64> {
        self.0.put(key(host), until)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The hosts and until when, in the map's order, as upstream hands the map itself out.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &i64)> {
        self.0.iter()
    }

    fn remove_for_good(&mut self) {
        self.0.retain(|_, until| *until != -1);
    }
}

/// A connection's packet times, as [`recent`] keeps a deque of them, unboxed: added in the order they come, so while
/// none comes before the one ahead of it, the ones to drop lead.
pub struct Times {
    at: Vec<i64>,
    head: usize,
    size: usize,
    ordered: bool,
}

impl Default for Times {
    fn default() -> Times {
        Times { at: vec![0; 16], head: 0, size: 0, ordered: true }
    }
}

impl Times {
    pub fn add(&mut self, t: i64) {
        if self.size == self.at.len() {
            let mut grown = vec![0; self.at.len() * 2];
            for (i, slot) in grown.iter_mut().enumerate().take(self.size) {
                *slot = self.at[(self.head + i) & (self.at.len() - 1)];
            }
            self.at = grown;
            self.head = 0;
        }
        let mask = self.at.len() - 1;
        if self.size > 0 && t < self.at[(self.head + self.size - 1) & mask] {
            self.ordered = false;
        }
        self.at[(self.head + self.size) & mask] = t;
        self.size += 1;
    }

    /// [`recent`]: the times less than `window` ms before `now`; the older ones go.
    pub fn recent(&mut self, now: i64, window: i64) -> i32 {
        let mask = self.at.len() - 1;
        if self.ordered {
            while self.size > 0 && now - self.at[self.head] >= window {
                self.head = (self.head + 1) & mask;
                self.size -= 1;
            }
            return self.size as i32;
        }
        let mut kept = 0;
        for i in 0..self.size {
            let t = self.at[(self.head + i) & mask];
            if now - t < window {
                self.at[(self.head + kept) & mask] = t;
                kept += 1;
            }
        }
        self.size = kept;
        self.ordered = true;
        let mut i = 1;
        while i < self.size && self.ordered {
            self.ordered = self.at[(self.head + i) & mask] >= self.at[(self.head + i - 1) & mask];
            i += 1;
        }
        self.size as i32
    }
}

/// The events less than `window` ms old; the older ones go, as upstream's counts drop them.
fn recent(times: Option<&mut VecDeque<i64>>, t: i64, window: i64) -> i32 {
    match times {
        None => 0,
        Some(times) => {
            times.retain(|at| t - at < window);
            times.len() as i32
        }
    }
}

fn time(until: i64) -> String {
    if until == -1 { "permanently".to_string() } else { format!("until {until}") }
}

/// An IPv4 host as it is, an IPv6 one as its first four groups, the /64 one holder is given.
pub fn network(host: &str) -> String {
    if !host.contains(':') {
        return host.to_string();
    }
    let groups: Vec<&str> = host.splitn(5, ':').collect();
    if groups.len() < 5 { host.to_string() } else { format!("{}::/64", groups[..4].join(":")) }
}

type Attempts = HashMap<String, VecDeque<i64>>;

/// No account's username hash, which [`PacketFilter::guesses`] is asked with for a login of no account.
pub const NO_ACCOUNT: i64 = -1;
/// The wrong passwords an account takes in five minutes before each next guess at it waits `ACCOUNT_SPACING`.
pub const ACCOUNT_GUESSES: usize = 10;
pub const ACCOUNT_SPACING: i64 = 30 * SECOND;

/// A password login's guesses as they stood, which hold no state of the filter's and so are read on any thread:
/// `host_over` its host's guesses past `max_password_guesses_per_five_minutes`, which an admin's account passes,
/// and `account_waits` its account's, which a login from the host the account last logged in from passes.
#[derive(Clone, Debug)]
pub struct Guesses {
    pub host: String,
    pub host_over: bool,
    pub account_waits: bool,
}

impl Guesses {
    /// Whether they refuse the login of an account of an admin's group or not, last logged in from `home`.
    pub fn refuse(&self, admin_account: bool, home: Option<&str>) -> bool {
        self.host_over && !admin_account || self.account_waits && home != Some(self.host.as_str())
    }
}

fn sweep_attempts(attempts: &mut Attempts, t: i64, window: i64) {
    attempts.retain(|_, times| {
        times.retain(|at| t - at < window);
        !times.is_empty()
    });
}

/// `SqlLane.write` (SqlLane.java:167-177) as the server hands it a change's write to the store and what it is (GameServer.java:466,
/// :477): a failure logged as "could not write {what}: {e}".
pub type Write = Box<dyn Fn(Completion<()>, &str)>;

/// A host's connections that players online from it hold, by ordinal.
pub type LoggedInConnections = Box<dyn Fn(&str) -> Vec<u32>>;
/// A host, and by how many its logged-in players changed.
pub type LoggedInCounted = Box<dyn FnMut(&str, i32)>;

pub struct PacketFilter {
    config: Arc<ServerConfig>,
    connection_attempts: Attempts,
    login_attempts: Attempts,
    password_attempts: Attempts,
    /// Each account's last wrong passwords, by its username hash, oldest first: at most `ACCOUNT_GUESSES`.
    account_guesses: HashMap<i64, VecDeque<i64>>,
    /// Each connection's packet times, by its ordinal; never walked.
    packets: std::collections::BTreeMap<u32, Times>,
    connection_counts: HashMap<String, i32>,
    /// `connections`: each host's connections as they registered, which only the idle clean reads and changes.
    connections: HashMap<String, Vec<u32>>,
    /// The connections of the players online from a host, set by the server, for the idle clean.
    pub logged_in_connections: LoggedInConnections,
    /// Each change to a host's logged-in players, by how many: what a count across the realm's worlds follows.
    pub logged_in_counted: LoggedInCounted,
    admin_hosts: HashSet<String>,
    /// `public_clients_only`: a host not public is never IP banned or muted, as 127.0.0.1 never is, its sessions the
    /// operator's own; a deliberate deviation (design §2, D-public-clients). Off unless the server sets it.
    pub public_only: bool,
    /// Until when (wall ms) each host is banned; -1 for good.
    ip_bans: Holds,
    /// Until when (wall ms) each host is muted; -1 for good.
    ip_mutes: Holds,
    lists: Option<Box<dyn Lists>>,
    /// The deployment the world's IP bans and mutes are shared with; none for a world on its own, which keeps the
    /// files.
    shared: Option<Box<dyn Shared>>,
    /// With a deployment: where the changes' writes go, set by the server; none joins each.
    pub write: Option<Write>,
    /// With a deployment: its hosts banned, and muted, for good, as the store lists them, in place of the files'
    /// lines.
    listed_bans: LinkedHashSet<String>,
    listed_mutes: LinkedHashSet<String>,
    /// With a deployment: the last version of each kind's changes this world holds, the store's order of their
    /// commits.
    ban_version: i64,
    mute_version: i64,
    logged_in: HashMap<String, HashSet<i64>>,
    /// `login_reads_per_second`: the login packets a host may have read in a second, 0 for any number.
    pub login_reads_per_second: i32,
    login_reads: Attempts,
}

impl PacketFilter {
    pub fn new(config: Arc<ServerConfig>) -> PacketFilter {
        PacketFilter {
            config,
            connection_attempts: HashMap::new(),
            login_attempts: HashMap::new(),
            password_attempts: HashMap::new(),
            account_guesses: HashMap::new(),
            packets: std::collections::BTreeMap::new(),
            connection_counts: HashMap::new(),
            connections: HashMap::new(),
            logged_in_connections: Box::new(|_| Vec::new()),
            logged_in_counted: Box::new(|_, _| {}),
            admin_hosts: HashSet::new(),
            public_only: false,
            ip_bans: Holds::default(),
            ip_mutes: Holds::default(),
            lists: None,
            shared: None,
            write: None,
            listed_bans: LinkedHashSet::new(),
            listed_mutes: LinkedHashSet::new(),
            ban_version: 0,
            mute_version: 0,
            logged_in: HashMap::new(),
            login_reads_per_second: 0,
            login_reads: HashMap::new(),
        }
    }

    /// `load` (RSCPacketFilter.java:89-92): `loadIpBans` then `loadIpMutes` from the data root, upstream's working
    /// directory.
    pub fn load(&mut self, w: &dyn World, lists: Box<dyn Lists>) {
        self.lists = Some(lists);
        self.load_ip_bans(w);
        self.load_ip_mutes(w);
    }

    /// `load` for a world of a deployment: what every world holds, as the store has it, in place of the two files'
    /// lines, a ban for a while until its stored end; the store's list kept for the reloads; and `shared` told of
    /// every change from here on.
    pub fn load_shared(&mut self, w: &dyn World, bans: Held, mutes: Held, shared: Box<dyn Shared>) {
        self.shared = Some(shared);
        self.ban_version = bans.version;
        self.mute_version = mutes.version;
        Self::take(w, bans, &mut self.listed_bans, &mut self.ip_bans, "banned IPs.");
        Self::take(w, mutes, &mut self.listed_mutes, &mut self.ip_mutes, "muted IPs.");
    }

    fn take(w: &dyn World, held: Held, listed: &mut LinkedHashSet<String>, into: &mut Holds, loaded: &str) {
        for host in &held.list {
            listed.add(key(host));
        }
        for (host, until) in held.held {
            let merged = match into.get(&host) {
                Some(old) => longer(old, until),
                None => until,
            };
            into.put(&host, merged);
        }
        w.line(&format!("Loaded {} {loaded}", into.len()));
    }

    /// `loadIpBans` (RSCPacketFilter.java:94-116): each line of `ipbans.txt` a host banned for good. A missing file
    /// is made, empty, and nothing more read; a failure is logged.
    pub fn load_ip_bans(&mut self, w: &dyn World) {
        self.load_list(w, false, "Created new IP bans file at ", "banned IPs.");
    }

    /// `loadIpMutes` (RSCPacketFilter.java:118-140): the same for `ipmutes.txt`, each line a host muted for good.
    pub fn load_ip_mutes(&mut self, w: &dyn World) {
        self.load_list(w, true, "Created new IP mutes file at ", "muted IPs.");
    }

    /// `reloadIpBans` (RSCPacketFilter.java:142-147): the file's bans for good read again, in a deployment the
    /// list's, on every world and in the store. Only the bans for good are forgotten before the read, and a timed
    /// ban stays, so that a reload is no lift of one the staff member could not lift themselves (SanctionReach),
    /// a deliberate deviation (design §2, D-sanction-reach).
    pub fn reload_ip_bans(&mut self, w: &dyn World) {
        self.ip_bans.remove_for_good();
        self.load_ip_bans(w);
        if let Some(shared) = &mut self.shared {
            let f = shared.told(StaffOrder::IpSanctionsReloaded(IpSanctionsReloaded { mute: false, version: 0 }));
            written(&self.write, f, "an IP sanction");
        }
    }

    /// `reloadIpMutes` (RSCPacketFilter.java:149-154), as [`PacketFilter::reload_ip_bans`], a deliberate deviation (design §2, D-sanction-reach).
    pub fn reload_ip_mutes(&mut self, w: &dyn World) {
        self.ip_mutes.remove_for_good();
        self.load_ip_mutes(w);
        if let Some(shared) = &mut self.shared {
            let f = shared.told(StaffOrder::IpSanctionsReloaded(IpSanctionsReloaded { mute: true, version: 0 }));
            written(&self.write, f, "an IP sanction");
        }
    }

    fn load_list(&mut self, w: &dyn World, mute: bool, created: &str, loaded: &str) {
        let into = if mute { &mut self.ip_mutes } else { &mut self.ip_bans };
        if self.shared.is_some() {
            let listed = if mute { &self.listed_mutes } else { &self.listed_bans };
            for host in listed.iter() {
                into.put(host, -1);
            }
            w.line(&format!("Loaded {} {loaded}", listed.len()));
            return;
        }
        let lists = self.lists.as_ref().expect("a world on its own loads its lists from its data root");
        let name = if mute { MUTE_FILE } else { BAN_FILE };
        match lists.read(name) {
            Ok(ListRead::Created(at)) => w.line(&format!("{created}{at}")),
            Ok(ListRead::Lines(lines)) => {
                let mut counter = 0;
                for line in &lines {
                    counter += 1;
                    into.put(string::trim(line), -1);
                }
                w.line(&format!("Loaded {counter} {loaded}"));
            }
            Err(e) => w.line(&format!("could not read {}: {e}", lists.path(name))),
        }
    }

    /// `shouldAllowPacket` (RSCPacketFilter.java:344-377): the packet counted against its connection, then refused
    /// while the host is banned (when `do_ip_bans`), or when the connection sent more than `max_packets_per_second`
    /// in the last second, from a host no admin logged in from; with `do_ip_bans` that bans the host for
    /// `network_flood_ip_ban_minutes`.
    pub fn should_allow_packet(&mut self, w: &dyn World, c: u32, host: &str, do_ip_bans: bool) -> bool {
        let now = w.game_time();
        let times = self.packets.entry(c).or_default();
        times.add(now);
        if do_ip_bans && self.is_host_ip_banned(w, host) {
            return false;
        }
        let pps = self.packets.get_mut(&c).expect("put above").recent(now, SECOND);
        let max = self.config.game.max_packets_per_second;
        let allow = self.is_host_admin(host) || pps <= max;
        if !allow {
            w.line(&format!("{host} filtered for exceeding the PPS limit: {pps}/{max}"));
            if do_ip_bans {
                self.flood_ban(w, host, "packets per second limit");
            }
        }
        allow
    }

    /// `shouldAllowConnection` (RSCPacketFilter.java:379-415): the connection counted, then refused while the host
    /// is banned (when `do_ip_bans`), or while the host holds more than `max_connections_per_ip` or opened more than
    /// `max_connections_per_second` in the last second, unless it is 127.0.0.1 or an admin's.
    pub fn should_allow_connection(&mut self, w: &dyn World, c: u32, host: &str, do_ip_bans: bool) -> bool {
        let now = w.game_time();
        self.connections.compute_if_absent(host.to_string(), |_| Vec::new()).push(c);
        self.connection_counts.merge(host.to_string(), 1, |old, one| Some(old + one));
        self.connection_attempts.compute_if_absent(host.to_string(), |_| VecDeque::new()).push_back(now);
        if do_ip_bans && self.is_host_ip_banned(w, host) {
            return false;
        }
        let cps = recent(self.connection_attempts.get_mut(&host.to_string()), now, SECOND);
        let count = self.connection_counts.get(&host.to_string()).copied().unwrap_or(0);
        let count_exceeds = count > w.max_connections_per_ip();
        let rate_exceeds = cps > w.max_connections_per_second();
        let allow = host == LOCALHOST || self.is_host_admin(host) || !count_exceeds && !rate_exceeds;
        if !allow {
            if rate_exceeds {
                w.line(&format!(
                    "{host} filtered for exceeding the connections per second limit: {cps}/{}",
                    w.max_connections_per_second()
                ));
            }
            if count_exceeds {
                w.line(&format!(
                    "{host} filtered for exceeding the connection count limit: {count}/{}",
                    w.max_connections_per_ip()
                ));
            }
            if do_ip_bans {
                self.flood_ban(w, host, "connections per second or connection count limit");
            }
        }
        allow
    }

    /// `RSCConnectionHandler.channelRegistered` (RSCConnectionHandler.java:125-133): a connection refused is closed
    /// and its host banned for `network_flood_ip_ban_minutes`.
    pub fn admit(&mut self, w: &dyn World, c: u32, host: &str) -> bool {
        if self.should_allow_connection(w, c, host, false) {
            return true;
        }
        w.line(&format!("Channel register not allowed for IP {host}, temporarily banning IP and closing channel"));
        self.flood_ban(w, host, "not should allow connection");
        false
    }

    /// `removeConnection` (RSCPacketFilter.java:500-517), as the connection unregisters. Its packet times go too: a
    /// closed connection sends nothing more, so no count changes. A deliberate deviation (design §2, U9).
    pub fn remove_connection(&mut self, c: u32, host: &str) {
        let host = host.to_string();
        if let Some(held) = self.connections.get_mut(&host) {
            if let Some(at) = held.iter().position(|x| *x == c) {
                held.remove(at);
            }
            if held.is_empty() {
                self.connections.remove(&host);
            }
        }
        let count = self.connection_counts.get(&host).copied().unwrap_or(0);
        if count > 1 {
            self.connection_counts.put(host, count - 1);
        } else {
            self.connection_counts.remove(&host);
        }
        self.packets.remove(&c);
    }

    /// A closed connection's packet times, taken by packets read before its close and handled after it: they go too
    /// (U9).
    pub fn forget(&mut self, c: u32) {
        self.packets.remove(&c);
    }

    /// Forgets the hosts whose attempts have all aged out of their windows; an empty list counts as none,
    /// a deliberate deviation (design §2, U9).
    pub fn sweep(&mut self, w: &dyn World) {
        let t = w.game_time();
        sweep_attempts(&mut self.connection_attempts, t, SECOND);
        sweep_attempts(&mut self.login_attempts, t, SECOND);
        sweep_attempts(&mut self.password_attempts, t, FIVE_MINUTES);
        self.account_guesses.retain(|_, times| {
            times.retain(|at| t - at < FIVE_MINUTES);
            !times.is_empty()
        });
        sweep_attempts(&mut self.login_reads, t, SECOND);
        self.logged_in.retain(|_, players| !players.is_empty());
    }

    /// The hosts the attempt lists hold, for a test.
    pub fn hosts_held(&self) -> usize {
        let mut hosts: std::collections::BTreeSet<&String> = self.connection_attempts.keys().collect();
        hosts.extend(self.login_attempts.keys());
        hosts.extend(self.password_attempts.keys());
        hosts.extend(self.login_reads.keys());
        hosts.extend(self.logged_in.keys());
        hosts.len()
    }

    /// The accounts whose wrong passwords are held, for a test.
    pub fn accounts_held(&self) -> usize {
        self.account_guesses.len()
    }

    /// The connections whose packet times are held, for a test.
    pub fn connections_held(&self) -> usize {
        self.packets.len()
    }

    /// `removePlayerConnPacket` (RSCPacketFilter.java:466-476), as its player leaves the world: its test reads the
    /// logged-in hosts by the connection's `remoteAddress().toString()`, "/host:port", which no host key ever is, so
    /// the connection's packet times always go.
    pub fn remove_player_connection(&mut self, c: u32) {
        self.packets.remove(&c);
    }

    /// `shouldAllowLogin` (RSCPacketFilter.java:417-432): the attempt counted, then refused while the host is banned
    /// (when `do_ip_bans`), or when it tried more than `max_logins_per_second` in the last second, unless an admin
    /// logged in from it.
    pub fn should_allow_login(&mut self, w: &dyn World, host: &str, do_ip_bans: bool) -> bool {
        let now = w.game_time();
        self.login_attempts.compute_if_absent(host.to_string(), |_| VecDeque::new()).push_back(now);
        if do_ip_bans && self.is_host_ip_banned(w, host) {
            return false;
        }
        self.is_host_admin(host)
            || recent(self.login_attempts.get_mut(&host.to_string()), now, SECOND)
                <= self.config.game.max_logins_per_second
    }

    /// Whether a login or registration packet from the host is read, its RSA blocks decrypted: not past
    /// `login_reads_per_second`, or twice `max_logins_per_second` if that is more, in the last second, an IPv6
    /// host's /64 counted as one; never for 127.0.0.1 or a host an admin logged in from,
    /// a deliberate deviation (design §2, D-login-read-rate).
    pub fn login_read_allowed(&mut self, w: &dyn World, host: &str) -> bool {
        if self.login_reads_per_second <= 0 || host == LOCALHOST || self.is_host_admin(host) {
            return true;
        }
        let now = w.game_time();
        let limit = self.login_reads_per_second.max(2 * self.config.game.max_logins_per_second);
        let times = self.login_reads.compute_if_absent(network(host), |_| VecDeque::new());
        if recent(Some(times), now, SECOND) >= limit {
            return false;
        }
        times.push_back(now);
        true
    }

    /// `addPasswordAttempt`: a wrong password, or an unknown account, from `host`.
    pub fn add_password_attempt(&mut self, w: &dyn World, host: &str) {
        self.password_attempts.compute_if_absent(host.to_string(), |_| VecDeque::new()).push_back(w.game_time());
    }

    /// `getPasswordAttemptsCount`: the host's password guesses in the last five minutes.
    pub fn password_attempts(&mut self, w: &dyn World, host: &str) -> i32 {
        recent(self.password_attempts.get_mut(&host.to_string()), w.game_time(), FIVE_MINUTES)
    }

    /// Whether the host's guesses bar its logins (LoginRequest.java:208-210): never 127.0.0.1's, nor for an admin.
    pub fn guesses_exceeded(&mut self, w: &dyn World, host: &str, admin: bool) -> bool {
        host != LOCALHOST
            && self.password_attempts(w, host) >= self.config.game.max_password_guesses_per_five_minutes
            && !admin
    }

    pub fn is_host_admin(&self, host: &str) -> bool {
        !self.admin_hosts.is_empty() && self.admin_hosts.contains(&host.to_string())
    }

    /// A wrong password for the account of username hash `account`. Past `ACCOUNT_GUESSES` of them in five
    /// minutes, from any hosts, a password login of the account waits `ACCOUNT_SPACING` from the last before it is
    /// checked, refused with `LOGIN_ATTEMPTS_EXCEEDED` until then; a login from the host it last logged in from,
    /// from 127.0.0.1 or from an admin's host never waits. A guesser that stops leaves the account open again 30 s
    /// on. A deliberate deviation (design §2, D-account-guesses).
    pub fn add_account_guess(&mut self, w: &dyn World, account: i64) {
        let times = self.account_guesses.compute_if_absent(account, |_| VecDeque::new());
        times.push_back(w.game_time());
        if times.len() > ACCOUNT_GUESSES {
            times.pop_front();
        }
    }

    /// What the guesses say of a password login from `host` of the account of username hash `account` now.
    pub fn guesses(&mut self, w: &dyn World, host: &str, account: i64) -> Guesses {
        let exempt = host == LOCALHOST || self.is_host_admin(host);
        let host_over =
            !exempt && self.password_attempts(w, host) >= self.config.game.max_password_guesses_per_five_minutes;
        let account_waits = !exempt && self.account_waits(w, account);
        Guesses { host: host.to_string(), host_over, account_waits }
    }

    fn account_waits(&mut self, w: &dyn World, account: i64) -> bool {
        let now = w.game_time();
        let Some(times) = self.account_guesses.get_mut(&account) else { return false };
        recent(Some(times), now, FIVE_MINUTES) >= ACCOUNT_GUESSES as i32
            && times.back().is_some_and(|last| now - last < ACCOUNT_SPACING)
    }

    /// `addAdminHost`: an admin logged in from the host with the right password (LoginRequest.java:276-278).
    pub fn add_admin_host(&mut self, host: &str) {
        self.admin_hosts.add(host.to_string());
    }

    /// `isHostIpBanned`: banned until a wall time not yet passed, or for good; never an admin's host.
    pub fn is_host_ip_banned(&self, w: &dyn World, host: &str) -> bool {
        if self.is_host_admin(host) {
            return false;
        }
        self.ip_bans.get(host).is_some_and(|until| until >= w.wall_time() || until == -1)
    }

    /// `ipBanHost` (RSCPacketFilter.java:198-259): never 127.0.0.1 nor an admin's host. A ban for good (`until` -1)
    /// of a host not banned, or banned with 0, appends it to `ipbans.txt`; a lift (0) of a host banned with anything
    /// but 0 writes the file again without it; each through `ipbans.temp` moved over the file, a failure logged.
    /// Then the host is banned until `until` (wall ms), or its ban forgotten. A ban for good of a host already
    /// banned for a while is appended too, unless the file has it, so a reload keeps it,
    /// a deliberate deviation (design §2, D-sanction-reach).
    ///
    /// In a deployment the store's list stands for the file, under the same two tests, the store holds the host as
    /// this world does, and every other world takes the change: a deliberate deviation (design §2, D-ip-sanctions-shared).
    pub fn ip_ban_host(&mut self, w: &dyn World, host: &str, until: i64, reason: &str) {
        self.sanction(w, false, host, until, reason);
    }

    /// The filter's own ban of a host over a limit, for `network_flood_ip_ban_minutes` (RSCPacketFilter.java:372,
    /// :413; RSCConnectionHandler.java:131), [`PacketFilter::ip_ban_host`]'s: in a deployment every world's, as a
    /// staff command's is.
    fn flood_ban(&mut self, w: &dyn World, host: &str, reason: &str) {
        if !self.flood_banned(w, host) {
            self.ip_ban_host(w, host, w.wall_time() + self.flood_ban_ms(), reason);
        }
    }

    /// `ipMuteHost` (RSCPacketFilter.java:261-323): [`PacketFilter::ip_ban_host`]'s rules over `ipmutes.txt`.
    pub fn ip_mute_host(&mut self, w: &dyn World, host: &str, until: i64, reason: &str) {
        self.sanction(w, true, host, until, reason);
    }

    fn sanction(&mut self, w: &dyn World, mute: bool, host: &str, until: i64, reason: &str) {
        let (verb, done) = if mute { ("mute", "muted") } else { ("ban", "banned") };
        let (did, undid) = if mute { ("IP Muted", "un-IP Muted") } else { ("IP Banned", "un-IP Banned") };
        if self.is_host_admin(host) || host == LOCALHOST {
            w.line(&if until != 0 {
                format!("Won't IP {verb} Afman {host}, would have been {done} {} for {reason}", time(until))
            } else {
                format!("Won't un-IP {verb} Afman {host} for {reason}")
            });
            return;
        }
        if until != 0 && !client_addresses::relatable(host, self.public_only) {
            w.line(&format!("Won't IP {verb} {host}, {}, for {reason}", unsanctionable(host)));
            return;
        }
        let host = key(host);
        let list = self.rewrite(w, mute, &host, until);
        w.line(&if until != 0 {
            format!("{did} {host} {} for {reason}", time(until))
        } else {
            format!("{undid} {host} for {reason}")
        });
        let holds = if mute { &mut self.ip_mutes } else { &mut self.ip_bans };
        if until == 0 {
            holds.remove(&host);
        } else {
            holds.put(&host, until);
        }
        if let Some(shared) = &mut self.shared {
            let f = shared.changed(IpSanctioned { mute, host, until, list, version: 0, world: 0 });
            written(&self.write, f, if mute { "an IP mute" } else { "an IP ban" });
        }
    }

    /// Whether an order of the kind, at `version`, is past every one this world holds, which it then holds: the
    /// store's versions are its commits' order, so applying only later ones leaves every world at the kind's latest
    /// change, whatever reached it first. An order with no version, an older jar's, is applied as it comes.
    fn later(&mut self, mute: bool, version: i64) -> bool {
        if version == 0 {
            return true;
        }
        let held = if mute { &mut self.mute_version } else { &mut self.ban_version };
        if version <= *held {
            return false;
        }
        *held = version;
        true
    }

    /// A ban or mute, a staff command's or a filter's own, this world's too, once the store has it, at this world's
    /// tick boundary: the host banned or muted here as the change left it, with no test of this world's admin hosts
    /// beyond the one every read makes ([`PacketFilter::is_host_ip_banned`], [`PacketFilter::is_host_ip_muted`]),
    /// and this world's copy of the deployment's list following the store; nothing for a change of the kind this
    /// world holds a later one of. Whether it was applied.
    pub fn sanctioned_elsewhere(&mut self, o: &IpSanctioned) -> bool {
        if !self.later(o.mute, o.version) {
            return false;
        }
        let listed = if o.mute { &mut self.listed_mutes } else { &mut self.listed_bans };
        let host = key(&o.host);
        match o.list {
            Listed::Added => {
                listed.add(host.clone());
            }
            Listed::Removed => {
                listed.remove(&host);
            }
            Listed::Untouched => {}
        }
        let list = if o.mute { &mut self.ip_mutes } else { &mut self.ip_bans };
        if o.until == 0 {
            list.remove(&host);
        } else {
            list.put(&host, o.until);
        }
        true
    }

    /// A `clearAllIpBans` or `clearAllIpMutes`, this world's too, at this world's tick boundary, under
    /// [`PacketFilter::sanctioned_elsewhere`]'s order: a host change of the kind committed before it is cleared, one
    /// after it holds.
    pub fn cleared_elsewhere(&mut self, o: &IpSanctionsCleared) {
        if self.later(o.mute, o.version) {
            if o.mute { &mut self.ip_mutes } else { &mut self.ip_bans }.clear();
        }
    }

    /// The host's ban (`mute` false) or mute for a staff command's reach test: -1 for good, 0 for none, else its end
    /// in wall ms; in a deployment the later of this world's, as it is now, and the store's, read off the game
    /// thread, so a hold made elsewhere counts before this world is told of it, and one made here before the store
    /// has it, a deliberate deviation (design §2, D-sanction-reach).
    pub fn held_for_reach(&mut self, mute: bool, host: &str, then: Box<dyn FnOnce(i64) + Send>) {
        let key = key(host);
        let here = if mute { &self.ip_mutes } else { &self.ip_bans }.get_or_default(&key, 0);
        match &mut self.shared {
            None => then(here),
            Some(shared) => shared.stored(mute, &key, Box::new(move |stored| then(longer(here, stored)))),
        }
    }

    /// A `reloadIpBans` or `reloadIpMutes`, this world's too, at this world's tick boundary: the holds for good made
    /// the list's, the timed ones kept, a deliberate deviation (design §2, D-sanction-reach).
    pub fn reloaded_elsewhere(&mut self, o: &IpSanctionsReloaded) {
        if !self.later(o.mute, o.version) {
            return;
        }
        let (list, listed) =
            if o.mute { (&mut self.ip_mutes, &self.listed_mutes) } else { (&mut self.ip_bans, &self.listed_bans) };
        list.remove_for_good();
        for host in listed.iter() {
            list.put(host, -1);
        }
    }

    /// The file's rewrite for a ban or mute for good or a lift, on the calling thread, and what it did to the list;
    /// in a deployment this world's copy of the store's list changes in the file's place.
    fn rewrite(&mut self, w: &dyn World, mute: bool, host: &str, until: i64) -> Listed {
        let (name, temp) = if mute { (MUTE_FILE, MUTE_TEMP_FILE) } else { (BAN_FILE, BAN_TEMP_FILE) };
        let held = if mute { &self.ip_mutes } else { &self.ip_bans }.get(host);
        let listed = if mute { &mut self.listed_mutes } else { &mut self.listed_bans };
        let is_host = |line: &str| key(string::trim(line)) == host;
        // A host held for a while and made for good is listed too, so a reload holds it still, a deliberate deviation (design §2, D-sanction-reach).
        let add = until == -1
            && (held.is_none()
                || held == Some(0)
                || !(if self.shared.is_some() {
                    listed.contains(&host.to_string())
                } else {
                    self.lists.as_ref().is_some_and(|lists| lists.has(name, &is_host))
                }));
        let lift = until == 0 && held.is_some_and(|h| h != 0);
        let change = if add {
            Listed::Added
        } else if lift {
            Listed::Removed
        } else {
            Listed::Untouched
        };
        if self.shared.is_some() {
            match change {
                Listed::Added => {
                    listed.add(host.to_string());
                }
                Listed::Removed => {
                    listed.remove(&host.to_string());
                }
                Listed::Untouched => {}
            }
            return change;
        }
        let lists = self.lists.as_ref().expect("a world on its own loads its lists from its data root");
        let done = if add {
            lists.append(name, temp, host)
        } else if lift {
            lists.without(name, temp, &is_host)
        } else {
            Ok(())
        };
        if let Err(e) = done {
            w.line(&format!("could not rewrite {}: {e}", lists.path(name)));
        }
        change
    }

    /// `clearAllIpBans` (RSCPacketFilter.java:716-727): every IP ban forgotten, `ipbans.txt` left as it is, so the
    /// bans for good come back at the next reload or boot; how many there were. In a deployment every world forgets
    /// its own and the store holds none, so a world that boots holds none either; the store's list stays for the
    /// reloads.
    pub fn clear_all_ip_bans(&mut self) -> usize {
        let size = self.ip_bans.len();
        self.ip_bans.clear();
        if let Some(shared) = &mut self.shared {
            let f = shared.told(StaffOrder::IpSanctionsCleared(IpSanctionsCleared { mute: false, version: 0 }));
            written(&self.write, f, "an IP sanction");
        }
        size
    }

    /// `clearAllIpMutes` (RSCPacketFilter.java:732-743): the same for the IP mutes.
    pub fn clear_all_ip_mutes(&mut self) -> usize {
        let size = self.ip_mutes.len();
        self.ip_mutes.clear();
        if let Some(shared) = &mut self.shared {
            let f = shared.told(StaffOrder::IpSanctionsCleared(IpSanctionsCleared { mute: true, version: 0 }));
            written(&self.write, f, "an IP sanction");
        }
        size
    }

    /// `cleanIdleConnections(host)` (RSCPacketFilter.java:533-560): the host's connections that no player online
    /// from it holds taken off its list, which nothing else reads (the connection counts are apart, :496-498); how
    /// many.
    pub fn clean_idle_connections(&mut self, host: &str) -> usize {
        let Some(held) = self.connections.get_mut(&host.to_string()) else { return 0 };
        if held.is_empty() {
            return 0;
        }
        let online = (self.logged_in_connections)(host);
        let before = held.len();
        held.retain(|c| online.contains(c));
        before - held.len()
    }

    /// `isHostIpMuted` (RSCPacketFilter.java:335-343): muted until a wall time not yet passed, or for good; never an
    /// admin's host.
    pub fn is_host_ip_muted(&self, w: &dyn World, host: &str) -> bool {
        if self.is_host_admin(host) {
            return false;
        }
        self.ip_mutes.get(host).is_some_and(|until| until >= w.wall_time() || until == -1)
    }

    /// `getIpBans`: the hosts banned and until when, the map itself as upstream hands it out.
    pub fn ip_bans(&mut self) -> &mut Holds {
        &mut self.ip_bans
    }

    /// `getIpMutes`: the hosts muted and until when, the map itself as upstream hands it out.
    pub fn ip_mutes(&mut self) -> &mut Holds {
        &mut self.ip_mutes
    }

    /// Until when (wall ms) `host` is muted, -1 for good; none for no mute: the mute its key holds ([`key`]).
    pub fn ip_mute_of(&self, host: &str) -> Option<i64> {
        self.ip_mutes.get(host)
    }

    /// `getPlayersCount`: the players logged in from the host.
    pub fn players_count(&self, host: &str) -> usize {
        self.logged_in.get(&host.to_string()).map_or(0, HashSet::len)
    }

    /// `addLoggedInPlayer`: a login validated (LoginRequest.java:289).
    pub fn add_logged_in_player(&mut self, host: &str, username_hash: i64) {
        if self.logged_in.compute_if_absent(host.to_string(), |_| HashSet::new()).add(username_hash) {
            (self.logged_in_counted)(host, 1);
        }
    }

    /// `removeLoggedInPlayer`: a player left (PlayerSaveRequest.java:63, World.java:893).
    pub fn remove_logged_in_player(&mut self, host: &str, username_hash: i64) {
        if self.logged_in.get_mut(&host.to_string()).is_some_and(|s| s.remove(&username_hash)) {
            (self.logged_in_counted)(host, -1);
        }
    }

    /// `recalculateLoggedInCounts` (RSCPacketFilter.java:744-774): each host's players dropped that `online_from`
    /// does not find online from it; the number of hosts any was dropped from.
    pub fn recalculate_logged_in(&mut self, online_from: &dyn Fn(i64, &str) -> bool) -> usize {
        let mut fixed = 0;
        let hosts: Vec<String> = self.logged_in.keys().cloned().collect();
        for host in hosts {
            let players = self.logged_in.get_mut(&host).expect("a key of the map");
            let before = players.len();
            players.retain(|h| online_from(*h, &host));
            let after = players.len();
            if after != before {
                fixed += 1;
                (self.logged_in_counted)(&host, after as i32 - before as i32);
            }
        }
        fixed
    }

    /// The hosts banned now, for a test.
    pub fn banned_hosts(&self, w: &dyn World) -> Vec<String> {
        self.ip_bans.iter().filter(|(h, _)| self.is_host_ip_banned(w, h)).map(|(h, _)| h.clone()).collect()
    }

    fn flood_ban_ms(&self) -> i64 {
        i64::from(self.config.game.network_flood_ip_ban_minutes) * 60 * 1000
    }

    /// `getConnectionsPerSecond` (reference RSCPacketFilter.java:624-644): the host's connections in the last
    /// second.
    pub fn connections_per_second(&mut self, w: &dyn World, host: &str) -> i32 {
        recent(self.connection_attempts.get_mut(&host.to_string()), w.game_time(), SECOND)
    }

    /// `getConnectionCount` (reference RSCPacketFilter.java:670-674): the host's connections open.
    pub fn connection_count(&self, host: &str) -> i32 {
        self.connection_counts.get(&host.to_string()).copied().unwrap_or(0)
    }
}

/// Why `host` is never banned or muted ([`client_addresses::relatable`]): it names no host, or, under
/// `public_clients_only`, it is not public, which only an operator-local account's session has:
/// a deliberate deviation (design §2, D-related-addresses).
fn unsanctionable(host: &str) -> &'static str {
    if client_addresses::relatable(host, false) {
        "not a public address (public_clients_only)"
    } else {
        "an address that names no host"
    }
}

impl PacketFilter {
    /// Whether a flood's ban would add nothing: its host is banned already, for a while or for good, so its ban is
    /// neither written again nor handed on to every world, nor a ban for good cut short.
    /// A deliberate deviation (design §2, D-flood-ban-once).
    fn flood_banned(&self, w: &dyn World, host: &str) -> bool {
        self.is_host_ip_banned(w, host)
    }
}
