//! A recording as text and as other tools read it: printed (`jfr print`), summed (`jfr summary`), each world's ticks
//! as the tick trace's TSV, a Chrome trace that Perfetto and the Firefox Profiler open (ticks and their phases,
//! handlers and turns as slices, players as a counter, marks as instants), and the CPU samples as `perf script` text
//! (the Firefox Profiler's "Linux perf" import) or folded stacks for a flame graph.

use crate::read::{self, Event, Recording};
use crate::schema;
use crate::symbols::Symbolizer;
use std::collections::BTreeMap;
use std::fmt::Write;

/// The tick trace's columns, in its order.
pub const TICK_COLUMNS: [&str; 21] = [
    "start_ms",
    "nanos",
    "cpu",
    "wait",
    "allocated",
    "tick",
    "players",
    "npcs",
    "between",
    "events",
    "npc_ai",
    "player_ticks",
    "global",
    "logouts",
    "updates",
    "cleanup",
    "flushed",
    "scenery_settled",
    "scenery_cell",
    "scenery_regions",
    "scenery_objects",
];

/// The tick phases, in the order a tick runs them.
const PHASES: [&str; 8] = ["between", "events", "npc_ai", "player_ticks", "global", "logouts", "updates", "cleanup"];

/// Which events a listing keeps.
#[derive(Default, Clone)]
pub struct Filter {
    pub kinds: Vec<String>,
    pub from_ns: Option<i64>,
    pub to_ns: Option<i64>,
    pub thread: Option<String>,
}

impl Filter {
    pub fn keeps(&self, r: &Recording, e: &Event) -> bool {
        (self.kinds.is_empty() || self.kinds.contains(&r.kind_name(e.kind)))
            && self.from_ns.is_none_or(|f| e.real_ns >= f)
            && self.to_ns.is_none_or(|t| e.real_ns < t)
            && self.thread.as_ref().is_none_or(|t| &e.thread == t)
    }
}

fn field(r: &Recording, e: &Event, name: &str) -> Option<i64> {
    r.field_names(e.kind).iter().position(|f| f == name).and_then(|i| e.fields.get(i).copied())
}

/// A line an event: its time, thread, kind and fields by name.
pub fn print(r: &Recording, f: &Filter) -> String {
    let mut out = String::new();
    for e in r.events.iter().filter(|e| f.keeps(r, e)) {
        let _ = write!(out, "{} {} [{}] {}", read::instant(e.real_ns), e.thread, e.tid, r.kind_name(e.kind));
        match e.kind {
            schema::TEXT => {
                let _ = write!(out, " {:?}", read::text_of(e));
            }
            schema::MARK => {
                let _ = write!(out, " {}", schema::Mark::name(e.fields.first().copied().unwrap_or(0)));
                for (n, v) in ["world", "a", "b"].iter().zip(e.fields.iter().skip(1)) {
                    let _ = write!(out, " {n}={v}");
                }
            }
            schema::SAMPLE => {
                let _ = write!(out, " frames={}", e.fields.len().saturating_sub(1));
            }
            _ => {
                for (n, v) in r.field_names(e.kind).iter().zip(&e.fields) {
                    let _ = write!(out, " {n}={v}");
                }
            }
        }
        out.push('\n');
    }
    out
}

fn percentile(sorted: &[i64], p: f64) -> i64 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

/// What the recording holds: its span, events by kind, and each world's ticks.
pub fn summary(r: &Recording) -> String {
    let mut out = String::new();
    let (Some(first), Some(last)) = (r.events.first(), r.events.last()) else {
        return format!("{} chunks, no events\n", r.chunks);
    };
    let _ = writeln!(
        out,
        "{} chunks, {} events, {} to {} ({:.1} s), {} words lost",
        r.chunks,
        r.events.len(),
        read::instant(first.real_ns),
        read::instant(last.real_ns),
        (last.real_ns - first.real_ns) as f64 / 1e9,
        r.lost
    );
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for e in &r.events {
        *by_kind.entry(r.kind_name(e.kind)).or_default() += 1;
    }
    for (k, n) in by_kind {
        let _ = writeln!(out, "  {k:<14} {n}");
    }
    for (world, rows) in ticks_by_world(r) {
        let mut nanos: Vec<i64> = rows.iter().map(|e| field(r, e, "nanos").unwrap_or(0)).collect();
        nanos.sort_unstable();
        let players = rows.last().and_then(|e| field(r, e, "players")).unwrap_or(0);
        let _ = writeln!(
            out,
            "world {world}: {} ticks, ms p50 {:.2} p99 {:.2} max {:.2}, {} players at the last",
            rows.len(),
            percentile(&nanos, 0.5) as f64 / 1e6,
            percentile(&nanos, 0.99) as f64 / 1e6,
            nanos.last().copied().unwrap_or(0) as f64 / 1e6,
            players
        );
    }
    out
}

