//! `Report`: a bench's numbers per window, from the JVMs' flight recordings and the bench's `.tsv` files. Per world: its
//! ticks against its tick length (fastrsc's `fastrsc.Tick` events, by game thread), each phase, what its game thread
//! allocated and its clients received per tick. Per JVM: its CPU, resident memory, allocation, GC pauses and heap after
//! GC. Postgres's CPU, memory and I/O; the box's load; the total against four cores; what the clients did; and the game
//! threads' hot methods in the last window.

use crate::error::{Error, Res};
use crate::jformat::{self, format};
use crate::jfr::{self, Event, Frame};
use crate::population;
use crate::servers;
use fastrsc_java::format::Arg;
use fastrsc_java::string::compare_to;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub const PHASES: [&str; 8] = ["between", "events", "npcAi", "playerTicks", "global", "logouts", "updates", "cleanup"];

/// A key in Java's `String.compareTo` order, as a `TreeMap<String, _>` holds it.
#[derive(Clone, PartialEq, Eq)]
struct JKey(String);

impl Ord for JKey {
    fn cmp(&self, o: &JKey) -> Ordering {
        compare_to(&self.0, &o.0).cmp(&0)
    }
}

impl PartialOrd for JKey {
    fn partial_cmp(&self, o: &JKey) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// One world in one window.
pub struct WorldWindow {
    window: String,
    world: String,
    jvm: String,
    from: i64,
    to: i64,
    online: i32,
    bytes_in: i64,
    tick_ms: i32,
    /// The clients' logins in the window, -1 where not probed.
    logins: i64,
    ticks: Vec<i64>,
    phases: [i64; PHASES.len()],
    allocated: i64,
    flushed: i64,
    /// The game thread's jdk.ThreadCPULoad samples, user + system, each a share of all the JVM's processors.
    cpu_load: Vec<f64>,
    /// The game thread's nanoseconds on a CPU and waiting on a run queue, from schedstat.tsv; -1 when not probed.
    sched_cpu: i64,
    sched_wait: i64,
}

fn long(s: &str) -> Res<i64> {
    fastrsc_java::number::parse_long(s, 10).map_err(|e| Error(format!("{e:?}: {s}")))
}

fn int(s: &str) -> Res<i32> {
    fastrsc_java::number::parse_int(s, 10).map_err(|e| Error(format!("{e:?}: {s}")))
}

fn double(s: &str) -> Res<f64> {
    fastrsc_java::decimal::parse_double(s).map_err(|e| Error(format!("{e:?}: {s}")))
}

impl WorldWindow {
    fn new(f: &[&str]) -> Res<WorldWindow> {
        Ok(WorldWindow {
            window: f[0].to_string(),
            world: f[1].to_string(),
            jvm: f[2].to_string(),
            from: long(f[3])?,
            to: long(f[4])?,
            online: int(f[5])?,
            bytes_in: long(f[6])?,
            tick_ms: int(f[7])?,
            logins: if f.len() > 8 { long(f[8])? } else { -1 },
            ticks: Vec::new(),
            phases: [0; PHASES.len()],
            allocated: 0,
            flushed: 0,
            cpu_load: Vec::new(),
            sched_cpu: -1,
            sched_wait: -1,
        })
    }

    fn seconds(&self) -> f64 {
        (self.to - self.from) as f64 / 1000.0
    }
}

/// `HashMap<String, Integer>` counts, in Java's iteration order, which the ties of a sort by count keep.
type Counts = fastrsc_java::HashMap<String, i32>;

fn bump(m: &mut Counts, k: String) {
    m.merge(k, 1, |a, b| Some(a + b));
}

/// One JVM in one window, from its recording.
#[derive(Default)]
pub struct JvmWindow {
    pauses: Vec<i64>,
    gcs: i64,
    heap_after_gc: Vec<i64>,
    thread_alloc: HashMap<i64, [i64; 2]>,
    self_: Counts,
    inclusive: Counts,
    lines: Counts,
    samples: i32,
    /// The reference's traced polls (start, duration), its NPC passes' starts, its phases, its game thread's ids.
    runs: Vec<[i64; 2]>,
    npc_starts: Vec<i64>,
    ref_phases: [i64; PHASES.len()],
    game_threads: HashSet<i64>,
    /// Each thread's jdk.ThreadCPULoad samples (user + system), by name with digits folded to #.
    thread_load: BTreeMap<JKey, Vec<f64>>,
    /// jdk.ThreadCPULoad samples per thread id.
    thread_samples: HashMap<i64, i32>,
    /// The other threads' samples: by top frame, and inclusive.
    other_self: Counts,
    other_inclusive: Counts,
    other_samples: i32,
    /// The JVM's threads' names by OS thread id.
    os_names: HashMap<i64, String>,
}

/// Where each of the reference's traced phases counts; what is left of its tick is its players, logouts and updates.
const REFERENCE_PHASE_SLOT: [usize; 5] = [1, 2, 4, 4, 7];

/// `String.split("\t")`.
fn split(line: &str) -> Vec<&str> {
    fastrsc_java::string::split(line, '\t')
}

/// `s.replaceAll("[0-9]+", "#")`.
fn fold_digits(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_digits = false;
    for c in s.chars() {
        if c.is_ascii_digit() {
            if !in_digits {
                out.push('#');
            }
            in_digits = true;
        } else {
            out.push(c);
            in_digits = false;
        }
    }
    out
}

/// The first `n` UTF-16 units of `s` (`substring(0, n)`).
fn prefix_utf16(s: &str, n: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&units)
}

