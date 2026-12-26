//! What an operator reads of a running process, set up before its worlds boot: the flight recorder
//! (`fastrsc_frec`), the fatal-signal report, the control socket (`fastrsc-ctl`), and two signals: SIGQUIT prints every
//! thread's stack to standard error (the journal), as a JVM's thread dump does; SIGUSR2 dumps the recorder's last minute.
//!
//! Its keys, in a deployment's file (unknown to the world's confs):
//!
//! | key | default | |
//! |---|---|---|
//! | `frec.dir` | unset: no recorder | the repository: a file each ten minutes, `dumps/` beside them, the fatal-signal reports |
//! | `frec.max_age_hours` | 24 | files older go |
//! | `frec.max_size_mb` | 1024 | the oldest go past it |
//! | `frec.world_detail_mb` | 8 | each world's ring of its packets and turns, its last 30 to 60 s at a busy world's rate |
//! | `control.socket` | `$RUNTIME_DIRECTORY/control.sock`, else none | the control socket |
//!
//! `FASTRSC_FREC` names the repository in place of `frec.dir`, for a process started without a deployment's file.

use crate::deployment::{Beside, Phase, Worlds};
use fastrsc_frec::control::{self, Handler};
use fastrsc_server::ops::journal::{self, Level};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// The settings the keys give, relative paths from `base`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpsSettings {
    pub frec: Option<fastrsc_frec::Settings>,
    pub control: Option<PathBuf>,
}

impl OpsSettings {
    pub fn of(keys: &BTreeMap<String, String>, base: &Path) -> Result<OpsSettings, String> {
        let at = |p: &str| {
            let p = PathBuf::from(p);
            if p.is_relative() { base.join(p) } else { p }
        };
        let number = |k: &str, default: u64| -> Result<u64, String> {
            keys.get(k).map_or(Ok(default), |v| v.trim().parse().map_err(|_| format!("{k}: not a number: {v}")))
        };
        let dir =
            std::env::var("FASTRSC_FREC").ok().filter(|d| !d.is_empty()).or_else(|| keys.get("frec.dir").cloned());
        let frec = match dir {
            None => None,
            Some(d) => {
                let mut s = fastrsc_frec::Settings::new(&at(d.trim()));
                s.max_age = Duration::from_secs(number("frec.max_age_hours", 24)? * 3600);
                s.max_bytes = number("frec.max_size_mb", 1024)? << 20;
                s.world_detail_bytes = (number("frec.world_detail_mb", 8)? << 20) as usize;
                Some(s)
            }
        };
        let control = match keys.get("control.socket") {
            Some(p) => Some(at(p.trim())),
            None => std::env::var_os("RUNTIME_DIRECTORY").map(|d| PathBuf::from(d).join("control.sock")),
        };
        Ok(OpsSettings { frec, control })
    }
}

/// The allocator's figures for the recorder: allocated, active, resident, retained, metadata.
#[cfg(feature = "jemalloc")]
fn allocator_figures() -> Option<[i64; 5]> {
    use tikv_jemalloc_ctl::{epoch, stats};
    epoch::advance().ok()?;
    Some([
        stats::allocated::read().ok()? as i64,
        stats::active::read().ok()? as i64,
        stats::resident::read().ok()? as i64,
        stats::retained::read().ok()? as i64,
        stats::metadata::read().ok()? as i64,
    ])
}

/// The worlds the control socket's commands reach, once they are up.
static WORLDS: OnceLock<Arc<Worlds>> = OnceLock::new();
static BESIDE: OnceLock<Arc<dyn Beside>> = OnceLock::new();

/// The recorder, the fatal-signal report, the signals and the control socket started, as `s` has them; what failed is
/// logged and the process runs on without it.
pub fn start(s: &OpsSettings) {
    fastrsc_frec::stacks::install();
    if let Some(f) = &s.frec {
        #[cfg(feature = "jemalloc")]
        fastrsc_frec::recorder::allocator_figures(allocator_figures);
        match fastrsc_frec::start(f.clone()) {
            Ok(()) => println!("frec recording to {}", f.dir.display()),
            Err(e) => journal::eprint(Level::Error, &format!("ERROR: frec is off: {e}")),
        }
        if let Err(e) = fastrsc_frec::fatal::install(&f.dir) {
            journal::eprint(Level::Error, &format!("ERROR: no fatal-signal report: {e}"));
        }
    }
    signals();
    if let Some(path) = &s.control {
        match control::serve(path, handler()) {
            Ok(p) => println!("control socket on {}", p.display()),
            Err(e) => journal::eprint(Level::Error, &format!("ERROR: no control socket: {e}")),
        }
    }
}

/// The control socket's commands reach `worlds` from now on.
pub fn worlds(worlds: &Arc<Worlds>) {
    let _ = WORLDS.set(worlds.clone());
}

/// `status` shows what runs beside the worlds ([`Beside::status`]) from now on.
pub fn beside(b: &Arc<dyn Beside>) {
    let _ = BESIDE.set(b.clone());
}

