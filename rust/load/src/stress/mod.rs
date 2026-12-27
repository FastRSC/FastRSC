//! `fastrsc-stress`: load-test bots that play as players do, each over the path a player's launcher takes: a bot link of
//! its own to its realm's endpoint, signed in with its account's session token, its character opened as a channel of
//! the custom client's family (docs/bot-transport.md §12, docs/launcher-tunnel.md §6). Each account holds one fixed job
//! of hbj's `StressMain` plans ([`jobs`]) for as long as it is wanted, and logs in again when its link ends. One
//! process: the bots are tasks on a few threads, sharing each realm's world image, atlas and rules.
//!
//! ```text
//! fastrsc-stress --plan <tsv> --tokens <tsv> --realms <name>=<data root>:<conf>:<world>+<world>…,…
//!     [--control <file>] [--knobs <file>] [--threads 2] [--logins-per-second 20] [--status-seconds 30]
//!     [--csv <file>] [--zstd-window 0] [--version 10010] [--read-buffer 4096] [--dump <dir> --dump-bots 8]
//! ```
//!
//! - The plan: `account<TAB>job<TAB>bank<TAB>url<TAB>world` a line (hbj's `StressPlan`; the bank is not read), the url
//!   the realm's bot link: `ws://host:port/ws/<name>` (the endpoint's WebSocket, as the launcher's tunnel opens it) or
//!   `tcp://host:port` (the bot transport's port). The lines are taken by turns from each world, so any first N of
//!   them spread over the worlds as the plan does.
//! - The tokens: `account<TAB>token` a line, each account's own session token (`fastrsc-accounts … tokens`).
//! - The control file's first line is how many of the plan's bots are wanted online, read every 2 s; without one,
//!   all. Fewer than are online log the rest out.
//! - The knobs file: `name=value` lines, the stressors' packets a tick (`spam-shop=2`) and `chat-rate` (100: a chat
//!   line every 30 to 120 s a bot), read every 5 s.
//! - `--client-addresses A.B.C.D` names each bot's client as the endpoint's tunnel does a player's (the realm's
//!   `client_address_headers`, CF-Connecting-IP): the address that many past A.B.C.D the bot's place is, one bot each,
//!   so each is a player of its own address, held to the per-address caps as one is. Needed where the realm takes
//!   only public clients and the link goes to the endpoint the tunnel serves.
//! - `--zstd-window N` (10 to 20) offers zstd with that window, as a launcher off the server's machine does; 0 (the
//!   default) offers none, as one on the server's machine does.
//! - `--dump <dir>` writes the first `--dump-bots` (8) bots' compressed streams, decoded, to `<dir>`, a file a
//!   session (`<bot>-<name>.link`): the bytes a link's compressor took, to measure it on.
//! - Every `--status-seconds` a line a world and one for the process: bots wanted, online and opening; logins,
//!   refusals, links ended and lost since the last line; the share of the online bots' ticks that came and were
//!   acted on; the CPU and memory the process used. `--csv` gets the same as a row a world.

pub mod jobs;
mod link;

use crate::act::Job;
use crate::atlas::Atlas;
use crate::bench;
use crate::error::{Error, Res};
use crate::mix::Plan;
use crate::population::{Population, Rules};
use fastrsc_java::SplittableRandom;
use fastrsc_world::WorldImage;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU64, AtomicUsize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A world's counters, written by its bots' tasks.
#[derive(Default)]
pub struct Stats {
    pub online: AtomicI64,
    pub opening: AtomicI64,
    pub logins: AtomicU64,
    pub ticks: AtomicU64,
    pub acts: AtomicU64,
    pub act_nanos: AtomicU64,
    pub bytes_in: AtomicU64,
    pub bytes_out: AtomicU64,
    pub messages_in: AtomicU64,
    pub messages_out: AtomicU64,
    pub deaths: AtomicU64,
    pub logouts: AtomicU64,
    /// Refusals by OPENED's status and code; link ends by ERROR's code or 100 + CLOSED's reason; losses by why.
    pub refused: Mutex<BTreeMap<(u8, u8), u64>>,
    pub ended: Mutex<BTreeMap<u64, u64>>,
    pub lost: Mutex<BTreeMap<String, u64>>,
}

/// One world of the plan: where its link goes and what its bots share.
pub struct World {
    pub number: i32,
    pub realm: String,
    pub url: String,
    pub addr: String,
    pub ws: bool,
    pub tick_ms: i32,
    pub pop: Population,
    pub limits: Vec<u8>,
    pub stats: Stats,
}

