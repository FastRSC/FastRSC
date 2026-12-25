//! `Servers`: the servers under load: one Postgres for the deployment, and one JVM per realm booting its worlds with
//! `fastrsc.backbone.Main`. Each JVM has an explicit heap, generational ZGC, compact object headers (design §5) and a
//! flight recording of the run (execution samples every 10 ms, each thread's allocation every second). Given a CPU
//! list, the JVMs start under `taskset` and Postgres's processes are moved onto it once up; the processes it forks
//! later inherit it.
//!
//! A `--jar` that is not a jar is the Rust daemon's deployment binary, run on the same deployment file with no JVM
//! flags and so no recording.

use crate::bench;
use crate::embedded_pg::EmbeddedPostgres;
use crate::error::{Res, fail};
use std::collections::HashMap;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// `Process.destroy`: SIGTERM.
pub fn terminate(pid: u32) {
    if let Some(p) = rustix::process::Pid::from_raw(pid as i32) {
        let _ = rustix::process::kill_process(p, rustix::process::Signal::TERM);
    }
}

fn kill(pid: u32) {
    if let Some(p) = rustix::process::Pid::from_raw(pid as i32) {
        let _ = rustix::process::kill_process(p, rustix::process::Signal::KILL);
    }
}

/// `Process.exitValue`: the code, or 128 and the signal that ended it.
pub fn exit_value(status: std::process::ExitStatus) -> i32 {
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// A server running, how to find its memory, and how to stop it.
pub struct Launched {
    pub name: String,
    pub process: Child,
}

impl Launched {
    pub fn pid(&self) -> i64 {
        i64::from(self.process.id())
    }

    /// `Process.isAlive`.
    pub fn alive(&mut self) -> bool {
        matches!(self.process.try_wait(), Ok(None))
    }

    /// `Process.exitValue` of one that exited.
    pub fn exit_value(&mut self) -> i32 {
        self.process.try_wait().ok().flatten().map_or(-1, exit_value)
    }

    /// SIGTERM, which the server's shutdown hook answers with everyone's save.
    pub fn stop(&mut self) -> i64 {
        let t0 = Instant::now();
        terminate(self.process.id());
        let deadline = t0 + Duration::from_secs(600);
        let status = loop {
            match self.process.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                _ => {
                    bench::log(&format!("{} did not stop in 600 s: killed", self.name));
                    kill(self.process.id());
                    break self.process.wait().expect("a killed process's exit");
                }
            }
        };
        let ms = t0.elapsed().as_millis() as i64;
        bench::log(&format!("{} exited with {} after {} ms", self.name, exit_value(status), ms));
        ms
    }
}

/// The deployment's Postgres: embedded, its data under `dir`, settings as `deploy/postgresql.conf`'s. pglz stands in
/// for its lz4, which the embedded binaries are built without: about lz4's WAL, at more of Postgres's CPU
/// (docs/schema.md §3.3).
pub fn postgres(opts: &HashMap<String, String>, dir: &Path, cpus: Option<&str>) -> Res<EmbeddedPostgres> {
    let get = |k: &str, d: &str| opts.get(k).cloned().unwrap_or_else(|| d.to_string());
    let mut settings: Vec<(&str, String)> = Vec::new();
    if opts.contains_key("pg-statements") {
        settings.push(("shared_preload_libraries", "pg_stat_statements".into()));
    }
    settings.extend([
        ("shared_buffers", get("pg-shared-buffers", "512MB")),
        ("max_connections", "200".into()),
        ("work_mem", "4MB".into()),
        ("max_wal_size", "4GB".into()),
        ("checkpoint_timeout", "15min".into()),
        ("wal_compression", "pglz".into()),
        ("default_toast_compression", "pglz".into()),
        ("synchronous_commit", get("pg-synchronous-commit", "on")),
        ("track_io_timing", "on".into()),
        ("track_wal_io_timing", "on".into()),
    ]);
    let pg = EmbeddedPostgres::start(dir, &settings)?;
    if let Some(cpus) = cpus {
        pin(pg.postmaster()?, cpus)?;
    }
    Ok(pg)
}