fn signals() {
    use signal_hook::consts::{SIGQUIT, SIGUSR2};
    match signal_hook::iterator::Signals::new([SIGQUIT, SIGUSR2]) {
        Err(e) => journal::eprint(Level::Error, &format!("ERROR: no thread dump on SIGQUIT: {e}")),
        Ok(mut signals) => {
            let _ = std::thread::Builder::new().name("ops signals".to_string()).spawn(move || {
                for signal in signals.forever() {
                    if signal == SIGQUIT {
                        // Its own thread: symbolizing takes seconds the first time, a SIGUSR2 meanwhile is not held up.
                        let _ = std::thread::Builder::new().name("thread dump".to_string()).spawn(|| {
                            let stacks = fastrsc_frec::stacks::capture(Duration::from_secs(2));
                            let mut symbols = fastrsc_frec::symbols::Symbolizer::of_process();
                            let text = fastrsc_frec::stacks::print(&stacks, &mut symbols);
                            let _ = std::io::stderr().write_all(format!("thread dump:\n{text}").as_bytes());
                        });
                    } else {
                        match fastrsc_frec::dump_named("signal") {
                            Ok(d) => eprintln!("frec dump written: {} ({} bytes)", d.path.display(), d.bytes),
                            Err(e) => eprintln!("frec dump: {e}"),
                        }
                    }
                }
            });
        }
    }
}