/// A `LinkedHashMap`: entries in the order their keys were first put.
struct Linked<V> {
    entries: Vec<(String, V)>,
}

impl<V> Linked<V> {
    fn new() -> Linked<V> {
        Linked { entries: Vec::new() }
    }

    fn get(&self, k: &str) -> Option<&V> {
        self.entries.iter().find(|(e, _)| e == k).map(|(_, v)| v)
    }

    fn get_mut(&mut self, k: &str) -> Option<&mut V> {
        self.entries.iter_mut().find(|(e, _)| e == k).map(|(_, v)| v)
    }

    fn put(&mut self, k: &str, v: V) {
        match self.get_mut(k) {
            Some(old) => *old = v,
            None => self.entries.push((k.to_string(), v)),
        }
    }

    fn or_insert_with(&mut self, k: &str, v: impl FnOnce() -> V) -> &mut V {
        let at = match self.entries.iter().position(|(e, _)| e == k) {
            Some(at) => at,
            None => {
                self.entries.push((k.to_string(), v()));
                self.entries.len() - 1
            }
        };
        &mut self.entries[at].1
    }
}

pub fn run(dir: &Path) -> Res<String> {
    let mut worlds: Vec<WorldWindow> = Vec::new();
    for line in lines(&dir.join("windows.tsv"))? {
        worlds.push(WorldWindow::new(&split(&line))?);
    }
    let mut spans: Linked<[i64; 2]> = Linked::new();
    for w in &worlds {
        if spans.get(&w.window).is_none() {
            spans.put(&w.window, [w.from, w.to]);
        }
    }
    let mut jvm_names: Vec<String> = Vec::new();
    for w in &worlds {
        if !jvm_names.contains(&w.jvm) {
            jvm_names.push(w.jvm.clone());
        }
    }
    let mut jvms: Linked<Linked<JvmWindow>> = Linked::new();
    for jvm in &jvm_names {
        let mut per: Linked<JvmWindow> = Linked::new();
        for (win, _) in &spans.entries {
            per.put(win, JvmWindow::default());
        }
        let file = dir.join(format!("{jvm}.jfr"));
        if file.exists() {
            jfr::read_events(&file, |e| {
                let t = e.start_time_epoch_millis();
                for (win, span) in &spans.entries {
                    if t >= span[0] && t < span[1] {
                        let v = per.get_mut(win).expect("a window of every span");
                        add(win, jvm, v, &mut worlds, e);
                    }
                }
            })?;
        }
        jvms.put(jvm, per);
    }
    for (jvm, per) in jvms.entries.iter_mut() {
        for (win, v) in per.entries.iter_mut() {
            reference_ticks(win, jvm, v, &mut worlds);
        }
    }
    ticks_of_recording(dir)?;
    for w in worlds.iter_mut() {
        rust_ticks(&dir.join(servers::TICKS).join(format!("{}.tsv", w.world)), w)?;
    }
    for line in lines(&dir.join("schedstat.tsv"))? {
        let f = split(&line);
        let mut name: Option<String> = None;
        if let Some(per) = jvms.get(f[1]) {
            for (_, v) in &per.entries {
                if name.is_none() {
                    name = v.os_names.get(&long(f[2])?).cloned();
                }
            }
        }
        let Some(name) = name.filter(|n| n.contains("GameThread")) else {
            continue;
        };
        for i in 0..worlds.len() {
            if worlds[i].window == f[0] && worlds[i].jvm == f[1] && game_thread_of(&name, i, &worlds) {
                let (cpu, wait) = (long(f[3])?, long(f[4])?);
                let w = &mut worlds[i];
                w.sched_cpu = w.sched_cpu.max(0) + cpu;
                w.sched_wait = w.sched_wait.max(0) + wait;
            }
        }
    }
    let mut b = String::new();
    let mut processors = 0;
    for line in lines(&dir.join("run.txt"))? {
        b.push_str("    ");
        b.push_str(&line);
        b.push('\n');
        if let Some(cpus) = line.strip_prefix("cpus ") {
            processors = cpu_count(fastrsc_java::string::trim(cpus))?;
        }
    }
    b.push_str(&format!(
        "\n## Worlds\n\nThe tick times are wall clock, so they include the time the game thread waited for a CPU that other \
         work on the box held. CPU/tick is the game thread's own CPU per tick (jdk.ThreadCPULoad user + system, times the \
         {processors} server CPUs, times the tick), which excludes that wait; where the window's schedstat was probed, \
         CPU/tick and Wait/tick are the thread's time on a CPU and on a run queue (/proc/<pid>/task/<tid>/schedstat).\n\n\
         | Window | World | Clients | Ticks | Mean | p50 | p99 | Max | Tick | Mean/tick | CPU/tick | Wait/tick \
         | Game-thread alloc/tick | Out/tick (clients) | Per client | Flushed/tick |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n"
    ));
    for w in &worlds {
        let mut t = w.ticks.clone();
        t.sort_unstable();
        let n = 1f64.max(t.len() as f64);
        let tick_rate = t.len() as f64 / w.seconds();
        let cpt = cpu_per_tick(w, processors, t.len());
        b.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} ms | {} | {} | {} | {} | {} | {} | {} |\n",
            w.window,
            w.world,
            w.online,
            t.len(),
            ms(mean(&t)),
            ms(pct(&t, 0.5)),
            ms(pct(&t, 0.99)),
            ms(t.last().map_or(0.0, |&v| v as f64)),
            w.tick_ms,
            format("%.1f%%", &[Arg::Double(mean(&t) / 1e6 / f64::from(w.tick_ms) * 100.0)]),
            if cpt < 0.0 { "-".to_string() } else { format("%.1f ms", &[Arg::Double(cpt)]) },
            if w.sched_wait < 0 {
                "-".to_string()
            } else {
                format("%.1f ms", &[Arg::Double(w.sched_wait as f64 / 1e6 / n)])
            },
            mb(w.allocated as f64 / n),
            mb(if tick_rate == 0.0 { 0.0 } else { w.bytes_in as f64 / w.seconds() / tick_rate }),
            format(
                "%.0f B",
                &[Arg::Double(if tick_rate == 0.0 || w.online == 0 {
                    0.0
                } else {
                    w.bytes_in as f64 / w.seconds() / tick_rate / f64::from(w.online)
                })]
            ),
            mb(w.flushed as f64 / n),
        ));
    }
    // Ticks the world's log says were cut short by an exception (GameServer.liveTick's catch), and the cause.
    b.push_str("\n## Logins and ticks cut short by an exception\n\n| Window | World | Logins | Ticks cut short | Causes |\n|---|---|---|---|---|\n");
    const MARK: &str = " exception in server tick: ";
    for w in &worlds {
        let logs = dir.join(format!("logs-{}", w.world));
        let mut causes: BTreeMap<JKey, i32> = BTreeMap::new();
        let mut n = 0;
        if logs.is_dir() {
            for f in std::fs::read_dir(&logs)? {
                let f = f?.path();
                if !f.is_file() {
                    continue;
                }
                for line in read_all_lines(&f)? {
                    let Some(at) = line.find(MARK) else {
                        continue;
                    };
                    let Some(t) = jformat::parse_instant_millis(&line[..at]) else {
                        continue;
                    };
                    if t >= w.from && t < w.to {
                        n += 1;
                        let cause = fold_digits(&line[at + MARK.len()..]);
                        let cause =
                            if fastrsc_java::string::length(&cause) > 90 { prefix_utf16(&cause, 90) } else { cause };
                        *causes.entry(JKey(cause)).or_insert(0) += 1;
                    }
                }
            }
        }
        let logins = if w.logins < 0 {
            "-".to_string()
        } else {
            format("%d (%.2f/s)", &[Arg::Long(w.logins), Arg::Double(w.logins as f64 / w.seconds())])
        };
        let causes = if causes.is_empty() {
            String::new()
        } else {
            format!("`{}`", jformat::map(causes.iter().map(|(k, v)| (&k.0, v))).replace('|', "/"))
        };
        b.push_str(&format!("| {} | {} | {logins} | {n} | {causes} |\n", w.window, w.world));
    }
    let views = lines(&dir.join("inview.tsv"))?;
    if !views.is_empty() {
        b.push_str("\n## Players in view, per client-tick\n\n| Window | World | Mean | p50 | p90 | p99 | Max |\n|---|---|---|---|---|---|---|\n");
        for line in &views {
            let f = split(line);
            let mut h = vec![0i64; f.len() - 2];
            let mut total = 0i64;
            let mut sum = 0f64;
            for i in 0..h.len() {
                h[i] = long(f[i + 2])?;
                total += h[i];
                sum += i as f64 * h[i] as f64;
            }
            if total == 0 {
                continue;
            }
            b.push_str(&format!("| {} | {} | {}", f[0], f[1], format("%.1f", &[Arg::Double(sum / total as f64)])));
            for q in [0.5, 0.9, 0.99] {
                let mut seen = 0i64;
                let mut at = 0;
                for (i, &c) in h.iter().enumerate() {
                    seen += c;
                    if seen as f64 >= q * total as f64 {
                        at = i;
                        break;
                    }
                }
                b.push_str(&format!(" | {at}"));
            }
            let mut max = 0;
            for (i, &c) in h.iter().enumerate() {
                if c > 0 {
                    max = i;
                }
            }
            b.push_str(&format!(" | {max} |\n"));
        }
    }
    b.push_str("\n## Phases, mean ms per tick\n\n| Window | World |");
    for ph in PHASES {
        b.push_str(&format!(" {ph} |"));
    }
    b.push_str("\n|---|---|");
    b.push_str(&"---|".repeat(PHASES.len()));
    b.push('\n');
    for w in &worlds {
        let n = 1f64.max(w.ticks.len() as f64);
        b.push_str(&format!("| {} | {} |", w.window, w.world));
        for &ph in &w.phases {
            b.push_str(&format(" %.2f |", &[Arg::Double(ph as f64 / n / 1e6)]));
        }
        b.push('\n');
    }
    let mut procs: Linked<Linked<Vec<String>>> = Linked::new();
    for line in lines(&dir.join("processes.tsv"))? {
        let f: Vec<String> = split(&line).into_iter().map(str::to_string).collect();
        let (win, name) = (f[0].clone(), f[1].clone());
        procs.or_insert_with(&win, Linked::new).put(&name, f);
    }
    b.push_str("\n## JVMs\n\n| Window | JVM | CPU | RSS | Alloc | GCs | Pause p99 | Pause max | Heap after GC |\n|---|---|---|---|---|---|---|---|---|\n");
    for (jvm, per) in &jvms.entries {
        for (win, v) in &per.entries {
            let span = spans.get(win).expect("a span of every window");
            let s = (span[1] - span[0]) as f64 / 1000.0;
            let mut alloc = 0i64;
            for a in v.thread_alloc.values() {
                alloc += a[1] - a[0];
            }
            let mut p = v.pauses.clone();
            p.sort_unstable();
            let pr = procs.get(win).and_then(|m| m.get(jvm));
            b.push_str(&format!(
                "| {win} | {jvm} | {} | {} | {} | {} | {} | {} | {} |\n",
                pr.map_or(String::new(), |pr| format!("{} cores", pr[2])),
                pr.map_or(String::new(), |pr| format!("{} MB", pr[3])),
                format("%.0f MB/s", &[Arg::Double(alloc as f64 / s / f64::from(1 << 20))]),
                v.gcs,
                format("%.3f ms", &[Arg::Double(pct(&p, 0.99) / 1e6)]),
                format("%.3f ms", &[Arg::Double(p.last().map_or(0.0, |&v| v as f64 / 1e6))]),
                mb(mean(&v.heap_after_gc)),
            ));
        }
    }
    b.push_str(&format!(
        "\n## Threads\n\nThe busiest threads by name (digits folded, so a pool's workers add up), in cores: each name's mean \
         jdk.ThreadCPULoad times the samples per thread, times the {processors} server CPUs.\n\n| Window | JVM | Threads |\n|---|---|---|\n"
    ));
    for (jvm, per) in &jvms.entries {
        for (win, v) in &per.entries {
            let samples_per_thread = v.thread_samples.values().copied().max().unwrap_or(0).max(0);
            let mut load: Vec<(&str, f64)> = Vec::new();
            for (k, l) in &v.thread_load {
                let mut sum = 0.0;
                for d in l {
                    sum += d;
                }
                load.push((
                    &k.0,
                    if samples_per_thread == 0 {
                        0.0
                    } else {
                        sum / f64::from(samples_per_thread) * f64::from(processors)
                    },
                ));
            }
            load.sort_by(|a, c| f64_compare(c.1, a.1));
            let mut tb = String::new();
            for (i, (k, l)) in load.iter().take(8).enumerate() {
                tb.push_str(if i == 0 { "" } else { ", " });
                tb.push_str(&format("%s %.3f", &[Arg::Str(k), Arg::Double(*l)]));
            }
            if !load.is_empty() {
                b.push_str(&format!("| {win} | {jvm} | {} |\n", tb.replace('|', "/")));
            }
        }
    }
    b.push_str("\n## Processes and Postgres\n\n| Window | Process | CPU (cores) | Memory |\n|---|---|---|---|\n");
    for (_, m) in &procs.entries {
        for (_, f) in &m.entries {
            let kind = if f[1] == "postgres" || f[1] == "mariadb" { " MB (PSS)" } else { " MB (RSS)" };
            b.push_str(&format!("| {} | {} | {} | {}{kind} |\n", f[0], f[1], f[2], f[3]));
        }
    }
    b.push_str("\n| Window | WAL | Written | Read | Commits | Rows inserted | Rows updated or deleted |\n|---|---|---|---|---|---|---|\n");
    for line in lines(&dir.join("postgres.tsv"))? {
        let f = split(&line);
        let s = double(f[1])?;
        b.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            f[0],
            rate(long(f[2])?, s),
            rate(long(f[3])?, s),
            rate(long(f[4])?, s),
            format("%.1f/s", &[Arg::Double(long(f[5])? as f64 / s)]),
            format("%.0f/s", &[Arg::Double(long(f[6])? as f64 / s)]),
            format("%.0f/s", &[Arg::Double(long(f[7])? as f64 / s)]),
        ));
    }
    b.push_str(
        "\n## Against four cores\n\n| Window | Worlds | Clients | Servers + Postgres | Of 4 cores | Projected to 10 worlds | Factor to fit 50% |\n\
         |---|---|---|---|---|---|---|\n",
    );
    for (win, m) in &procs.entries {
        let mut cores = 0.0;
        for (_, f) in &m.entries {
            if f[1] != "generator" {
                cores += double(&f[2])?;
            }
        }
        let mut n_worlds = 0;
        let mut clients = 0;
        for ww in &worlds {
            if ww.window == *win {
                n_worlds += 1;
                clients += ww.online;
            }
        }
        let projected = if n_worlds == 0 { 0.0 } else { cores * 10.0 / f64::from(n_worlds) };
        b.push_str(&format!(
            "| {win} | {n_worlds} | {clients} | {} | {} | {} | {} |\n",
            format("%.2f cores", &[Arg::Double(cores)]),
            format("%.0f%%", &[Arg::Double(cores / 4.0 * 100.0)]),
            format("%.2f cores", &[Arg::Double(projected)]),
            format("%.2f", &[Arg::Double(projected / 2.0)]),
        ));
    }
    b.push_str(
        "\n## Summary\n\n| Window | Worlds | Clients | Worst mean | Worst p99 | Worst max | Game threads (Σ mean/tick) | Game threads (CPU) \
         | Servers + Postgres | JVM RSS + Postgres PSS | Out |\n|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for (win, m) in &procs.entries {
        let mut n_worlds = 0;
        let mut clients = 0;
        let mut worst_mean = 0f64;
        let mut worst_p99 = 0f64;
        let mut worst_max = 0f64;
        let mut game_cores_sum = 0f64;
        let mut game_cpu = 0f64;
        let mut out = 0f64;
        for ww in &worlds {
            if ww.window != *win {
                continue;
            }
            let mut t = ww.ticks.clone();
            t.sort_unstable();
            n_worlds += 1;
            clients += ww.online;
            worst_mean = java_max(worst_mean, mean(&t) / 1e6);
            worst_p99 = java_max(worst_p99, pct(&t, 0.99) / 1e6);
            worst_max = java_max(worst_max, t.last().map_or(0.0, |&v| v as f64 / 1e6));
            let mut busy = 0f64;
            for &v in &t {
                busy += v as f64;
            }
            game_cores_sum += busy / 1e9 / ww.seconds();
            game_cpu += java_max(0.0, game_cores(ww, processors));
            out += ww.bytes_in as f64 / ww.seconds();
        }
        let mut cores = 0.0;
        let mut memory = 0i64;
        for (_, f) in &m.entries {
            if f[1] != "generator" {
                cores += double(&f[2])?;
                memory += long(&f[3])?;
            }
        }
        b.push_str(&format!(
            "| {win} | {n_worlds} | {clients} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            format("%.1f ms", &[Arg::Double(worst_mean)]),
            format("%.1f ms", &[Arg::Double(worst_p99)]),
            format("%.1f ms", &[Arg::Double(worst_max)]),
            format("%.2f cores", &[Arg::Double(game_cores_sum)]),
            format("%.2f cores", &[Arg::Double(game_cpu)]),
            format("%.2f cores", &[Arg::Double(cores)]),
            format("%,d MB", &[Arg::Long(memory)]),
            format("%.1f MB/s", &[Arg::Double(out / f64::from(1 << 20))]),
        ));
    }
    b.push_str("\n## Box\n\n| Window | At start | At end |\n|---|---|---|\n");
    for line in lines(&dir.join("box.tsv"))? {
        let f = split(&line);
        b.push_str(&format!("| {} | {}, {} | {}, {} |\n", f[0], f[1], f[2], f[3], f[4]));
    }
    let actions = lines(&dir.join("actions.tsv"))?;
    let mut last_window: Option<String> = None;
    for line in &actions {
        last_window = Some(split(line)[0].to_string());
    }
    let mut last_seconds = 1.0;
    for w in &worlds {
        if Some(&w.window) == last_window.as_ref() {
            last_seconds = w.seconds();
        }
    }
    let mut acts: BTreeMap<JKey, Linked<i64>> = BTreeMap::new();
    for line in &actions {
        let f = split(line);
        if Some(f[0]) == last_window.as_deref() {
            let v = long(f[3])?;
            *acts.entry(JKey(f[2].to_string())).or_insert_with(Linked::new).or_insert_with(f[1], || 0) += v;
        }
    }
    let last = last_window.as_deref().unwrap_or("null");
    if !acts.is_empty() {
        b.push_str(&format!(
            "\n## What the clients did in {last}, per minute, all worlds\n\n| Action | Per minute |\n|---|---|\n"
        ));
        for (k, m) in &acts {
            let total: i64 = m.entries.iter().map(|(_, v)| v).sum();
            b.push_str(&format!(
                "| {} | {} |\n",
                k.0,
                format("%.0f", &[Arg::Double(total as f64 / last_seconds * 60.0)])
            ));
        }
    }
    let msgs = lines(&dir.join("messages.tsv"))?;
    if !msgs.is_empty() {
        b.push_str(&format!(
            "\n## Server messages to one client in {}, first world, cumulative\n\n| Count | Message |\n|---|---|\n",
            population::sample()
        ));
        for line in &msgs {
            let f = split(line);
            if Some(f[0]) == last_window.as_deref() {
                b.push_str(&format!(
                    "| {} | `{}` |\n",
                    f[2],
                    if f.len() > 3 { f[3].replace('|', "/") } else { String::new() }
                ));
            }
        }
    }
    for (jvm, per) in &jvms.entries {
        let v = last_window.as_deref().and_then(|l| per.get(l));
        if let Some(v) = v
            && v.samples > 0
        {
            b.push_str(&format!("\n## {jvm}: game threads, {} samples in {last}, top frames\n\n", v.samples));
            top(&mut b, &v.self_, v.samples, 25);
            b.push_str(
                "\nTop lines (with -XX:+DebugNonSafepoints a sample's own line, else the nearest debug point's):\n\n",
            );
            top(&mut b, &v.lines, v.samples, 25);
            b.push_str("\nInclusive (each method once per sample):\n\n");
            top(&mut b, &v.inclusive, v.samples, 40);
        }
        if let Some(v) = v
            && v.other_samples > 0
        {
            b.push_str(&format!(
                "\n## {jvm}: the other threads (carriers, writers, compilers), {} samples in {last}, Java frames only\n\n",
                v.other_samples
            ));
            top(&mut b, &v.other_self, v.other_samples, 15);
            b.push_str("\nInclusive:\n\n");
            top(&mut b, &v.other_inclusive, v.other_samples, 30);
        }
    }
    Ok(b)
}