/// The process and its descendants, from `/proc`'s parent links (`ProcessHandle.descendants`).
pub fn tree(pid: i64) -> Vec<i64> {
    let mut parents: Vec<(i64, i64)> = Vec::new();
    if let Ok(procs) = std::fs::read_dir("/proc") {
        for e in procs.flatten() {
            let Ok(p) = e.file_name().to_string_lossy().parse::<i64>() else {
                continue;
            };
            if let Ok(stat) = std::fs::read_to_string(e.path().join("stat"))
                && let Some(at) = stat.rfind(')')
                && let Some(ppid) = stat[at + 2..].split(' ').nth(1).and_then(|f| f.parse::<i64>().ok())
            {
                parents.push((p, ppid));
            }
        }
    }
    let mut out = vec![pid];
    let mut i = 0;
    while i < out.len() {
        let parent = out[i];
        for &(p, pp) in &parents {
            if pp == parent && !out.contains(&p) {
                out.push(p);
            }
        }
        i += 1;
    }
    out
}

/// Every thread of the process and of its descendants onto `cpus`.
pub fn pin(pid: i64, cpus: &str) -> Res<()> {
    for p in tree(pid) {
        Command::new("taskset")
            .args(["-a", "-cp", cpus, &p.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
    }
    Ok(())
}

/// The JVM the servers run on: `$JAVA_HOME/bin/java`, else `java` on the path (the Java tool's fallback when its own
/// JVM's command is unknown).
pub fn java() -> String {
    match std::env::var("JAVA_HOME") {
        Ok(h) if !h.is_empty() => Path::new(&h).join("bin/java").to_string_lossy().into_owned(),
        _ => "java".into(),
    }
}

pub fn jvm(opts: &HashMap<String, String>, jfr: &Path, heap: &str, cpus: Option<&str>) -> Vec<String> {
    let mut cmd: Vec<String> = Vec::new();
    if let Some(cpus) = cpus {
        cmd.extend(["taskset".into(), "-c".into(), cpus.to_string()]);
    }
    let repo = jfr.with_file_name(format!(
        "{}.repo",
        jfr.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
    ));
    cmd.extend([
        java(),
        format!("-Xms{heap}"),
        format!("-Xmx{heap}"),
        "-XX:+UseZGC".into(),
        "-XX:+UseCompactObjectHeaders".into(),
        // The repository on the data volume beside the recording, the root disk being nearly full.
        format!("-XX:FlightRecorderOptions=repository={}", repo.display()),
        format!(
            "-XX:StartFlightRecording=filename={},settings=default,dumponexit=true,maxsize=6g,\
             jdk.ExecutionSample#period=10ms,jdk.ThreadAllocationStatistics#period=1s",
            jfr.display()
        ),
        "--enable-native-access=ALL-UNNAMED".into(),
        "--add-exports".into(),
        "java.base/jdk.internal.vm=ALL-UNNAMED".into(),
    ]);
    if let Some(extra) = opts.get("server-jvm")
        && !fastrsc_java::string::is_blank(extra)
    {
        cmd.extend(extra.split_whitespace().map(str::to_string));
    }
    cmd
}

/// Where the Rust daemon's flight recorder writes (`FASTRSC_FREC`), under the bench's directory.
pub const FREC: &str = "frec";

/// Each world's ticks, `<world name>.tsv`, as `fastrsc-frec ticks` writes them from the recording, under the bench's
/// directory: its tick rows in the report, as a JVM's `fastrsc.Tick` events are.
pub const TICKS: &str = "ticks";

/// One world of a deployment file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub number: i32,
    pub name: String,
    pub realm: String,
    pub conf: String,
    pub port: u16,
}

/// `cmd` started in `dir`, its output and errors both into `out`.
pub fn start(cmd: &[String], dir: &Path, out: &Path) -> Res<Child> {
    start_with(cmd, dir, out, &[])
}

/// [`start`] with these variables in its environment.
pub fn start_with(cmd: &[String], dir: &Path, out: &Path, env: &[(&str, &Path)]) -> Res<Child> {
    let log = std::fs::File::create(out)?;
    let err = log.try_clone()?;
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]).current_dir(dir).stdin(Stdio::null()).stdout(log).stderr(err);
    for (k, v) in env {
        c.env(k, v);
    }
    Ok(c.spawn()?)
}