/// Each world's tick events, by the name its game thread registered.
fn ticks_by_world(r: &Recording) -> BTreeMap<String, Vec<&Event>> {
    let mut out: BTreeMap<String, Vec<&Event>> = BTreeMap::new();
    for e in r.events.iter().filter(|e| e.kind == schema::TICK) {
        out.entry(e.thread.clone()).or_default().push(e);
    }
    out
}

/// Each world's ticks as the tick trace wrote them: its header, then a row a tick.
pub fn ticks(r: &Recording, f: &Filter) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (world, rows) in ticks_by_world(r) {
        if f.thread.as_ref().is_some_and(|t| t != &world) {
            continue;
        }
        let mut text = TICK_COLUMNS.join("\t");
        text.push('\n');
        for e in rows.into_iter().filter(|e| f.keeps(r, e)) {
            let row: Vec<String> =
                TICK_COLUMNS.iter().map(|c| field(r, e, c).map_or_else(|| "-1".into(), |v| v.to_string())).collect();
            text.push_str(&row.join("\t"));
            text.push('\n');
        }
        out.insert(world, text);
    }
    out
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The recording as a Chrome trace (JSON), which ui.perfetto.dev and profiler.firefox.com open.
pub fn chrome_trace(r: &Recording, f: &Filter) -> String {
    let mut ev: Vec<String> = Vec::new();
    for ((pid, tid), (name, class)) in &r.threads {
        ev.push(format!(
            "{{\"ph\":\"M\",\"name\":\"thread_name\",\"pid\":{pid},\"tid\":{tid},\"args\":{{\"name\":{}}}}}",
            json_str(&format!("{name} ({class})"))
        ));
    }
    let us = |ns: i64| ns as f64 / 1000.0;
    for e in r.events.iter().filter(|e| f.keeps(r, e)) {
        let (pid, tid) = (e.pid, e.tid);
        match e.kind {
            schema::TICK => {
                let nanos = field(r, e, "nanos").unwrap_or(0);
                let start = e.real_ns - nanos;
                let mut args = String::new();
                for (n, v) in r.field_names(e.kind).iter().zip(&e.fields) {
                    let _ = write!(args, "{}{}:{v}", if args.is_empty() { "" } else { "," }, json_str(n));
                }
                ev.push(format!(
                    "{{\"ph\":\"X\",\"name\":\"tick {}\",\"cat\":\"tick\",\"pid\":{pid},\"tid\":{tid},\"ts\":{:.3},\"dur\":{:.3},\"args\":{{{args}}}}}",
                    field(r, e, "tick").unwrap_or(0),
                    us(start),
                    us(nanos)
                ));
                let mut at = start;
                for ph in PHASES {
                    let d = field(r, e, ph).unwrap_or(0);
                    if d > 0 {
                        ev.push(format!(
                            "{{\"ph\":\"X\",\"name\":\"{ph}\",\"cat\":\"phase\",\"pid\":{pid},\"tid\":{tid},\"ts\":{:.3},\"dur\":{:.3}}}",
                            us(at),
                            us(d)
                        ));
                    }
                    at += d;
                }
                ev.push(format!(
                    "{{\"ph\":\"C\",\"name\":\"players {}\",\"pid\":{pid},\"ts\":{:.3},\"args\":{{\"players\":{}}}}}",
                    e.thread,
                    us(e.real_ns),
                    field(r, e, "players").unwrap_or(0)
                ));
            }
            schema::PACKET | schema::SLOW_PACKET | schema::PLAYER_TURN => {
                let nanos = field(r, e, "nanos").unwrap_or(0);
                let name = match e.kind {
                    schema::PLAYER_TURN => format!("turn {}", field(r, e, "player").unwrap_or(0)),
                    _ => format!("packet {}", field(r, e, "opcode").unwrap_or(0)),
                };
                ev.push(format!(
                    "{{\"ph\":\"X\",\"name\":{},\"cat\":{},\"pid\":{pid},\"tid\":{tid},\"ts\":{:.3},\"dur\":{:.3},\"args\":{{\"player\":{}}}}}",
                    json_str(&name),
                    json_str(&r.kind_name(e.kind)),
                    us(e.real_ns - nanos),
                    us(nanos),
                    field(r, e, "player").unwrap_or(0)
                ));
            }
            schema::MARK => {
                ev.push(format!(
                    "{{\"ph\":\"i\",\"s\":\"p\",\"name\":{},\"pid\":{pid},\"tid\":{tid},\"ts\":{:.3},\"args\":{{\"world\":{},\"a\":{},\"b\":{}}}}}",
                    json_str(schema::Mark::name(e.fields.first().copied().unwrap_or(0))),
                    us(e.real_ns),
                    e.fields.get(1).copied().unwrap_or(0),
                    e.fields.get(2).copied().unwrap_or(0),
                    e.fields.get(3).copied().unwrap_or(0)
                ));
            }
            schema::ALLOCATOR => {
                ev.push(format!(
                    "{{\"ph\":\"C\",\"name\":\"memory\",\"pid\":{pid},\"ts\":{:.3},\"args\":{{\"allocated\":{},\"resident\":{}}}}}",
                    us(e.real_ns),
                    field(r, e, "allocated").unwrap_or(0),
                    field(r, e, "resident").unwrap_or(0)
                ));
            }
            _ => {}
        }
    }
    format!("{{\"traceEvents\":[\n{}\n],\"displayTimeUnit\":\"ms\"}}\n", ev.join(",\n"))
}