/// `Math.max` of two doubles, NaN winning.
fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

/// `Double.compare`: -0.0 below 0.0, NaN above all.
fn f64_compare(a: f64, b: f64) -> Ordering {
    a.total_cmp(&b)
}

/// The reference's ticks, for its one world: each poll that holds an NPC pass, which runs once a tick
/// (Server.java:695-770); what its traced phases leave of the tick goes to players, logouts and updates together, and its
/// game thread's allocation is the thread's own statistics.
fn reference_ticks(window: &str, jvm: &str, v: &mut JvmWindow, worlds: &mut [WorldWindow]) {
    if v.runs.is_empty() {
        return;
    }
    for w in worlds.iter_mut() {
        if w.window != window || w.jvm != jvm || !w.ticks.is_empty() {
            continue;
        }
        v.runs.sort_by_key(|r| r[0]);
        v.npc_starts.sort_unstable();
        let mut total = 0;
        let mut n = 0;
        for r in &v.runs {
            while n < v.npc_starts.len() && v.npc_starts[n] < r[0] {
                n += 1;
            }
            if n < v.npc_starts.len() && v.npc_starts[n] <= r[0] + r[1] {
                w.ticks.push(r[1]);
                total += r[1];
            }
        }
        let mut known = 0;
        for i in 0..PHASES.len() {
            w.phases[i] += v.ref_phases[i];
            known += v.ref_phases[i];
        }
        w.phases[3] += 0.max(total - known);
        for id in &v.game_threads {
            if let Some(a) = v.thread_alloc.get(id) {
                w.allocated += a[1] - a[0];
            }
        }
    }
}

