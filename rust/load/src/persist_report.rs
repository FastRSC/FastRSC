//! `PersistReport`: the persistence bench's numbers from its files and flight recording: per stretch, the store's
//! calls (saves, loads, claims, logins) with their latencies and round trips, the round trips and their time on each
//! thread (the game thread's among them), the ticks, the database's counters per second and per save, its CPU and
//! bytes written, the clients' login latencies, and the shutdown's timeline.

use crate::error::{Error, Res};
use crate::jformat;
use crate::jfr;
use crate::persist_servers as ps;
use fastrsc_java::format::Arg;
use fastrsc_java::number::parse_long;
use fastrsc_java::string::{length, lines, split};
use fastrsc_server::persist::character_row::JavaKey;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// One traced call: its method, thread, start and duration in nanoseconds, and for a batch its writes.
#[derive(Clone, Debug)]
struct Call {
    kind: String,
    thread: String,
    thread_id: i64,
    start: i64,
    nanos: i64,
    n: i32,
}

impl Call {
    fn new(kind: &str, thread: &str, thread_id: i64, start: i64, nanos: i64) -> Call {
        Call { kind: kind.to_string(), thread: thread.to_string(), thread_id, start, nanos, n: 1 }
    }

    fn end(&self) -> i64 {
        self.start + self.nanos
    }
}

/// `s.substring(0, end)`, `end` in UTF-16 units.
pub fn substring(s: &str, end: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().take(end).collect();
    String::from_utf16_lossy(&units)
}

fn long(s: &str) -> Res<i64> {
    Ok(parse_long(s, 10)?)
}

fn field<'a>(f: &[&'a str], i: usize) -> Res<&'a str> {
    f.get(i).copied().ok_or_else(|| Error(format!("Index {i} out of bounds for length {}", f.len())))
}

/// `Files.readAllLines`.
fn read_lines(p: &Path) -> Res<Vec<String>> {
    Ok(lines(&std::fs::read_to_string(p)?).into_iter().map(str::to_string).collect())
}

/// A `LinkedHashMap`'s put: a key put again keeps its place and takes the later value.
fn put<V>(m: &mut Vec<(String, V)>, k: &str, v: V) {
    match m.iter_mut().find(|e| e.0 == k) {
        Some(e) => e.1 = v,
        None => m.push((k.to_string(), v)),
    }
}

fn find<'a, V>(m: &'a [(String, V)], k: &str) -> Option<&'a V> {
    m.iter().find(|e| e.0 == k).map(|e| &e.1)
}

type Snapshot = BTreeMap<JavaKey, i64>;

fn key(k: &str) -> JavaKey {
    JavaKey(k.to_string())
}

fn d(v: f64) -> Arg<'static> {
    Arg::Double(v)
}

fn i(v: i64) -> Arg<'static> {
    Arg::Long(v)
}

fn thread_of(e: &jfr::Event) -> (String, i64) {
    match e.thread() {
        None => ("?".into(), -1),
        Some(t) => (t.java_name.unwrap_or_else(|| "?".into()), t.java_thread_id),
    }
}