fn samples<'a>(r: &'a Recording, f: &'a Filter) -> impl Iterator<Item = (&'a Event, i32, Vec<u64>)> + 'a {
    r.events.iter().filter(move |e| e.kind == schema::SAMPLE && f.keeps(r, e)).map(|e| {
        let tid = e.fields.first().copied().unwrap_or(0) as i32;
        (e, tid, e.fields.iter().skip(1).map(|&a| a as u64).collect())
    })
}

/// The CPU samples as `perf script` prints them: profiler.firefox.com's "Linux perf" import.
pub fn perf_script(r: &Recording, f: &Filter, sym: &mut Symbolizer) -> String {
    let mut out = String::new();
    for (e, tid, frames) in samples(r, f) {
        let name = r.threads.get(&(e.pid, tid)).map_or_else(|| tid.to_string(), |t| t.0.clone());
        let comm: String = name.chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect();
        let _ = writeln!(out, "{comm} {}/{tid} {:.6}: 10101010 cpu-clock:", e.pid, e.real_ns as f64 / 1e9);
        for (i, &a) in frames.iter().enumerate() {
            for fr in sym.frames(a, i == 0) {
                let _ = writeln!(out, "\t{a:x} {} (fastrsc)", fr.function);
            }
        }
        out.push('\n');
    }
    out
}

/// The CPU samples as folded stacks, `thread;outermost;…;innermost count`.
pub fn folded(r: &Recording, f: &Filter, sym: &mut Symbolizer) -> String {
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for (e, tid, frames) in samples(r, f) {
        let mut line = r.threads.get(&(e.pid, tid)).map_or_else(|| tid.to_string(), |t| t.0.clone());
        for n in sym.names_outermost_first(&frames) {
            line.push(';');
            line.push_str(&n.replace(';', ":"));
        }
        *counts.entry(line).or_default() += 1;
    }
    counts.into_iter().map(|(l, c)| format!("{l} {c}\n")).collect()
}

/// A fatal signal's report (crate::fatal) with its stack's addresses symbolized.
pub fn fatal(text: &str, sym: &mut Symbolizer) -> String {
    let mut out = String::new();
    let mut first = true;
    for line in text.lines() {
        let t = line.trim();
        if let Some(hex) = t.strip_prefix("0x")
            && let Ok(a) = u64::from_str_radix(hex, 16)
        {
            for fr in sym.frames(a, first) {
                let _ = writeln!(out, "  {t} {} {}", fr.function, fr.location);
            }
            first = false;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}