/// Each world's ticks as `fastrsc-frec ticks --out` writes them, from the Rust daemon's recording, once.
fn ticks_of_recording(dir: &Path) -> Res<()> {
    let (frec, ticks) = (dir.join(servers::FREC), dir.join(servers::TICKS));
    if !frec.is_dir() || ticks.is_dir() {
        return Ok(());
    }
    let r = fastrsc_frec::read::open(&[frec]).map_err(Error)?;
    std::fs::create_dir_all(&ticks)?;
    for (world, tsv) in fastrsc_frec::export::ticks(&r, &fastrsc_frec::export::Filter::default()) {
        std::fs::write(ticks.join(format!("{world}.tsv")), tsv)?;
    }
    Ok(())
}

/// The Rust daemon's ticks of one world (its recording's), those that started in the window: each tick's length,
/// its phases, its bytes flushed and allocated, and its game thread's time on a CPU and on a run queue, which stand for
/// the JVM's schedstat probe. Nothing where the world wrote no trace.
fn rust_ticks(file: &Path, w: &mut WorldWindow) -> Res<()> {
    let mut rows = lines(file)?.into_iter();
    let Some(head) = rows.next() else {
        return Ok(());
    };
    let names = split(&head);
    let at = |n: &str| names.iter().position(|c| *c == n).ok_or_else(|| Error(format!("{}: no {n}", file.display())));
    let (start, nanos, cpu, wait, flushed) = (at("start_ms")?, at("nanos")?, at("cpu")?, at("wait")?, at("flushed")?);
    let allocated = at("allocated")?;
    let mut phases = [0usize; PHASES.len()];
    for (i, ph) in
        ["between", "events", "npc_ai", "player_ticks", "global", "logouts", "updates", "cleanup"].iter().enumerate()
    {
        phases[i] = at(ph)?;
    }
    for line in rows {
        let f = split(&line);
        if f[0] == names[0] {
            continue;
        }
        let t = long(f[start])?;
        if t < w.from || t >= w.to {
            continue;
        }
        w.ticks.push(long(f[nanos])?);
        for (i, &c) in phases.iter().enumerate() {
            w.phases[i] += long(f[c])?;
        }
        w.flushed += long(f[flushed])?;
        w.allocated += long(f[allocated])?.max(0);
        w.sched_cpu = w.sched_cpu.max(0) + long(f[cpu])?;
        w.sched_wait = w.sched_wait.max(0) + long(f[wait])?;
    }
    Ok(())
}