fn absolute(p: &str) -> Res<PathBuf> {
    Ok(std::path::absolute(p)?)
}

/// `fastrsc.backbone.Main` on a deployment file of its own: the given worlds on the deployment's database and
/// Postgres's bus (more than one JVM shares the deployment).
#[allow(clippy::too_many_arguments)]
pub fn deployment(
    opts: &HashMap<String, String>,
    out: &Path,
    name: &str,
    root: &Path,
    url: &str,
    worlds: &[World],
    heap: &str,
    cpus: Option<&str>,
    memory_bus: bool,
) -> Res<Launched> {
    let mut lines: Vec<String> = vec![
        format!("database.url = {url}"),
        "database.user = postgres".into(),
        format!("database.pool = {}", opts.get("pool").cloned().unwrap_or_else(|| 8.max(4 * worlds.len()).to_string())),
        format!("bus = {}", if memory_bus { "memory" } else { "postgres" }),
        "expiry_seconds = 60".into(),
        "heartbeat_seconds = 5".into(),
        "bus_retention_minutes = 60".into(),
        "realms = radium, kimchi".into(),
    ];
    for w in worlds {
        let at = format!("world.{}.", w.number);
        // --feed: each world's feed on, read by nothing.
        let feed = if opts.contains_key("feed") { ", world_feed=on" } else { "" };
        lines.extend([
            format!("{at}name = {}", w.name),
            format!("{at}realm = {}", w.realm),
            format!("{at}data_root = {}", root.display()),
            format!("{at}conf = {}", w.conf),
            format!("{at}overrides = server_port={}{feed}", w.port),
            format!("{at}take_over = true"),
            format!("{at}store_lanes = {}", opts.get("store-lanes").map_or("8", String::as_str)),
            format!("{at}log_dir = {}", out.join(format!("logs-{}", w.name)).display()),
        ]);
    }
    // --deployment-extra: a file of further deployment lines (the hosted engine's `hosted.*`), appended as they are.
    if let Some(extra) = opts.get("deployment-extra") {
        lines.extend(std::fs::read_to_string(extra)?.lines().map(str::to_string));
    }
    lines.push(String::new());
    let props = out.join(format!("{name}.properties"));
    std::fs::write(&props, lines.join("\n") + "\n")?;
    let jar = absolute(opts.get("jar").map_or("", String::as_str))?;
    let mut cmd: Vec<String>;
    let mut env: Vec<(&str, &Path)> = Vec::new();
    let frec = out.join(FREC);
    if jar.extension().is_some_and(|e| e == "jar") {
        cmd = jvm(opts, &out.join(format!("{name}.jfr")), heap, cpus);
        cmd.extend([
            "-cp".into(),
            jar.display().to_string(),
            "fastrsc.backbone.Main".into(),
            props.display().to_string(),
        ]);
    } else {
        cmd = Vec::new();
        if let Some(cpus) = cpus {
            cmd.extend(["taskset".into(), "-c".into(), cpus.to_string()]);
        }
        cmd.extend([jar.display().to_string(), props.display().to_string()]);
        env.push(("FASTRSC_FREC", &frec));
    }
    bench::log(&format!("starting {}", cmd.join(" ")));
    let p = start_with(&cmd, root, &out.join(format!("{name}.out")), &env)?;
    Ok(Launched { name: name.to_string(), process: p })
}