/// One bot: its account, its world, its job.
pub struct Bot {
    /// Its place in the order the bots come online.
    pub number: i32,
    pub name: String,
    pub token: String,
    pub uid: i64,
    pub world: usize,
    pub world_number: i32,
    pub plan: Plan,
    pub job: Job,
}

pub struct Global {
    pub worlds: Vec<World>,
    pub target: AtomicUsize,
    pub stopping: AtomicBool,
    pub levels: Vec<i32>,
    pub version: i32,
    pub client_base: Option<u32>,
    pub zstd_window: u8,
    pub read_buffer: usize,
    /// `--dump <dir>`: the first `--dump-bots` bots' streams, decoded, a file a session.
    pub dump: Option<std::path::PathBuf>,
    pub dump_bots: u32,
    pub chat_rate: AtomicI32,
    next_login: Mutex<Instant>,
    login_gap: Duration,
    /// The scheduler's lateness, the most in each status interval, in microseconds.
    lag_max_us: AtomicU64,
}

impl Global {
    pub fn wanted(&self, bot: &Bot) -> bool {
        !self.stopping.load(Relaxed) && (bot.number as usize) < self.target.load(Relaxed)
    }
}

fn options(args: &[String]) -> Res<HashMap<String, String>> {
    let mut o = HashMap::new();
    let mut i = 0;
    while i < args.len() {
        let k = args[i].strip_prefix("--").ok_or_else(|| Error(format!("not an option: {}", args[i])))?;
        let v = args.get(i + 1).ok_or_else(|| Error(format!("--{k} needs a value")))?;
        o.insert(k.to_string(), v.clone());
        i += 2;
    }
    Ok(o)
}