/// `Files.readAllLines`: UTF-8, failing on a malformed byte.
fn read_all_lines(f: &Path) -> Res<Vec<String>> {
    let bytes = std::fs::read(f)?;
    let text = String::from_utf8(bytes).map_err(|_| Error(format!("{}: malformed input", f.display())))?;
    Ok(fastrsc_java::string::lines(&text).into_iter().map(str::to_string).collect())
}

fn lines(f: &Path) -> Res<Vec<String>> {
    if !f.exists() {
        return Ok(Vec::new());
    }
    Ok(read_all_lines(f)?.into_iter().filter(|l| !fastrsc_java::string::is_blank(l)).collect())
}

fn thread_name(t: &Option<jfr::Thread>) -> Option<&str> {
    t.as_ref().and_then(|t| t.java_name.as_deref())
}

fn add(window: &str, jvm: &str, v: &mut JvmWindow, worlds: &mut [WorldWindow], e: &Event) {
    match e.type_name() {
        "fastrsc.Tick" => {
            let t = e.thread();
            let name = if t.is_none() { Some("") } else { thread_name(&t) };
            for w in worlds.iter_mut() {
                if w.window == window && w.jvm == jvm && name.is_some_and(|n| n.starts_with(&format!("{} :", w.world)))
                {
                    w.ticks.push(e.duration_nanos());
                    for (i, ph) in PHASES.iter().enumerate() {
                        w.phases[i] += e.get_duration(ph);
                    }
                    w.allocated += e.get_long("allocated");
                    w.flushed += e.get_long("flushed");
                }
            }
        }
        "jdk.MethodTrace" => {
            if let Some(m) = e.get_method("method") {
                let name =
                    format!("{}::{}", m.type_name.as_deref().unwrap_or("null"), m.name.as_deref().unwrap_or("null"));
                let start = e.start_time_epoch_nanos();
                let d = e.duration_nanos();
                if name == servers::REFERENCE_TICK {
                    v.runs.push([start, d]);
                } else if let Some(at) = servers::REFERENCE_PHASES.iter().position(|p| *p == name) {
                    v.ref_phases[REFERENCE_PHASE_SLOT[at]] += d;
                    if at == 1 {
                        v.npc_starts.push(start);
                    }
                }
            }
        }
        "jdk.ThreadCPULoad" => {
            let t = e.thread();
            let name = thread_name(&t).map(str::to_string);
            if let (Some(name), Some(t)) = (&name, &t) {
                v.os_names.insert(t.os_thread_id, name.clone());
                *v.thread_samples.entry(t.id).or_insert(0) += 1;
                v.thread_load
                    .entry(JKey(fold_digits(name)))
                    .or_default()
                    .push(e.get_double("user") + e.get_double("system"));
            }
            if let Some(name) = name.filter(|n| n.contains("GameThread")) {
                for i in 0..worlds.len() {
                    if worlds[i].window == window && worlds[i].jvm == jvm && game_thread_of(&name, i, worlds) {
                        let load = e.get_double("user") + e.get_double("system");
                        worlds[i].cpu_load.push(load);
                    }
                }
            }
        }
        "jdk.GCPhasePause" => v.pauses.push(e.duration_nanos()),
        "jdk.GarbageCollection" => v.gcs += 1,
        "jdk.GCHeapSummary" => {
            if e.get_string("when").as_deref() == Some("After GC") {
                v.heap_after_gc.push(e.get_long("heapUsed"));
            }
        }
        "jdk.ThreadAllocationStatistics" => {
            if let Some(t) = e.get_thread("thread") {
                if t.java_name.as_deref().is_some_and(|n| n.contains("GameThread")) {
                    v.game_threads.insert(t.id);
                }
                let a = e.get_long("allocated");
                let r = v.thread_alloc.entry(t.id).or_insert([a, a]);
                r[0] = r[0].min(a);
                r[1] = r[1].max(a);
            }
        }
        "jdk.ExecutionSample" => {
            let t = e.get_thread("sampledThread");
            let st = e.stack_trace();
            let (Some(t), Some(st)) = (t, st) else {
                return;
            };
            let Some(tn) = t.java_name.as_deref() else {
                return;
            };
            let frames = &st.frames;
            let mut seen: HashSet<String> = HashSet::new();
            if !tn.contains("GameThread") {
                v.other_samples += 1;
                if let Some(first) = frames.first() {
                    bump(&mut v.other_self, name(first));
                }
                for f in frames {
                    if seen.insert(name(f)) {
                        bump(&mut v.other_inclusive, name(f));
                    }
                }
            } else {
                v.samples += 1;
                if let Some(first) = frames.first() {
                    bump(&mut v.self_, name(first));
                    bump(&mut v.lines, format!("{}:{}", name(first), first.line_number));
                }
                for f in frames {
                    let n = name(f);
                    if seen.insert(n.clone()) {
                        bump(&mut v.inclusive, n);
                    }
                }
            }
        }
        _ => {}
    }
}

