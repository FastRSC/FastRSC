//! The packet filter and the address rules against the Java server's: `FilterVectorsTest` made `vectors/filter.txt`
//! and `vectors/addresses.txt` from `PacketFilter` and `ClientAddresses`, and each line here is made again and
//! compared.

use fastrsc_addresses::client_addresses::{self, ClientAddresses};
use fastrsc_addresses::trusted::{self, ProxyProtocol, Resolved, TrustedPeers};
use fastrsc_server::net::disk_lists::DiskLists;
use fastrsc_server::net::packet_filter::{self, Held, Holds, PacketFilter, Shared, Times, World};
use fastrsc_server::persist::Completion;
use fastrsc_server::social::staff_order::{IpSanctioned, IpSanctionsCleared, IpSanctionsReloaded, Listed, StaffOrder};
use fastrsc_world::config::{ConfSettings, ConfigParser};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

fn lines(name: &str) -> Vec<Vec<String>> {
    let path = format!("{}/tests/vectors/{}.txt", env!("CARGO_MANIFEST_DIR"), name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.lines().map(|l| l.split('\t').map(str::to_string).collect()).collect()
}

fn hex(s: &str) -> String {
    if s.is_empty() { "\"\"".to_string() } else { s.bytes().map(|b| format!("{b:02x}")).collect() }
}

fn opt_hex(s: Option<&str>) -> String {
    s.map_or("-".to_string(), hex)
}

fn text(field: &str) -> String {
    if field == "\"\"" {
        return String::new();
    }
    let bytes: Vec<u8> =
        (0..field.len()).step_by(2).map(|i| u8::from_str_radix(&field[i..i + 2], 16).expect("hex")).collect();
    String::from_utf8(bytes).expect("UTF-8")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("filter-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

#[derive(Default)]
struct Clocks {
    game: Cell<i64>,
    wall: Cell<i64>,
    logged: Rc<RefCell<Vec<String>>>,
    max_per_ip: i32,
    max_per_second: i32,
}

impl World for Clocks {
    fn game_time(&self) -> i64 {
        self.game.get()
    }
    fn wall_time(&self) -> i64 {
        self.wall.get()
    }
    fn line(&self, s: &str) {
        self.logged.borrow_mut().push(s.to_string());
    }
    fn max_connections_per_ip(&self) -> i32 {
        self.max_per_ip
    }
    fn max_connections_per_second(&self) -> i32 {
        self.max_per_second
    }
}

/// A deployment that writes down what it is told, and holds every host as `stored` says.
struct Told {
    logged: Rc<RefCell<Vec<String>>>,
    stored: Rc<Cell<i64>>,
}

fn listed(l: Listed) -> &'static str {
    match l {
        Listed::Added => "ADDED",
        Listed::Removed => "REMOVED",
        Listed::Untouched => "UNTOUCHED",
    }
}

impl Shared for Told {
    fn changed(&mut self, o: IpSanctioned) -> Completion<()> {
        self.logged.borrow_mut().push(format!(
            "changed {} {} {} {} {} {}",
            o.mute,
            o.host,
            o.until,
            listed(o.list),
            o.version,
            o.world
        ));
        Completion::done(())
    }

    fn told(&mut self, o: StaffOrder) -> Completion<()> {
        let record = match o {
            StaffOrder::IpSanctionsCleared(c) => format!("IpSanctionsCleared[mute={}, version={}]", c.mute, c.version),
            StaffOrder::IpSanctionsReloaded(r) => {
                format!("IpSanctionsReloaded[mute={}, version={}]", r.mute, r.version)
            }
            StaffOrder::IpSanctioned(_) => panic!("a host's change is told by changed"),
            _ => panic!("an order the packet filter never tells"),
        };
        self.logged.borrow_mut().push(format!("told {record}"));
        Completion::done(())
    }

    fn stored(&mut self, mute: bool, host: &str, then: Box<dyn FnOnce(i64) + Send>) {
        self.logged.borrow_mut().push(format!("stored {mute} {host}"));
        then(self.stored.get());
    }
}

fn holds(h: &Holds) -> String {
    let mut s = String::from("[");
    for (host, until) in h.iter() {
        s.push_str(&format!("{host}={until},"));
    }
    s.push(']');
    s
}

struct Script {
    root: PathBuf,
    w: Clocks,
    f: PacketFilter,
    stored: Rc<Cell<i64>>,
}

impl Script {
    fn new(name: &str, keys: &str) -> Script {
        let root = scratch(name);
        let mut conf = BTreeMap::new();
        if keys != "-" {
            for pair in keys.split(',') {
                let (k, v) = pair.split_once('=').expect("key=value");
                conf.insert(k.to_string(), v.to_string());
            }
        }
        let config = ConfigParser::parse(&ConfSettings::empty().r#override(&conf), &root, name).expect("the conf");
        let w = Clocks {
            max_per_ip: config.game.max_connections_per_ip,
            max_per_second: config.game.max_connections_per_second,
            ..Clocks::default()
        };
        Script { root, w, f: PacketFilter::new(Arc::new(config)), stored: Rc::new(Cell::new(0)) }
    }

    /// The step's answer, `-` for none.
    fn step(&mut self, op: &str, a: &[String]) -> String {
        let (w, f) = (&self.w, &mut self.f);
        let int = |i: usize| a[i].parse::<i64>().expect("a number");
        let ordinal = |i: usize| a[i].parse::<u32>().expect("an ordinal");
        let flag = |i: usize| a[i] == "true";
        let s = |i: usize| text(&a[i]);
        let none = || "-".to_string();
        match op {
            "clock" => {
                w.game.set(int(0));
                w.wall.set(int(1));
                none()
            }
            "load" => {
                f.load(w, Box::new(DiskLists::new(self.root.clone())));
                none()
            }
            "file" => match std::fs::read_to_string(self.root.join(s(0))) {
                Ok(content) => hex(&content),
                Err(_) => none(),
            },
            "write" => {
                std::fs::write(self.root.join(s(0)), s(1)).expect("the file is written");
                none()
            }
            "admit" => f.admit(w, ordinal(0), &s(1)).to_string(),
            "connection" => f.should_allow_connection(w, ordinal(0), &s(1), flag(2)).to_string(),
            "packet" => f.should_allow_packet(w, ordinal(0), &s(1), flag(2)).to_string(),
            "remove" => {
                f.remove_connection(ordinal(0), &s(1));
                none()
            }
            "forget" => {
                f.forget(ordinal(0));
                none()
            }
            "playergone" => {
                f.remove_player_connection(ordinal(0));
                none()
            }
            "login" => f.should_allow_login(w, &s(0), flag(1)).to_string(),
            "read" => f.login_read_allowed(w, &s(0)).to_string(),
            "reads" => {
                f.login_reads_per_second = int(0) as i32;
                none()
            }
            "guess" => {
                f.add_password_attempt(w, &s(0));
                none()
            }
            "guesses" => f.password_attempts(w, &s(0)).to_string(),
            "exceeded" => f.guesses_exceeded(w, &s(0), flag(1)).to_string(),
            "accountguess" => {
                f.add_account_guess(w, int(0));
                none()
            }
            "accountguesses" => {
                let g = f.guesses(w, &s(0), int(1));
                format!("{} {} {}", g.host_over, g.account_waits, g.refuse(flag(2), Some(&s(3))))
            }
            "accounts" => f.accounts_held().to_string(),
            "admin" => {
                f.add_admin_host(&s(0));
                none()
            }
            "ban" => {
                f.ip_ban_host(w, &s(0), int(1), &s(2));
                none()
            }
            "mute" => {
                f.ip_mute_host(w, &s(0), int(1), &s(2));
                none()
            }
            "banned" => f.is_host_ip_banned(w, &s(0)).to_string(),
            "muted" => f.is_host_ip_muted(w, &s(0)).to_string(),
            "muteof" => f.ip_mute_of(&s(0)).map_or_else(none, |u| u.to_string()),
            "sweep" => {
                f.sweep(w);
                none()
            }
            "held" => format!("{} {}", f.hosts_held(), f.connections_held()),
            "rates" => format!("{} {}", f.connections_per_second(w, &s(0)), f.connection_count(&s(0))),
            "playerin" => {
                f.add_logged_in_player(&s(0), int(1));
                none()
            }
            "playerout" => {
                f.remove_logged_in_player(&s(0), int(1));
                none()
            }
            "players" => f.players_count(&s(0)).to_string(),
            "recalculate" => f.recalculate_logged_in(&|hash, _host| hash % 2 == 0).to_string(),
            "idle" => f.clean_idle_connections(&s(0)).to_string(),
            "reloadbans" => {
                f.reload_ip_bans(w);
                none()
            }
            "reloadmutes" => {
                f.reload_ip_mutes(w);
                none()
            }
            "clearbans" => f.clear_all_ip_bans().to_string(),
            "clearmutes" => f.clear_all_ip_mutes().to_string(),
            "holds" => {
                let banned = f.banned_hosts(w).join(", ");
                format!("{} {} [{banned}]", holds(f.ip_bans()), holds(f.ip_mutes()))
            }
            "has" => {
                format!("{} {}", f.ip_bans().contains_key(&s(0)), f.ip_mutes().get_or_default(&s(0), 7))
            }
            "public" => {
                f.public_only = flag(0);
                none()
            }
            "network" => hex(&packet_filter::network(&s(0))),
            "loadshared" => {
                let host = |h: &str, until: i64| (h.to_string(), until);
                let bans = Held {
                    held: vec![
                        host("10.3.0.1", -1),
                        host("10.3.0.2", 7_100_000),
                        host("2a01:4f8:1:2a17:0:0:0:0", -1),
                        host("2a01:4f8:1:2a18:0:0:0:0", 7_100_000),
                    ],
                    list: vec!["10.3.0.1".to_string(), "10.3.0.9".to_string()],
                    version: 5,
                };
                let mutes = Held { held: vec![host("10.3.0.3", 7_050_000)], list: Vec::new(), version: 0 };
                let told = Told { logged: w.logged.clone(), stored: self.stored.clone() };
                f.load_shared(w, bans, mutes, Box::new(told));
                none()
            }
            "elsewhere" => {
                let list = match s(3).as_str() {
                    "ADDED" => Listed::Added,
                    "REMOVED" => Listed::Removed,
                    _ => Listed::Untouched,
                };
                let o = IpSanctioned { mute: flag(0), host: s(1), until: int(2), list, version: int(4), world: 0 };
                f.sanctioned_elsewhere(&o).to_string()
            }
            "reloadedelsewhere" => {
                f.reloaded_elsewhere(&IpSanctionsReloaded { mute: flag(0), version: int(1) });
                none()
            }
            "clearedelsewhere" => {
                f.cleared_elsewhere(&IpSanctionsCleared { mute: flag(0), version: int(1) });
                none()
            }
            "reach" => {
                self.stored.set(int(2));
                let got = Arc::new(Mutex::new(None));
                let put = got.clone();
                f.held_for_reach(flag(0), &s(1), Box::new(move |v| *put.lock().unwrap() = Some(v)));
                got.lock().unwrap().expect("the reach is answered").to_string()
            }
            other => panic!("no step {other}"),
        }
    }
}

#[test]
fn the_packet_filter_answers_logs_and_writes_as_javas() {
    let all = lines("filter");
    let mut script: Option<Script> = None;
    let mut steps = 0;
    let mut cases = 0;
    let mut expected: VecDeque<String> = VecDeque::new();
    let check_logged = |script: &Option<Script>, expected: &mut VecDeque<String>, at: usize| {
        if let Some(s) = script {
            let prefix = format!("{}/", s.root.display());
            let logged: Vec<String> = s.w.logged.borrow_mut().drain(..).map(|l| l.replace(&prefix, "")).collect();
            let want: Vec<String> = expected.drain(..).collect();
            assert_eq!(want, logged, "the lines logged before line {}", at + 1);
        }
    };
    for (at, f) in all.iter().enumerate() {
        match f[0].as_str() {
            "l" => {
                expected.push_back(text(&f[1]));
                continue;
            }
            "case" => {
                check_logged(&script, &mut expected, at);
                script = Some(Script::new(&f[1], &f[2]));
                cases += 1;
            }
            "times" => {
                check_logged(&script, &mut expected, at);
                let mut times = Times::default();
                for (step, entry) in f[2..].iter().enumerate() {
                    let n: Vec<i64> = entry.split(' ').map(|v| v.parse().expect("a number")).collect();
                    for _ in 0..n[1] {
                        times.add(n[0]);
                    }
                    assert_eq!(n[4], i64::from(times.recent(n[2], n[3])), "seed {}, step {step}", f[1]);
                }
            }
            op => {
                check_logged(&script, &mut expected, at);
                let eq = f.iter().position(|x| x == "=").expect("an answer");
                let got = script.as_mut().expect("a case").step(op, &f[1..eq]);
                assert_eq!(f[eq + 1], got, "line {}: {}", at + 1, f.join(" "));
                steps += 1;
            }
        }
    }
    check_logged(&script, &mut expected, all.len());
    assert_eq!(6, cases);
    assert_eq!(431, steps);
}

fn rules(f: &[String]) -> Result<ClientAddresses, client_addresses::Refused> {
    ClientAddresses::of(&text(&f[1]), &text(&f[2]), &text(&f[3]), f[4] == "true", &text(&f[5]))
}

fn protocol(p: ProxyProtocol) -> &'static str {
    match p {
        ProxyProtocol::Off => "OFF",
        ProxyProtocol::Optional => "OPTIONAL",
        ProxyProtocol::Required => "REQUIRED",
    }
}

#[test]
fn the_address_rules_read_as_javas() {
    let all = lines("addresses");
    assert!(all.len() > 500);
    let mut current: Option<ClientAddresses> = None;
    for (at, f) in all.iter().enumerate() {
        let made: Vec<String> = match f[0].as_str() {
            "rules" => match rules(f) {
                Err(e) => {
                    current = None;
                    vec!["refused".to_string(), hex(&e.0)]
                }
                Ok(r) => {
                    let made = vec![
                        "ok".to_string(),
                        r.trusted.len().to_string(),
                        hex(&r.headers.join(" ")),
                        protocol(r.proxy_protocol).to_string(),
                        hex(&r.operator_local.join("|")),
                        r.on().to_string(),
                    ];
                    current = Some(r);
                    assert_eq!(f[6..].to_vec(), made, "line {}", at + 1);
                    continue;
                }
            },
            "resolve" => {
                let r = current.as_ref().expect("rules");
                let peer = trusted::literal(&text(&f[1])).expect("a peer");
                let sent: Vec<(String, String)> = f[6..].chunks(2).map(|c| (text(&c[0]), text(&c[1]))).collect();
                let header = |name: &str| sent.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
                let (kind, detail) = match r.resolve(peer, &header) {
                    Resolved::Client(a) => ("client", trusted::host_address(a)),
                    Resolved::Refused(why) => ("refused", hex(&why)),
                };
                let made = vec![r.trusts(peer).to_string(), r.admits(peer).to_string(), kind.to_string(), detail];
                assert_eq!(f[2..6].to_vec(), made, "line {}", at + 1);
                continue;
            }
            "standing" => {
                let r = current.as_ref().expect("rules");
                let standing = match r.standing(&text(&f[1]), &text(&f[2])) {
                    client_addresses::Standing::Recorded => "RECORDED",
                    client_addresses::Standing::OperatorLocal => "OPERATOR_LOCAL",
                    client_addresses::Standing::Refused => "REFUSED",
                };
                let made = vec![standing.to_string(), r.is_operator_local(&text(&f[2])).to_string()];
                assert_eq!(f[3..].to_vec(), made, "line {}", at + 1);
                continue;
            }
            "read" => {
                let n: usize = f[1].parse().expect("a count");
                let keys: BTreeMap<String, String> =
                    f[2..2 + 2 * n].chunks(2).map(|c| (c[0].clone(), text(&c[1]))).collect();
                let made = match ClientAddresses::read(|k| keys.get(k).map(String::as_str)) {
                    Err(e) => vec!["refused".to_string(), hex(&e.0)],
                    Ok(r) => vec![
                        "ok".to_string(),
                        r.trusted.len().to_string(),
                        hex(&r.headers.join(" ")),
                        protocol(r.proxy_protocol).to_string(),
                        r.public_only.to_string(),
                        hex(&r.operator_local.join("|")),
                        (r == ClientAddresses::none()).to_string(),
                    ],
                };
                assert_eq!(f[2 + 2 * n..].to_vec(), made, "line {}", at + 1);
                continue;
            }
            "form" => {
                let s = text(&f[1]);
                let held = client_addresses::held(&s);
                vec![
                    client_addresses::hop(&s).map_or("-".to_string(), trusted::host_address),
                    opt_hex(client_addresses::canonical(&s).as_deref()),
                    opt_hex(client_addresses::sanction_key(&s).as_deref()),
                    client_addresses::relatable(&s, false).to_string(),
                    client_addresses::relatable(&s, true).to_string(),
                    client_addresses::is_public(&s).to_string(),
                    held.len().to_string(),
                    hex(held.first().expect("a host")),
                    hex(held.last().expect("a host")),
                    hex(&packet_filter::key(&s)),
                ]
            }
            "same" => vec![client_addresses::same_hold(&text(&f[1]), &text(&f[2])).to_string()],
            other => panic!("no line {other}"),
        };
        let from = match f[0].as_str() {
            "rules" => 6,
            "form" => 2,
            _ => 3,
        };
        assert_eq!(f[from..].to_vec(), made, "line {}: {:?}", at + 1, text(&f[1]));
    }
}