const COMMANDS: &str = "\
status                       each world: number, name, realm, port, players, tick times, countdown; each realm; its bots
players [WORLD]              each player online: world, index, name, character id, position
update SECONDS [REASON]      every world's update countdown, its players told, then the stop
restart SECONDS              every world's restart countdown
memory                       the allocator's, content's regions' and the kernel's figures for the process
heap PATH                    a heap profile (jemalloc's prof.dump) to PATH: jeprof reads it
";

fn handler() -> Handler {
    Arc::new(|words: &[&str], out: &mut dyn Write| -> Result<bool, String> {
        let w = |e: std::io::Error| e.to_string();
        match words {
            [] | ["help"] => {
                out.write_all(COMMANDS.as_bytes()).map_err(w)?;
                out.write_all(control::COMMANDS.as_bytes()).map_err(w)?;
            }
            ["memory"] => memory(out).map_err(w)?,
            ["heap", path] => heap(path, out)?,
            ["status"] => status(out)?,
            ["players", rest @ ..] => {
                let only: Option<i32> = match rest.first() {
                    Some(v) => Some(v.parse().map_err(|_| format!("not a world's number: {v}"))?),
                    None => None,
                };
                players(only, out)?;
            }
            ["update", seconds, reason @ ..] => {
                let seconds: i32 = seconds.parse().map_err(|_| format!("not seconds: {seconds}"))?;
                for world in reached()?.worlds() {
                    let started = world.server.update(seconds, &reason.join(" "))?;
                    writeln!(
                        out,
                        "world {}: {}",
                        world.config.number,
                        if started { "counting down" } else { "a countdown runs already" }
                    )
                    .map_err(w)?;
                }
            }
            ["restart", seconds] => {
                let seconds: i32 = seconds.parse().map_err(|_| format!("not seconds: {seconds}"))?;
                for world in reached()?.worlds() {
                    let started = world.server.restart(seconds)?;
                    writeln!(
                        out,
                        "world {}: {}",
                        world.config.number,
                        if started { "counting down" } else { "a countdown runs already" }
                    )
                    .map_err(w)?;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    })
}

fn reached() -> Result<&'static Arc<Worlds>, String> {
    WORLDS.get().ok_or_else(|| "the worlds are not up yet".to_string())
}

fn status(out: &mut dyn Write) -> Result<(), String> {
    let w = |e: std::io::Error| e.to_string();
    writeln!(out, "pid\t{}", std::process::id()).map_err(w)?;
    writeln!(out, "world\tname\trealm\tport\tplayers\ttick\tp50_ms\tp99_ms\tmax_ms\tcountdown_s").map_err(w)?;
    for world in reached()?.worlds() {
        let read = world.server.call(|server| {
            let left = server.countdown.time_until_shutdown(&server.world);
            Ok((server.world.roster.players().len(), server.world.tick(), if left < 0 { left } else { left / 1000 }))
        });
        let t = world.server.tick_times().summary();
        let (players, tick, countdown) = match read {
            Ok((p, t, c)) => (p.to_string(), t.to_string(), c.to_string()),
            Err(e) => (format!("? ({e})"), "?".to_string(), "?".to_string()),
        };
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{players}\t{tick}\t{:.1}\t{:.1}\t{:.1}\t{countdown}",
            world.config.number,
            world.config.name,
            world.config.realm,
            world.server.port(),
            t.p50_us as f64 / 1000.0,
            t.p99_us as f64 / 1000.0,
            t.max_us as f64 / 1000.0
        )
        .map_err(w)?;
    }
    writeln!(out, "realm\tstate\tboots\texits").map_err(w)?;
    for r in reached()?.realms() {
        let state = match &r.phase {
            Phase::Up => "up".to_string(),
            Phase::Restarting { status, at } => format!(
                "down: status {status}, booting again in {} s",
                at.saturating_duration_since(std::time::Instant::now()).as_secs()
            ),
            Phase::Down { status, why } => format!("down: status {status} ({why}), not booting again"),
        };
        let exits: Vec<String> = r.exits.iter().map(i32::to_string).collect();
        let exits = if exits.is_empty() { "-".to_string() } else { exits.join(",") };
        writeln!(out, "{}\t{state}\t{}\t{exits}", r.name, r.starts).map_err(w)?;
    }
    let beside = BESIDE.get().map(|b| b.status()).unwrap_or_default();
    if !beside.is_empty() {
        writeln!(out, "realm\tbots").map_err(w)?;
    }
    for (realm, bots) in beside {
        writeln!(out, "{realm}\t{bots}").map_err(w)?;
    }
    Ok(())
}

fn players(only: Option<i32>, out: &mut dyn Write) -> Result<(), String> {
    let w = |e: std::io::Error| e.to_string();
    writeln!(out, "world\tindex\tname\tcharacter\tx\ty").map_err(w)?;
    for world in reached()?.worlds() {
        if only.is_some_and(|n| n != world.config.number) {
            continue;
        }
        let rows = world.server.call(|server| {
            let world = &server.world;
            Ok(world
                .roster
                .players()
                .iter()
                .map(|&p| {
                    let pl = world.player(p);
                    (pl.index, pl.username.clone(), pl.database_id(), pl.mob.x, pl.mob.y)
                })
                .collect::<Vec<_>>())
        })?;
        for (index, name, id, x, y) in rows {
            writeln!(out, "{}\t{index}\t{name}\t{id}\t{x}\t{y}", world.config.number).map_err(w)?;
        }
    }
    Ok(())
}

fn memory(out: &mut dyn Write) -> std::io::Result<()> {
    writeln!(out, "allocator\t{}", crate::allocator::NAME)?;
    #[cfg(feature = "jemalloc")]
    if let Some(f) = allocator_figures() {
        for (name, v) in ["allocated", "active", "resident", "retained", "metadata"].iter().zip(f) {
            writeln!(out, "{name}\t{v}")?;
        }
    }
    let (kept, freed) = fastrsc_content_api::regions::stats();
    writeln!(out, "content.regions_kept\t{kept}")?;
    writeln!(out, "content.regions_freed\t{freed}")?;
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in status.lines().filter(|l| l.starts_with("Vm") || l.starts_with("Rss") || l.starts_with("Threads")) {
        let (k, v) = line.split_once(':').unwrap_or((line, ""));
        writeln!(out, "{k}\t{}", v.trim())?;
    }
    if let Ok(cg) = std::fs::read_to_string("/proc/self/cgroup")
        && let Some(path) = cg.lines().find_map(|l| l.strip_prefix("0::"))
    {
        for f in ["memory.current", "memory.peak", "memory.max", "memory.swap.current"] {
            if let Ok(v) = std::fs::read_to_string(format!("/sys/fs/cgroup{path}/{f}")) {
                writeln!(out, "cgroup.{f}\t{}", v.trim())?;
            }
        }
    }
    Ok(())
}

#[cfg(feature = "jemalloc")]
fn heap(path: &str, out: &mut dyn Write) -> Result<(), String> {
    fastrsc_frec::heap::dump(path)?;
    writeln!(out, "{path}").map_err(|e| e.to_string())
}

#[cfg(not(feature = "jemalloc"))]
fn heap(_path: &str, _out: &mut dyn Write) -> Result<(), String> {
    Err("a heap profile needs the jemalloc build".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_shows_content_regions() {
        let mut out = Vec::new();
        memory(&mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let (kept, freed) = fastrsc_content_api::regions::stats();
        for (name, at_least) in [("content.regions_kept", kept), ("content.regions_freed", freed)] {
            let line = text.lines().find_map(|l| l.strip_prefix(name).and_then(|v| v.strip_prefix('\t')));
            let shown: u64 = line.and_then(|v| v.parse().ok()).unwrap_or_else(|| panic!("{name} in {text}"));
            assert!(shown >= at_least, "{name} {shown} below {at_least}");
        }
    }

    #[test]
    fn the_keys_give_the_recorder_and_the_socket_relative_to_the_file() {
        let keys: BTreeMap<String, String> = [
            ("frec.dir", "frec"),
            ("frec.max_age_hours", "2"),
            ("frec.max_size_mb", "64"),
            ("control.socket", "/run/x/control.sock"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let s = OpsSettings::of(&keys, Path::new("/etc/fastrsc")).unwrap();
        let f = s.frec.unwrap();
        assert_eq!(f.dir, Path::new("/etc/fastrsc/frec"));
        assert_eq!(f.max_age, Duration::from_secs(7200));
        assert_eq!(f.max_bytes, 64 << 20);
        assert_eq!(s.control.unwrap(), Path::new("/run/x/control.sock"));
        let bad: BTreeMap<String, String> =
            [("frec.dir".to_string(), "f".to_string()), ("frec.max_size_mb".to_string(), "lots".to_string())]
                .into_iter()
                .collect();
        assert_eq!(OpsSettings::of(&bad, Path::new("/")).unwrap_err(), "frec.max_size_mb: not a number: lots");
    }
}