fn top(b: &mut String, counts: &Counts, samples: i32, n: usize) {
    let mut l: Vec<(&String, i32)> = counts.iter().map(|(k, v)| (k, *v)).collect();
    l.sort_by_key(|e| std::cmp::Reverse(e.1));
    b.push_str("| Share | Method |\n|---|---|\n");
    for (k, v) in l.iter().take(n) {
        b.push_str(&format(
            "| %.1f%% | `%s` |%n",
            &[Arg::Double(100.0 * f64::from(*v) / f64::from(samples)), Arg::Str(k)],
        ));
    }
}

fn name(f: &Frame) -> String {
    let m = f.method.as_ref().expect("a sampled frame's method");
    let c = m.type_name.as_deref().unwrap_or("null");
    let simple = match c.rfind('.') {
        Some(at) => &c[at + 1..],
        None => c,
    };
    format!("{simple}.{}", m.name.as_deref().unwrap_or("null"))
}

fn mean(l: &[i64]) -> f64 {
    if l.is_empty() {
        return 0.0;
    }
    let mut s = 0f64;
    for &v in l {
        s += v as f64;
    }
    s / l.len() as f64
}

/// Whether a game thread's name (or its comm, cut to 15 characters) is the world's: its own, or its JVM's only world's.
fn game_thread_of(name: &str, i: usize, worlds: &[WorldWindow]) -> bool {
    let w = &worlds[i];
    if name.starts_with(&format!("{} :", w.world)) {
        return true;
    }
    worlds.iter().filter(|o| o.window == w.window && o.jvm == w.jvm).count() == 1
}