fn tsv(path: &Path) -> Res<Vec<Vec<String>>> {
    let text = std::fs::read_to_string(path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
    Ok(text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect())
}

/// `ws://host:port/…` or `tcp://host:port`: the address to connect to, and whether it is a WebSocket.
fn endpoint(url: &str) -> Res<(String, bool)> {
    let (ws, rest) = if let Some(r) = url.strip_prefix("ws://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("tcp://") {
        (false, r)
    } else {
        return Err(Error(format!("a link is ws:// or tcp:// on this machine, not {url}")));
    };
    let host = rest.split('/').next().unwrap_or(rest);
    if !host.contains(':') {
        return Err(Error(format!("{url} names no port")));
    }
    Ok((host.to_string(), ws))
}

struct RealmSpec {
    root: PathBuf,
    conf: String,
    worlds: Vec<i32>,
}

fn realms(spec: &str) -> Res<BTreeMap<String, RealmSpec>> {
    let mut out = BTreeMap::new();
    for part in spec.split(',') {
        let (name, rest) =
            part.split_once('=').ok_or_else(|| Error(format!("a realm is name=root:conf:worlds: {part}")))?;
        let p: Vec<&str> = rest.split(':').collect();
        if p.len() != 3 {
            return Err(Error(format!("a realm is name=root:conf:worlds: {part}")));
        }
        let worlds = p[2].split('+').map(|w| w.parse::<i32>()).collect::<Result<Vec<_>, _>>()?;
        out.insert(name.to_string(), RealmSpec { root: PathBuf::from(p[0]), conf: p[1].to_string(), worlds });
    }
    Ok(out)
}

/// The plan's lines, taken by turns from each world in the order the worlds first appear.
fn interleave(lines: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let mut order: Vec<String> = Vec::new();
    let mut by: HashMap<String, std::collections::VecDeque<Vec<String>>> = HashMap::new();
    for l in lines {
        let w = l.get(4).cloned().unwrap_or_default();
        if !by.contains_key(&w) {
            order.push(w.clone());
        }
        by.entry(w).or_default().push_back(l);
    }
    let mut out = Vec::new();
    loop {
        let mut any = false;
        for w in &order {
            if let Some(l) = by.get_mut(w).and_then(|q| q.pop_front()) {
                out.push(l);
                any = true;
            }
        }
        if !any {
            return out;
        }
    }
}

fn uid(name: &str) -> i64 {
    let mut h: i64 = 1_125_899_906_842_597;
    for b in name.bytes() {
        h = h.wrapping_mul(31).wrapping_add(i64::from(b));
    }
    h
}

pub fn main(args: &[String]) -> Res<()> {
    let o = options(args)?;
    let get = |k: &str| o.get(k).cloned().ok_or_else(|| Error(format!("--{k} is required")));
    let plan = interleave(tsv(Path::new(&get("plan")?))?);
    let tokens: HashMap<String, String> = tsv(Path::new(&get("tokens")?))?
        .into_iter()
        .filter(|l| l.len() >= 2)
        .map(|l| (l[0].clone(), l[1].clone()))
        .collect();
    let specs = realms(&get("realms")?)?;
    let num = |k: &str, d: i64| -> Res<i64> { Ok(o.get(k).map(|v| v.parse::<i64>()).transpose()?.unwrap_or(d)) };
    let threads = num("threads", 2)? as usize;
    let rate = num("logins-per-second", 20)?.max(1);
    let status_every = num("status-seconds", 30)?.max(1) as u64;
    let zstd_window = num("zstd-window", 0)? as u8;
    if zstd_window != 0 && !(10..=20).contains(&zstd_window) {
        return Err(Error("--zstd-window is 0 or 10 to 20".into()));
    }
    let version = num("version", 10010)? as i32;
    let read_buffer = num("read-buffer", 4096)? as usize;
    let dump = o.get("dump").map(std::path::PathBuf::from);
    let dump_bots = num("dump-bots", 8)? as u32;
    let client_base = o
        .get("client-addresses")
        .map(|a| a.parse::<std::net::Ipv4Addr>().map(u32::from))
        .transpose()
        .map_err(|e| Error(format!("--client-addresses: {e}")))?;

    // Each realm's image, atlas, jobs and rules, then each world's population on them.
    let mut knobs = jobs::Knobs::default();
    let mut worlds: Vec<World> = Vec::new();
    let mut world_index: HashMap<i32, usize> = HashMap::new();
    let mut realm_jobs: HashMap<String, HashMap<String, (Plan, Job)>> = HashMap::new();
    let mut skipped: BTreeMap<String, u64> = BTreeMap::new();
    for (name, spec) in &specs {
        let started = Instant::now();
        let config = bench::config(&spec.root, &spec.conf)?;
        let image = Arc::new(WorldImage::build(&spec.root, &config)?);
        let mut atlas = Atlas::new(image.clone());
        let mut made = HashMap::new();
        let mut failed = std::collections::HashSet::new();
        for l in &plan {
            let Some(w) = l.get(4).and_then(|w| w.parse::<i32>().ok()) else { continue };
            if !spec.worlds.contains(&w) || made.contains_key(&l[1]) || failed.contains(&l[1]) {
                continue;
            }
            match jobs::job(&mut atlas, &mut knobs, &l[1]) {
                Some(j) => {
                    made.insert(l[1].clone(), j);
                }
                None => {
                    println!("stress: realm {name}: no site for job {}", l[1]);
                    failed.insert(l[1].clone());
                }
            }
        }
        let atlas = Arc::new(atlas);
        let (rules, _) = bench::rules(&image, &config, atlas);
        for &w in &spec.worlds {
            let url = plan
                .iter()
                .find(|l| l.get(4).and_then(|x| x.parse::<i32>().ok()) == Some(w))
                .and_then(|l| l.get(3).cloned())
                .unwrap_or_default();
            if url.is_empty() {
                continue;
            }
            let (addr, ws) = endpoint(&url)?;
            world_index.insert(w, worlds.len());
            worlds.push(World {
                number: w,
                realm: name.clone(),
                url,
                addr,
                ws,
                tick_ms: config.game.game_tick,
                limits: rules.limitations.clone(),
                pop: Population::new(
                    "",
                    0,
                    "",
                    version,
                    num_bigint::BigUint::default(),
                    num_bigint::BigUint::default(),
                    Rules::clone_of(&rules),
                    None,
                ),
                stats: Stats::default(),
            });
        }
        println!("stress: realm {name}: {} jobs made in {} ms", made.len(), started.elapsed().as_millis());
        realm_jobs.insert(name.clone(), made);
    }

    let mut bots: Vec<Bot> = Vec::new();
    for l in &plan {
        if l.len() < 5 {
            continue;
        }
        let Ok(w) = l[4].parse::<i32>() else { continue };
        let Some(&wi) = world_index.get(&w) else { continue };
        let realm = &worlds[wi].realm;
        let Some((p, j)) = realm_jobs.get(realm).and_then(|m| m.get(&l[1])) else {
            *skipped.entry(format!("{realm}:{} (no such job here)", l[1])).or_default() += 1;
            continue;
        };
        let Some(token) = tokens.get(&l[0]) else {
            *skipped.entry("no token".into()).or_default() += 1;
            continue;
        };
        bots.push(Bot {
            number: bots.len() as i32,
            name: l[0].clone(),
            token: token.clone(),
            uid: uid(&l[0]),
            world: wi,
            world_number: w,
            plan: p.clone(),
            job: j.clone(),
        });
    }
    for (k, n) in &skipped {
        if *n > 0 {
            println!("stress: left out {n} bots: {k}");
        }
    }
    let control = o.get("control").map(PathBuf::from);
    let knobs_file = o.get("knobs").map(PathBuf::from);
    let total = bots.len();
    let g = Arc::new(Global {
        worlds,
        target: AtomicUsize::new(if control.is_some() { read_count(control.as_deref(), total) } else { total }),
        stopping: AtomicBool::new(false),
        levels: vec![99; 64],
        version,
        client_base,
        zstd_window,
        dump,
        dump_bots,
        read_buffer,
        chat_rate: AtomicI32::new(100),
        next_login: Mutex::new(Instant::now()),
        login_gap: Duration::from_nanos(1_000_000_000 / rate as u64),
        lag_max_us: AtomicU64::new(0),
    });
    println!(
        "stress: {total} bots on {} worlds, {} wanted, {threads} threads, {rate} logins a second, zstd {}",
        g.worlds.len(),
        g.target.load(Relaxed),
        if zstd_window > 0 { format!("window {zstd_window}") } else { "off".into() }
    );

    let knobs = Arc::new(knobs);
    {
        let g = g.clone();
        let knobs = knobs.clone();
        std::thread::Builder::new().name("stress control".into()).spawn(move || {
            let mut last_knobs = Instant::now() - Duration::from_secs(60);
            while !g.stopping.load(Relaxed) {
                if control.is_some() {
                    g.target.store(read_count(control.as_deref(), total), Relaxed);
                }
                if last_knobs.elapsed() >= Duration::from_secs(5) {
                    last_knobs = Instant::now();
                    if let Some(k) = &knobs_file {
                        read_knobs(k, &knobs, &g.chat_rate);
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        })?;
    }
    let csv = o.get("csv").map(PathBuf::from);
    {
        let g = g.clone();
        std::thread::Builder::new()
            .name("stress status".into())
            .spawn(move || status(&g, status_every, csv.as_deref()))?;
    }

    let rt =
        tokio::runtime::Builder::new_multi_thread().worker_threads(threads.max(1)).enable_io().enable_time().build()?;
    rt.block_on(async {
        {
            let g = g.clone();
            tokio::spawn(async move {
                let tick = Duration::from_millis(100);
                let mut expected = Instant::now() + tick;
                loop {
                    tokio::time::sleep_until(expected.into()).await;
                    let late = Instant::now().saturating_duration_since(expected).as_micros() as u64;
                    g.lag_max_us.fetch_max(late, Relaxed);
                    expected = Instant::now() + tick;
                }
            });
        }
        let mut handles = Vec::with_capacity(bots.len());
        for bot in bots {
            let g = g.clone();
            handles.push(tokio::spawn(run(g, bot)));
        }
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM");
        let mut int = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt()).expect("SIGINT");
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
        }
        println!("stress: stopping: every bot logs out");
        g.stopping.store(true, Relaxed);
        let deadline = Instant::now() + Duration::from_secs(25);
        while Instant::now() < deadline && g.worlds.iter().any(|w| w.stats.online.load(Relaxed) > 0) {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    });
    let online: i64 = g.worlds.iter().map(|w| w.stats.online.load(Relaxed)).sum();
    println!("stress: stopped, {online} still online");
    rt.shutdown_timeout(Duration::from_secs(1));
    Ok(())
}

fn read_count(control: Option<&Path>, total: usize) -> usize {
    let Some(p) = control else { return total };
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| t.lines().next().and_then(|l| l.trim().parse::<usize>().ok()))
        .map_or(0, |n| n.min(total))
}

fn read_knobs(path: &Path, knobs: &jobs::Knobs, chat_rate: &AtomicI32) {
    let Ok(text) = std::fs::read_to_string(path) else { return };
    for l in text.lines() {
        if l.starts_with('#') {
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        let Ok(v) = v.trim().parse::<i32>() else { continue };
        let k = k.trim();
        if k == "chat-rate" {
            chat_rate.store(v, Relaxed);
        } else if let Some(knob) = knobs.by_name.get(k) {
            knob.store(v, Relaxed);
        }
    }
}

/// One bot for as long as the client runs: a session whenever it is wanted, paced with the others' logins.
async fn run(g: Arc<Global>, bot: Bot) {
    let mut r = SplittableRandom::new(uid(&bot.name));
    let stats = &g.worlds[bot.world].stats;
    loop {
        if g.stopping.load(Relaxed) {
            return;
        }
        if !g.wanted(&bot) {
            tokio::time::sleep(Duration::from_millis(1000 + r.next_int_bound(1000) as u64)).await;
            continue;
        }
        let at = {
            let mut next = g.next_login.lock().expect("logins");
            let at = (*next).max(Instant::now());
            *next = at + g.login_gap;
            at
        };
        tokio::time::sleep_until(at.into()).await;
        if !g.wanted(&bot) {
            continue;
        }
        let wait = match link::session(&g, &bot, &mut r).await {
            link::End::Done => {
                stats.logouts.fetch_add(1, Relaxed);
                0
            }
            link::End::Refused(status, code, retry) => {
                *stats.refused.lock().expect("refused").entry((status, code)).or_default() += 1;
                retry.max(2000) + r.next_int_bound(3000) as u64
            }
            link::End::Ended(code) => {
                *stats.ended.lock().expect("ended").entry(code).or_default() += 1;
                3000 + r.next_int_bound(3000) as u64
            }
            link::End::Lost(why) => {
                let why: String = why.chars().take(48).collect();
                *stats.lost.lock().expect("lost").entry(why).or_default() += 1;
                3000 + r.next_int_bound(3000) as u64
            }
        };
        if wait > 0 {
            tokio::time::sleep(Duration::from_millis(wait)).await;
        }
    }
}

fn proc_cpu_ticks() -> u64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/stat") else { return 0 };
    let Some(after) = s.rsplit_once(')').map(|x| x.1) else { return 0 };
    let f: Vec<&str> = after.split_whitespace().collect();
    let ut: u64 = f.get(11).and_then(|v| v.parse().ok()).unwrap_or(0);
    let st: u64 = f.get(12).and_then(|v| v.parse().ok()).unwrap_or(0);
    ut + st
}

fn proc_status(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok()))
        })
        .unwrap_or(0)
}