pub fn run(dir: &Path) -> Res<String> {
    let mut phases: Vec<(String, [i64; 2])> = Vec::new();
    for l in read_lines(&dir.join("phases.tsv"))? {
        let f = split(&l, '\t');
        put(&mut phases, field(&f, 0)?, [long(field(&f, 1)?)?, long(field(&f, 2)?)?]);
    }
    let mut snaps: HashMap<String, Snapshot> = HashMap::new();
    for l in read_lines(&dir.join("db-snapshots.tsv"))? {
        let f = split(&l, '\t');
        snaps.entry(field(&f, 0)?.to_string()).or_default().insert(key(field(&f, 1)?), long(field(&f, 2)?)?);
    }
    let reference = dir.join("refroot").exists();
    let mut calls: Vec<Call> = Vec::new();
    let mut ticks: Vec<[i64; 2]> = Vec::new();
    let mut ref_polls: Vec<[i64; 2]> = Vec::new();
    let mut npc_passes: Vec<i64> = Vec::new();
    let mut pauses: Vec<[i64; 2]> = Vec::new();
    let jfr_file = dir.join("server.jfr");
    if jfr_file.exists() {
        let mut failed: Option<Error> = None;
        jfr::read_events(&jfr_file, |e| {
            if failed.is_some() {
                return;
            }
            let start = e.start_time_epoch_nanos();
            let dur = e.duration_nanos();
            match e.type_name() {
                "jdk.MethodTrace" => {
                    let Some(m) = e.get_method("method") else {
                        return;
                    };
                    let name = format!(
                        "{}::{}",
                        m.type_name.as_deref().unwrap_or("null"),
                        m.name.as_deref().unwrap_or("null")
                    );
                    let (thread, tid) = thread_of(e);
                    if name == ps::REF_TICK {
                        ref_polls.push([start, dur]);
                        return;
                    }
                    if name == ps::REF_NPCS {
                        npc_passes.push(start);
                        return;
                    }
                    if let Some(kind) = kind(&name, m.descriptor.as_deref()) {
                        calls.push(Call::new(kind, &thread, tid, start, dur));
                    }
                }
                "fastrsc.Tick" => ticks.push([start, dur]),
                t @ ("fastrsc.StoreWrite" | "fastrsc.StoreBatch" | "fastrsc.StoreCall") => {
                    let (thread, tid) = thread_of(e);
                    match t {
                        "fastrsc.StoreWrite" => calls.push(Call::new("save", &thread, tid, start, dur)),
                        "fastrsc.StoreBatch" => {
                            calls.push(Call { n: e.get_int("writes"), ..Call::new("batch", &thread, tid, start, dur) })
                        }
                        _ => {
                            let Some(k) = e.get_string("kind") else {
                                failed = Some(Error("a fastrsc.StoreCall without its kind".into()));
                                return;
                            };
                            let kind = match k.as_str() {
                                "load" => "load",
                                "claim" => "claim",
                                "login" => "login-read",
                                _ => "store-other",
                            };
                            calls.push(Call::new(kind, &thread, tid, start, dur));
                        }
                    }
                }
                "jdk.GCPhasePause" => pauses.push([start, dur]),
                _ => {}
            }
        })?;
        if let Some(e) = failed {
            return Err(e);
        }
    }
    if reference {
        ref_polls.sort_by_key(|a| a[0]);
        npc_passes.sort();
        let mut n = 0;
        for p in &ref_polls {
            while n < npc_passes.len() && npc_passes[n] < p[0] {
                n += 1;
            }
            if n < npc_passes.len() && npc_passes[n] <= p[0] + p[1] {
                ticks.push(*p);
            }
        }
    }
    calls.sort_by_key(|c| c.start);
    let events = calls.iter().any(|c| c.kind == "batch");
    let calls = classify(&calls, events);
    let mut logins: Vec<[i64; 2]> = Vec::new();
    if dir.join("logins.tsv").exists() {
        for l in read_lines(&dir.join("logins.tsv"))? {
            let f = split(&l, '\t');
            logins.push([long(field(&f, 0)?)?, long(field(&f, 1)?)?]);
        }
    }
    let mut b = String::new();
    b.push_str("# Persistence bench: ");
    b.push_str(if reference { "reference on MariaDB" } else { "fastrsc on Postgres" });
    b.push_str("\n\n");
    if events {
        b.push_str(
            "A save's latency is from its call to its commit, its lane's queue included; a transaction's (Tx) is its batch's, \
             as the store without batches measured a save.\n\n",
        );
    }
    b.push_str(
        "| Stretch | Seconds | Saves | Saves/s | Save p50 | p99 | max | Round trips/save | Saves/tx | Tx p50 | Tx p99 | Loads \
         | Load p99 | Login reads | Login read p99 | Claims | Claim p99 | Logins (client) | Login p50 | p99 | max | Ticks \
         | Tick mean | p99 | max |\n",
    );
    b.push_str(
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    let tx_kind = if events { "batch" } else { "save" };
    for (name, p) in &phases {
        let from = p[0] * 1_000_000;
        let to = p[1] * 1_000_000;
        let secs = (p[1] - p[0]) as f64 / 1000.0;
        let saves = durations(&calls, "save", from, to);
        let loads = durations(&calls, "load", from, to);
        let claims = durations(&calls, "claim", from, to);
        let reads = durations(&calls, "login-read", from, to);
        let batches = durations(&calls, tx_kind, from, to);
        let mut batch_writes: i64 = 0;
        for c in &calls {
            if c.kind == tx_kind && c.start >= from && c.start < to {
                batch_writes += i64::from(c.n);
            }
        }
        let mut login: Vec<i64> = Vec::new();
        for l in &logins {
            if l[0] * 1_000_000 >= from && l[0] * 1_000_000 < to {
                login.push(l[1]);
            }
        }
        login.sort();
        let mut t: Vec<i64> = Vec::new();
        for k in &ticks {
            if k[0] >= from && k[0] < to {
                t.push(k[1]);
            }
        }
        t.sort();
        let rt = round_trips_in(&calls, tx_kind, from, to);
        let per_save = if saves.is_empty() {
            String::new()
        } else {
            jformat::format("%.2f", &[d(rt as f64 / saves.len() as f64)])
        };
        let per_tx = if batches.is_empty() {
            String::new()
        } else {
            jformat::format("%.2f", &[d(batch_writes as f64 / batches.len() as f64)])
        };
        let cells = [
            ms(pct(&saves, 0.5)),
            ms(pct(&saves, 0.99)),
            ms(max(&saves)),
            per_save,
            per_tx,
            ms(pct(&batches, 0.5)),
            ms(pct(&batches, 0.99)),
            ms(pct(&loads, 0.99)),
            ms(pct(&reads, 0.99)),
            ms(pct(&claims, 0.99)),
            ms(pct(&login, 0.5)),
            ms(pct(&login, 0.99)),
            ms(max(&login)),
            ms(mean(&t)),
            ms(pct(&t, 0.99)),
            ms(max(&t)),
        ];
        b.push_str(&jformat::format(
            "| %s | %.0f | %d | %.2f | %s | %s | %s | %s | %s | %s | %s | %d | %s | %d | %s | %d | %s | %d | %s | %s | %s | %d | %s \
             | %s | %s |%n",
            &[
                Arg::Str(name),
                d(secs),
                i(saves.len() as i64),
                d(saves.len() as f64 / secs),
                Arg::Str(&cells[0]),
                Arg::Str(&cells[1]),
                Arg::Str(&cells[2]),
                Arg::Str(&cells[3]),
                Arg::Str(&cells[4]),
                Arg::Str(&cells[5]),
                Arg::Str(&cells[6]),
                i(loads.len() as i64),
                Arg::Str(&cells[7]),
                i(reads.len() as i64),
                Arg::Str(&cells[8]),
                i(claims.len() as i64),
                Arg::Str(&cells[9]),
                i(login.len() as i64),
                Arg::Str(&cells[10]),
                Arg::Str(&cells[11]),
                Arg::Str(&cells[12]),
                i(t.len() as i64),
                Arg::Str(&cells[13]),
                Arg::Str(&cells[14]),
                Arg::Str(&cells[15]),
            ],
        ));
    }
    for stretch in ["window", "storm", "ramp"] {
        let Some(w) = find(&phases, stretch) else {
            continue;
        };
        let from = w[0] * 1_000_000;
        let to = w[1] * 1_000_000;
        let secs = (w[1] - w[0]) as f64 / 1000.0;
        b.push_str("\n## ");
        b.push_str(stretch);
        b.push_str(": round trips by thread\n\n| Thread | Round trips | per s | Time in them | share of wall |\n|---|---|---|---|---|\n");
        let mut by_thread: BTreeMap<JavaKey, [i64; 2]> = BTreeMap::new();
        for c in &calls {
            if c.kind == "rt" && c.start >= from && c.start < to {
                let a = by_thread.entry(JavaKey(thread_group(&c.thread))).or_insert([0, 0]);
                a[0] += 1;
                a[1] += c.nanos;
            }
        }
        for (k, v) in &by_thread {
            b.push_str(&jformat::format(
                "| %s | %d | %.1f | %.2f s | %.2f%% |%n",
                &[
                    Arg::Str(&k.0),
                    i(v[0]),
                    d(v[0] as f64 / secs),
                    d(v[1] as f64 / 1e9),
                    d(100.0 * v[1] as f64 / 1e9 / secs),
                ],
            ));
        }
        let mut in_ticks: Vec<[i64; 2]> = Vec::new();
        for k in &ticks {
            if k[0] >= from && k[0] < to {
                in_ticks.push(*k);
            }
        }
        in_ticks.sort_by_key(|x| x[0]);
        let mut blocked: i64 = 0;
        let mut blocked_calls: i64 = 0;
        let mut worst: i64 = 0;
        let mut ti = 0;
        let mut per_tick = vec![0i64; in_ticks.len()];
        for c in &calls {
            if c.kind != "rt" || c.start < from || c.start >= to || !on_tick(&c.thread) {
                continue;
            }
            blocked += c.nanos;
            blocked_calls += 1;
            while ti < in_ticks.len() && in_ticks[ti][0] + in_ticks[ti][1] < c.start {
                ti += 1;
            }
            if ti < in_ticks.len() && in_ticks[ti][0] <= c.start {
                per_tick[ti] += c.nanos;
                worst = worst.max(per_tick[ti]);
            }
        }
        b.push_str(&jformat::format(
            "%nThe tick blocked on the database (round trips on the game thread, and on the event threads the tick awaits): %d \
             round trips, %.3f s in all, %.2f ms per tick on average over %d ticks, %.2f ms in the worst tick%n",
            &[
                i(blocked_calls),
                d(blocked as f64 / 1e9),
                d(if in_ticks.is_empty() { 0.0 } else { blocked as f64 / 1e6 / in_ticks.len() as f64 }),
                i(in_ticks.len() as i64),
                d(worst as f64 / 1e6),
            ],
        ));
        let claimed = durations(&calls, "claim", from, to).len();
        if events && claimed > 0 {
            let rts = round_trips_in(&calls, "login-read", from, to)
                + round_trips_in(&calls, "load", from, to)
                + round_trips_in(&calls, "claim", from, to);
            b.push_str(&jformat::format(
                "%nThe store's logins: %d claims, %.2f round trips a claim inside its reads and its claim (a store whose login \
                 reads its login data in a call of its own has those round trips too)%n",
                &[i(claimed as i64), d(rts as f64 / claimed as f64)],
            ));
        }
        let requests = durations(&calls, "login", from, to);
        if !requests.is_empty() {
            b.push_str(&jformat::format(
                "%nThe login thread's login requests: %d, p50 %s, p99 %s, max %s%n",
                &[
                    i(requests.len() as i64),
                    Arg::Str(&ms(pct(&requests, 0.5))),
                    Arg::Str(&ms(pct(&requests, 0.99))),
                    Arg::Str(&ms(max(&requests))),
                ],
            ));
        }
        let (Some(a), Some(z)) = (snaps.get(&format!("{stretch}.from")), snaps.get(&format!("{stretch}.to"))) else {
            continue;
        };
        let saves = durations(&calls, "save", from, to).len();
        b.push_str("\n## ");
        b.push_str(stretch);
        b.push_str(": the database\n\n| Counter | Total | per s | per save |\n|---|---|---|---|\n");
        let per_save = |d: i64| {
            if saves == 0 { String::new() } else { jformat::format("%.1f", &[Arg::Double(d as f64 / saves as f64)]) }
        };
        for k in if reference { MY_KEYS.as_slice() } else { PG_KEYS.as_slice() } {
            let (Some(v0), Some(v1)) = (a.get(&key(k)), z.get(&key(k))) else {
                continue;
            };
            let dv = v1 - v0;
            b.push_str(&jformat::format(
                "| %s | %d | %.1f | %s |%n",
                &[Arg::Str(k), i(dv), d(dv as f64 / secs), Arg::Str(&per_save(dv))],
            ));
        }
        for (k, v) in z {
            if k.0.starts_with("proc.") {
                let dv = v - a.get(k).copied().unwrap_or(0);
                b.push_str(&jformat::format(
                    "| %s | %d | %.1f | %s |%n",
                    &[Arg::Str(&k.0), i(dv), d(dv as f64 / secs), Arg::Str(&per_save(dv))],
                ));
            }
        }
        let or0 = |m: &Snapshot, k: &str| m.get(&key(k)).copied().unwrap_or(0);
        let cpu = or0(z, "db.cpu") - or0(a, "db.cpu");
        let scpu = or0(z, "server.cpu") - or0(a, "server.cpu");
        let cpu_per_save =
            if saves == 0 { String::new() } else { jformat::format("%.2f", &[d(cpu as f64 * 10.0 / saves as f64)]) };
        b.push_str(&jformat::format(
            "| database CPU | %.2f s | %.3f cores | %s ms |%n",
            &[d(cpu as f64 / 100.0), d(cpu as f64 / 100.0 / secs), Arg::Str(&cpu_per_save)],
        ));
        b.push_str(&jformat::format(
            "| server CPU | %.2f s | %.3f cores | |%n",
            &[d(scpu as f64 / 100.0), d(scpu as f64 / 100.0 / secs)],
        ));
        b.push_str(&jformat::format("| server RSS | %d MB | | |%n", &[i(or0(z, "server.rss_kb") / 1024)]));
    }
    let statements = dir.join("statements.tsv");
    if statements.exists() {
        b.push_str(
            "\n## window: pg_stat_statements, by total time\n\n| Calls | Total ms | Mean ms | Rows | WAL bytes | Dirtied | Query \
             |\n|---|---|---|---|---|---|---|\n",
        );
        let mut n = 0;
        for l in read_lines(&statements)? {
            let f = fastrsc_java::regex::split(&l, "\t", 9)?;
            let calls_n = long(field(&f, 0)?)?;
            let total = fastrsc_java::decimal::parse_double(field(&f, 1)?)?;
            let q8 = field(&f, 8)?;
            let q = if length(q8) > 140 { substring(q8, 140) + "…" } else { q8.to_string() };
            b.push_str(&jformat::format(
                "| %d | %.1f | %.3f | %s | %s | %s | `%s` |%n",
                &[
                    i(calls_n),
                    d(total),
                    d(if calls_n == 0 { 0.0 } else { total / calls_n as f64 }),
                    Arg::Str(field(&f, 2)?),
                    Arg::Str(field(&f, 3)?),
                    Arg::Str(field(&f, 6)?),
                    Arg::Str(&q.replace('|', "\\|")),
                ],
            ));
            n += 1;
            if n == 30 {
                break;
            }
        }
    }
    let waits = dir.join("waits.tsv");
    if waits.exists() {
        b.push_str(
            "\n## The database's sessions, sampled every 200 ms over the run\n\n| State | Samples |\n|---|---|\n",
        );
        let text = read_lines(&waits)?;
        let mut rows: Vec<(Vec<&str>, i64)> = Vec::new();
        for l in &text {
            let f = split(l, '\t');
            let n = long(field(&f, 1)?)?;
            rows.push((f, n));
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r.1));
        for (r, _) in &rows {
            b.push_str("| ");
            b.push_str(r[0]);
            b.push_str(" | ");
            b.push_str(r[1]);
            b.push_str(" |\n");
        }
    }
    let shutdown = dir.join("shutdown.tsv");
    if shutdown.exists()
        && let Some(stop) = find(&phases, "shutdown")
    {
        let t0 = stop[0];
        let mut last_change: i64 = -1;
        let mut exited: i64 = -1;
        let mut first: i64 = -1;
        let mut saved: Option<String> = None;
        let mut prev: i64 = -1;
        let mut cpu0: i64 = -1;
        let mut cpu1: i64 = -1;
        let mut w0: i64 = -1;
        let mut w1: i64 = -1;
        for l in read_lines(&shutdown)? {
            let f = split(&l, '\t');
            match field(&f, 0)? {
                "exited" => exited = long(field(&f, 1)?)?,
                "saved_after" => {
                    saved = Some(format!("{} sessions saved, the last at +{} ms", field(&f, 1)?, field(&f, 2)?))
                }
                t => {
                    let t = long(t)?;
                    let c = long(field(&f, 1)?)?;
                    if prev >= 0 && c != prev {
                        last_change = t;
                        if first < 0 {
                            first = t;
                        }
                    }
                    prev = c;
                    cpu1 = long(field(&f, 2)?)?;
                    w1 = long(field(&f, 3)?)?;
                    if cpu0 < 0 {
                        cpu0 = cpu1;
                        w0 = w1;
                    }
                }
            }
        }
        let saves = durations(&calls, "save", t0 * 1_000_000, i64::MAX);
        b.push_str("\n## Shutdown\n\n");
        b.push_str(&format!(
            "- the stop at +0 ({})\n",
            if reference { "`::shutdown 30`: a 30 s countdown first" } else { "SIGTERM" }
        ));
        b.push_str(&format!("- commits first seen moving at +{first} ms, last at +{last_change} ms\n"));
        b.push_str(&format!("- the server exited at +{exited} ms\n"));
        if let Some(s) = saved {
            b.push_str(&format!("- {s}\n"));
        }
        b.push_str(&format!(
            "- saves in the recording after the stop: {}, p50 {}, p99 {}\n",
            saves.len(),
            ms(pct(&saves, 0.5)),
            ms(pct(&saves, 0.99))
        ));
        b.push_str(&jformat::format(
            "- database CPU over the shutdown: %.2f s; bytes written %d%n",
            &[d((cpu1 - cpu0) as f64 / 100.0), i(w1 - w0)],
        ));
        if let (Some(a), Some(z)) = (snaps.get("shutdown.from"), snaps.get("shutdown.to")) {
            for k in if reference { MY_KEYS.as_slice() } else { PG_KEYS.as_slice() } {
                if let (Some(v0), Some(v1)) = (a.get(&key(k)), z.get(&key(k))) {
                    b.push_str(&format!("- {k}: {}\n", v1 - v0));
                }
            }
        }
    }
    let mut totals = [0i64; 2];
    for p in &pauses {
        totals[0] += 1;
        totals[1] = totals[1].max(p[1]);
    }
    b.push_str(&jformat::format(
        "%nGC pauses over the run: %d, max %.3f ms%n",
        &[i(totals[0]), d(totals[1] as f64 / 1e6)],
    ));
    Ok(b)
}