/// The reference's tick, a call of `Server.run` holding an NPC pass (Server.java:695-770), and the phases it benches
/// once a tick, traced as methods without stacks: a tick is a poll that holds an NPC pass. Tracing `Server.bench`
/// would flood the recording with every event and packet it also times (GameTickEvent.java:44,
/// Player.java:2474-2483).
pub const REFERENCE_TICK: &str = "com.openrsc.server.Server::run";
pub const REFERENCE_PHASES: [&str; 5] = [
    "com.openrsc.server.event.rsc.handler.GameEventHandler::processNonPlayerEvents",
    "com.openrsc.server.GameStateUpdater::processNpcs",
    "com.openrsc.server.GameStateUpdater::executePidlessCatching",
    "com.openrsc.server.model.world.World::processGlobalMessageQueue",
    "com.openrsc.server.GameStateUpdater::doCleanup",
];

/// `String.replaceAll` with a regex the Java tool's literals hold.
fn replace_all(s: &str, regex: &str, replacement: &str) -> Res<String> {
    fastrsc_java::regex::replace_all(s, regex, replacement).map_err(|e| crate::error::Error(format!("{e:?}")))
}

/// The reference jar (upstream with the harness's patches, off live) run live, `com.openrsc.server.Server <conf>` in
/// a data root of its own: the stock conf with its two ports moved, and `connections.conf` naming MySQL on the
/// bench's MariaDB, as upstream's live servers run.
#[allow(clippy::too_many_arguments)]
pub fn reference(
    opts: &HashMap<String, String>,
    out: &Path,
    name: &str,
    source: &Path,
    w: &World,
    ws_port: u16,
    db_port: u16,
    heap: &str,
    cpus: Option<&str>,
) -> Res<Launched> {
    let root = out.join("refroot");
    std::fs::create_dir_all(&root)?;
    let mut entries: Vec<PathBuf> = std::fs::read_dir(source)?.flatten().map(|e| e.path()).collect();
    entries.sort();
    for e in entries {
        let n = e.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if ["logs", "ipbans.txt", "ipmutes.txt", "inc", "avatars"].contains(&n.as_str()) || root.join(&n).exists() {
            continue;
        }
        if n == w.conf {
            let text = std::fs::read_to_string(&e)?;
            let text = replace_all(&text, "(?m)^(\\s*)server_port:.*$", &format!("$1server_port: {}", w.port))?;
            let text = replace_all(&text, "(?m)^(\\s*)ws_server_port:.*$", &format!("$1ws_server_port: {ws_port}"))?;
            std::fs::write(root.join(&n), text)?;
        } else if n == "connections.conf" {
            let text = std::fs::read_to_string(&e)?;
            let text = replace_all(&text, "(?m)^db_type:.*$", "db_type: mysql")?;
            let text = replace_all(&text, "(?m)^(\\s*)db_host:.*$", &format!("$1db_host: 127.0.0.1:{db_port}"))?;
            let text =
                replace_all(&text, "(?m)^(\\s*)db_user:.*$", &format!("$1db_user: {}", crate::mariadb_server::USER))?;
            std::fs::write(root.join(&n), text)?;
        } else {
            std::os::unix::fs::symlink(&e, root.join(&n))?;
        }
    }
    let mut cmd = jvm(opts, &out.join(format!("{name}.jfr")), heap, cpus);
    let mut trace = REFERENCE_TICK.to_string();
    for ph in REFERENCE_PHASES {
        trace.push(';');
        trace.push_str(ph);
    }
    for c in cmd.iter_mut() {
        if c.starts_with("-XX:StartFlightRecording=") {
            c.push_str(&format!(",jdk.MethodTrace#filter={trace},jdk.MethodTrace#stackTrace=false"));
        }
    }
    let Some(ref_jar) = opts.get("ref-jar") else {
        return fail("the reference's run needs --ref-jar");
    };
    cmd.extend([
        "-cp".into(),
        absolute(ref_jar)?.display().to_string(),
        "com.openrsc.server.Server".into(),
        w.conf.clone(),
    ]);
    bench::log(&format!("starting {}", cmd.join(" ")));
    let p = start(&cmd, &root, &out.join(format!("{name}.out")))?;
    Ok(Launched { name: name.to_string(), process: p })
}