fn take_map<K: Clone + Ord, V: Copy>(m: &Mutex<BTreeMap<K, V>>) -> BTreeMap<K, V> {
    std::mem::take(&mut *m.lock().expect("a map"))
}

#[derive(Default, Clone, Copy)]
struct Seen {
    logins: u64,
    ticks: u64,
    acts: u64,
    act_nanos: u64,
    bytes_in: u64,
    bytes_out: u64,
    messages_in: u64,
    messages_out: u64,
    logouts: u64,
}

fn seen(s: &Stats) -> Seen {
    Seen {
        logins: s.logins.load(Relaxed),
        ticks: s.ticks.load(Relaxed),
        acts: s.acts.load(Relaxed),
        act_nanos: s.act_nanos.load(Relaxed),
        bytes_in: s.bytes_in.load(Relaxed),
        bytes_out: s.bytes_out.load(Relaxed),
        messages_in: s.messages_in.load(Relaxed),
        messages_out: s.messages_out.load(Relaxed),
        logouts: s.logouts.load(Relaxed),
    }
}

fn status(g: &Global, every: u64, csv: Option<&Path>) {
    let hz = 100.0;
    let mut file = csv.and_then(|p| {
        let new = !p.exists();
        let f = std::fs::OpenOptions::new().create(true).append(true).open(p).ok()?;
        let mut f = std::io::BufWriter::new(f);
        if new {
            let _ = writeln!(
                f,
                "time\tworld\twanted\tonline\topening\tlogins\trefused\tended\tlost\tticks_share\tact_us\tin_kbs\tout_kbs\tin_msgs\tout_msgs\tcpu_cores\trss_mb\tthreads\tlag_max_ms"
            );
        }
        Some(f)
    });
    let mut last: Vec<Seen> = g.worlds.iter().map(|w| seen(&w.stats)).collect();
    let mut last_cpu = proc_cpu_ticks();
    let mut last_at = Instant::now();
    let mut online_sum: Vec<f64> = vec![0.0; g.worlds.len()];
    let mut samples = 0u64;
    let mut next = Instant::now() + Duration::from_secs(every);
    loop {
        std::thread::sleep(Duration::from_secs(1));
        for (i, w) in g.worlds.iter().enumerate() {
            online_sum[i] += w.stats.online.load(Relaxed) as f64;
        }
        samples += 1;
        if Instant::now() < next {
            continue;
        }
        next += Duration::from_secs(every);
        let dt = last_at.elapsed().as_secs_f64();
        last_at = Instant::now();
        let cpu = proc_cpu_ticks();
        let cores = (cpu - last_cpu) as f64 / hz / dt;
        last_cpu = cpu;
        let rss_mb = proc_status("VmRSS:") as f64 / 1024.0;
        let threads = proc_status("Threads:");
        let lag_ms = g.lag_max_us.swap(0, Relaxed) as f64 / 1000.0;
        let wanted = g.target.load(Relaxed);
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let mut total_online = 0i64;
        let mut total_ticks = 0.0;
        let mut total_expected = 0.0;
        let mut lines = Vec::new();
        for (i, w) in g.worlds.iter().enumerate() {
            let s = &w.stats;
            let now = seen(s);
            let was = last[i];
            last[i] = now;
            let online = s.online.load(Relaxed);
            total_online += online;
            let online_avg = online_sum[i] / samples.max(1) as f64;
            let expected = online_avg * dt * 1000.0 / f64::from(w.tick_ms.max(1));
            let ticks = (now.ticks - was.ticks) as f64;
            total_ticks += ticks;
            total_expected += expected;
            let share = if expected > 0.0 { ticks / expected } else { 0.0 };
            let acts = now.acts - was.acts;
            let act_us = if acts > 0 { (now.act_nanos - was.act_nanos) as f64 / acts as f64 / 1000.0 } else { 0.0 };
            let refused = take_map(&s.refused);
            let ended = take_map(&s.ended);
            let lost = take_map(&s.lost);
            let fmt = |m: String| if m.is_empty() { "-".to_string() } else { m };
            let refused_s = fmt(refused.iter().map(|((a, b), n)| format!("{a}/{b}:{n}")).collect::<Vec<_>>().join(","));
            let ended_s = fmt(ended.iter().map(|(a, n)| format!("{a}:{n}")).collect::<Vec<_>>().join(","));
            let lost_s = fmt(lost.iter().map(|(a, n)| format!("{a}:{n}")).collect::<Vec<_>>().join(","));
            let in_kbs = (now.bytes_in - was.bytes_in) as f64 / dt / 1024.0;
            let out_kbs = (now.bytes_out - was.bytes_out) as f64 / dt / 1024.0;
            let in_msgs = (now.messages_in - was.messages_in) as f64 / dt;
            let out_msgs = (now.messages_out - was.messages_out) as f64 / dt;
            lines.push(format!(
                "stress: world {} online {} opening {} | logins {} logouts {} refused {} ended {} lost {} | ticks {:.3} act {:.1} us | in {:.0} KB/s {:.0} msg/s out {:.0} KB/s {:.0} msg/s",
                w.number,
                online,
                s.opening.load(Relaxed),
                now.logins - was.logins,
                now.logouts - was.logouts,
                refused_s,
                ended_s,
                lost_s,
                share,
                act_us,
                in_kbs,
                in_msgs,
                out_kbs,
                out_msgs
            ));
            if let Some(f) = file.as_mut() {
                let _ = writeln!(
                    f,
                    "{stamp}\t{}\t{wanted}\t{online}\t{}\t{}\t{refused_s}\t{ended_s}\t{lost_s}\t{share:.4}\t{act_us:.2}\t{in_kbs:.1}\t{out_kbs:.1}\t{in_msgs:.1}\t{out_msgs:.1}\t{cores:.3}\t{rss_mb:.0}\t{threads}\t{lag_ms:.1}",
                    w.number,
                    s.opening.load(Relaxed),
                    now.logins - was.logins,
                );
            }
            online_sum[i] = 0.0;
        }
        samples = 0;
        let share = if total_expected > 0.0 { total_ticks / total_expected } else { 0.0 };
        println!(
            "stress: wanted {wanted} online {total_online} | ticks {share:.3} | cpu {cores:.2} cores, rss {rss_mb:.0} MB ({:.1} KB a bot), {threads} threads, lag max {lag_ms:.1} ms",
            if total_online > 0 { rss_mb * 1024.0 / total_online as f64 } else { 0.0 }
        );
        for l in lines {
            println!("{l}");
        }
        if let Some(f) = file.as_mut() {
            let _ = f.flush();
        }
        let _ = std::io::stdout().flush();
        if g.stopping.load(Relaxed) && total_online == 0 {
            return;
        }
    }
}