/// The game thread's CPU in cores: schedstat's where probed, else jdk.ThreadCPULoad's; -1 if neither.
fn game_cores(w: &WorldWindow, processors: i32) -> f64 {
    if w.sched_cpu >= 0 {
        return w.sched_cpu as f64 / 1e9 / w.seconds();
    }
    if w.cpu_load.is_empty() { -1.0 } else { mean_of(&w.cpu_load) * f64::from(processors) }
}

/// [`game_cores`] as milliseconds per tick run.
fn cpu_per_tick(w: &WorldWindow, processors: i32, ticks: usize) -> f64 {
    let c = game_cores(w, processors);
    if c < 0.0 {
        -1.0
    } else if ticks == 0 {
        0.0
    } else {
        c * w.seconds() * 1e3 / ticks as f64
    }
}

fn mean_of(l: &[f64]) -> f64 {
    let mut s = 0.0;
    for v in l {
        s += v;
    }
    if l.is_empty() { 0.0 } else { s / l.len() as f64 }
}

/// The CPUs in a list such as `6-9,16-19`.
fn cpu_count(spec: &str) -> Res<i32> {
    let mut n = 0;
    for part in fastrsc_java::string::split(spec, ',') {
        let r = fastrsc_java::string::split(part, '-');
        n += if r.len() == 1 { 1 } else { int(r[1])? - int(r[0])? + 1 };
    }
    Ok(n)
}

fn pct(sorted: &[i64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let at = ((sorted.len() as f64 * q).ceil() as i32 - 1).min(sorted.len() as i32 - 1);
    sorted[at as usize] as f64
}

fn ms(ns: f64) -> String {
    format("%.2f ms", &[Arg::Double(ns / 1e6)])
}

fn mb(bytes: f64) -> String {
    if bytes >= f64::from(1 << 20) {
        format("%.1f MB", &[Arg::Double(bytes / f64::from(1 << 20))])
    } else {
        format("%.0f kB", &[Arg::Double(bytes / 1024.0)])
    }
}

fn rate(bytes: i64, s: f64) -> String {
    format("%.2f MB/s", &[Arg::Double(bytes as f64 / s / f64::from(1 << 20))])
}