pub const MY_KEYS: [&str; 27] = [
    "my.Questions",
    "my.Com_select",
    "my.Com_insert",
    "my.Com_delete",
    "my.Com_delete_multi",
    "my.Com_update",
    "my.Com_update_multi",
    "my.Com_replace",
    "my.Com_commit",
    "my.Com_begin",
    "my.Innodb_rows_inserted",
    "my.Innodb_rows_deleted",
    "my.Innodb_rows_updated",
    "my.Innodb_rows_read",
    "my.Innodb_os_log_written",
    "my.Innodb_data_written",
    "my.Innodb_data_writes",
    "my.Innodb_log_writes",
    "my.Innodb_os_log_fsyncs",
    "my.Innodb_data_fsyncs",
    "my.Innodb_pages_written",
    "my.Innodb_row_lock_waits",
    "my.Innodb_row_lock_time",
    "my.Bytes_received",
    "my.Bytes_sent",
    "db.write_bytes",
    "db.read_bytes",
];

pub const PG_KEYS: [&str; 24] = [
    "pg.db.xact_commit",
    "pg.db.xact_rollback",
    "pg.db.tup_inserted",
    "pg.db.tup_updated",
    "pg.db.tup_deleted",
    "pg.db.tup_returned",
    "pg.db.tup_fetched",
    "pg.db.blks_hit",
    "pg.db.blks_read",
    "pg.db.deadlocks",
    "pg.wal.wal_records",
    "pg.wal.wal_fpi",
    "pg.wal.wal_bytes",
    "pg.wal.wal_buffers_full",
    "pg.io.wal.writes",
    "pg.io.wal.write_bytes",
    "pg.io.wal.fsyncs",
    "pg.io.relation.writes",
    "pg.io.relation.write_bytes",
    "pg.io.relation.fsyncs",
    "pg.ckpt.num_timed",
    "pg.ckpt.buffers_written",
    "db.write_bytes",
    "db.read_bytes",
];

/// A traced method's place: a store call, a round trip, or nothing to count.
fn kind(name: &str, _descriptor: Option<&str>) -> Option<&'static str> {
    Some(match name {
        ps::REF_SAVE => "save",
        ps::REF_LOAD => "load",
        ps::REF_LOGIN => "login",
        ps::REF_ROUND_TRIP | ps::PG_ROUND_TRIP => "rt",
        ps::PG_TX => "tx",
        ps::PG_CHECK => "m.check",
        ps::PG_ALIVE => "m.alive",
        ps::PG_READ => "m.read",
        _ => return None,
    })
}

/// fastrsc's transactions named by what ran inside them on their thread: a session check makes a save, a holder's
/// liveness a claim, a character read alone a load; any other is the store's or the backbone's other work. A store
/// that records its own calls (`events`) is counted by them instead.
fn classify(calls: &[Call], events: bool) -> Vec<Call> {
    let mut markers: HashMap<i64, Vec<&Call>> = HashMap::new();
    for c in calls {
        if c.kind.starts_with("m.") {
            markers.entry(c.thread_id).or_default().push(c);
        }
    }
    let mut out = Vec::with_capacity(calls.len());
    for c in calls {
        if c.kind.starts_with("m.") {
            continue;
        }
        if c.kind != "tx" {
            out.push(c.clone());
            continue;
        }
        if events {
            out.push(Call::new("tx-other", &c.thread, c.thread_id, c.start, c.nanos));
            continue;
        }
        let mut check = false;
        let mut alive = false;
        let mut read = false;
        let ms = markers.get(&c.thread_id).map_or(&[][..], Vec::as_slice);
        let mut lo = 0;
        let mut hi = ms.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            if ms[mid].start < c.start {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut i = lo;
        while i < ms.len() && ms[i].start <= c.end() {
            let m = ms[i];
            check |= m.kind == "m.check";
            alive |= m.kind == "m.alive";
            read |= m.kind == "m.read";
            i += 1;
        }
        let kind = if check {
            "save"
        } else if alive {
            "claim"
        } else if read {
            "load"
        } else {
            "tx-other"
        };
        out.push(Call::new(kind, &c.thread, c.thread_id, c.start, c.nanos));
    }
    out
}

/// The threads a tick waits on: its game thread, and the reference's event threads, which run each tick's events
/// under `invokeAll` (GameEventHandler.java:87, :111).
fn on_tick(thread: &str) -> bool {
    thread.ends_with(": GameThread") || thread.contains(": EventHandler-")
}

fn thread_group(thread: &str) -> String {
    fastrsc_java::regex::replace_all(thread, "\\d+", "N").expect("a literal regex")
}

fn durations(calls: &[Call], kind: &str, from: i64, to: i64) -> Vec<i64> {
    let mut out: Vec<i64> =
        calls.iter().filter(|c| c.kind == kind && c.start >= from && c.start < to).map(|c| c.nanos).collect();
    out.sort();
    out
}

/// Round trips on the same thread inside a call of `kind` that starts in the stretch.
fn round_trips_in(calls: &[Call], kind: &str, from: i64, to: i64) -> i64 {
    let mut spans: HashMap<i64, Vec<&Call>> = HashMap::new();
    for c in calls {
        if c.kind == kind && c.start >= from && c.start < to {
            spans.entry(c.thread_id).or_default().push(c);
        }
    }
    let mut n = 0;
    for c in calls {
        if c.kind != "rt" {
            continue;
        }
        let Some(s) = spans.get(&c.thread_id) else {
            continue;
        };
        let mut lo: i64 = 0;
        let mut hi: i64 = s.len() as i64 - 1;
        while lo <= hi {
            let mid = (lo + hi) / 2;
            let m = s[mid as usize];
            if c.start < m.start {
                hi = mid - 1;
            } else if c.start > m.end() {
                lo = mid + 1;
            } else {
                n += 1;
                break;
            }
        }
    }
    n
}

fn pct(sorted: &[i64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let at = ((sorted.len() as f64 * q).ceil() as i32 - 1).max(0) as usize;
    sorted[(sorted.len() - 1).min(at)] as f64
}

fn max(sorted: &[i64]) -> f64 {
    sorted.last().map_or(0.0, |&v| v as f64)
}

fn mean(l: &[i64]) -> f64 {
    if l.is_empty() {
        return 0.0;
    }
    let mut s = 0.0;
    for &v in l {
        s += v as f64;
    }
    s / l.len() as f64
}

fn ms(ns: f64) -> String {
    if ns == 0.0 { String::new() } else { jformat::format("%.2f ms", &[Arg::Double(ns / 1e6)]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_as_the_java_tool_takes_them() {
        let l: Vec<i64> = (1..=10).map(|v| v * 1_000_000).collect();
        assert_eq!(pct(&l, 0.5), 5e6);
        assert_eq!(pct(&l, 0.99), 10e6);
        assert_eq!(pct(&[], 0.5), 0.0);
        assert_eq!(ms(pct(&l, 0.5)), "5.00 ms");
        assert_eq!(ms(0.0), "");
        assert_eq!(mean(&[1, 2]), 1.5);
    }

    #[test]
    fn transactions_are_named_by_their_markers() {
        let calls = vec![
            Call::new("tx", "w", 1, 100, 50),
            Call::new("m.check", "w", 1, 110, 5),
            Call::new("tx", "w", 1, 200, 50),
            Call::new("m.alive", "w", 1, 210, 5),
            Call::new("tx", "w", 2, 200, 50),
            Call::new("m.read", "w", 2, 250, 5),
            Call::new("tx", "w", 2, 300, 50),
            Call::new("rt", "w", 2, 310, 5),
        ];
        let kinds: Vec<String> = classify(&calls, false).into_iter().map(|c| c.kind).collect();
        assert_eq!(kinds, ["save", "claim", "load", "tx-other", "rt"]);
        let kinds: Vec<String> = classify(&calls, true).into_iter().map(|c| c.kind).collect();
        assert_eq!(kinds, ["tx-other", "tx-other", "tx-other", "tx-other", "rt"]);
        let named = classify(&calls, false);
        assert_eq!(round_trips_in(&named, "tx-other", 0, 1000), 1);
        assert_eq!(round_trips_in(&named, "save", 0, 1000), 0);
    }

    #[test]
    fn thread_groups_and_tick_threads() {
        assert_eq!(thread_group("lane 12 of 3"), "lane N of N");
        assert!(on_tick("Bench: GameThread"));
        assert!(on_tick("uranium: EventHandler-4"));
        assert!(!on_tick("GameThread"));
        assert_eq!(substring("abcdef", 3), "abc");
    }
}
