//! `PersistServers`: the two servers of the persistence bench, each in a JVM of its own with a flight recording that
//! traces its store's calls (no stacks): the reference on MariaDB, and fastrsc's deployment on Postgres. A `--jar`
//! that is not a jar is the Rust daemon's deployment binary, run on the same deployment file with no JVM flags and so
//! no recording.

use crate::bench;
use crate::error::{Error, Res};
use crate::servers::{self, Launched};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The reference's store calls and every command its MySQL driver sends, one round trip each.
pub const REF_SAVE: &str = "com.openrsc.server.service.PlayerService::savePlayer";
pub const REF_LOAD: &str = "com.openrsc.server.service.PlayerService::loadPlayer";
pub const REF_LOGIN: &str = "com.openrsc.server.login.LoginRequest::processInternal";
pub const REF_ROUND_TRIP: &str = "com.mysql.cj.protocol.a.NativeProtocol::sendCommand";
pub const REF_TICK: &str = "com.openrsc.server.Server::run";
pub const REF_NPCS: &str = "com.openrsc.server.GameStateUpdater::processNpcs";

/// pgjdbc's wait for a round trip's results: one call per round trip.
pub const PG_ROUND_TRIP: &str = "org.postgresql.core.v3.QueryExecutorImpl::processResults";
pub const PG_STORE: &str = "fastrsc.backbone.store.PgCharacterStore";

/// The store's methods to trace: every transaction, and the calls that tell a save's (its session check), a claim's
/// (the holder's liveness) and a load's (the character read) apart.
pub const PG_TX: &str = "fastrsc.backbone.Database::transaction";
pub const PG_CHECK: &str = "fastrsc.backbone.store.PgCharacterStore::check";
pub const PG_ALIVE: &str = "fastrsc.backbone.store.PgCharacterStore::alive";
pub const PG_READ: &str = "fastrsc.backbone.store.PgCharacterStore::read";

fn get<'a>(opts: &'a HashMap<String, String>, k: &str, d: &'a str) -> &'a str {
    opts.get(k).map_or(d, String::as_str)
}

fn jar(opts: &HashMap<String, String>) -> Res<PathBuf> {
    Ok(std::path::absolute(opts.get("jar").ok_or_else(|| Error("--jar is required".into()))?)?)
}

pub fn jvm(opts: &HashMap<String, String>, out: &Path, trace: &str) -> Res<Vec<String>> {
    let heap = get(opts, "server-heap", "2g");
    let mut cmd: Vec<String> = vec![
        servers::java(),
        format!("-Xms{heap}"),
        format!("-Xmx{heap}"),
        "-XX:+UseZGC".into(),
        "-XX:+UseCompactObjectHeaders".into(),
        format!(
            "-XX:StartFlightRecording=filename={},settings=default,dumponexit=true,\
             jdk.ExecutionSample#period=20ms,jdk.ThreadAllocationStatistics#period=1s,\
             jdk.MethodTrace#filter={trace},jdk.MethodTrace#stackTrace={}",
            out.join("server.jfr").display(),
            get(opts, "stacks", "false")
        ),
        "--enable-native-access=ALL-UNNAMED".into(),
        "--add-exports".into(),
        "java.base/jdk.internal.vm=ALL-UNNAMED".into(),
    ];
    if let Some(extra) = opts.get("server-jvm")
        && !fastrsc_java::string::is_blank(extra)
    {
        for a in fastrsc_java::regex::split(fastrsc_java::string::trim(extra), "\\s+", 0)? {
            cmd.push(a.to_string());
        }
    }
    Ok(cmd)
}

fn start(cmd: &[String], out: &Path, dir: &Path) -> Res<Launched> {
    bench::log(&format!("starting {}", cmd.join(" ")));
    let process = servers::start(cmd, dir, &out.join("server.out"))?;
    Ok(Launched { name: "server".into(), process })
}

/// The reference jar run live, `com.openrsc.server.Server <conf>` in a data root of its own: the stock conf with its
/// two ports moved (and `auto_save` when asked), and `connections.conf` naming MySQL on the bench's MariaDB, as
/// upstream's live servers run.
#[allow(clippy::too_many_arguments)]
pub fn reference(
    opts: &HashMap<String, String>,
    out: &Path,
    source: &Path,
    conf: &str,
    port: i32,
    db_port: i32,
    auto_save: Option<&str>,
) -> Res<Launched> {
    let root = out.join("refroot");
    std::fs::create_dir_all(&root)?;
    for e in std::fs::read_dir(source)? {
        let e = e?.path();
        let name = e.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if ["logs", "ipbans.txt", "ipmutes.txt", "inc", "avatars"].contains(&name.as_str()) || root.join(&name).exists()
        {
            continue;
        }
        if name == conf {
            let text = std::fs::read_to_string(&e)?;
            let text = fastrsc_java::regex::replace_all(
                &text,
                "(?m)^(\\s*)server_port:.*$",
                &format!("$1server_port: {port}"),
            )?;
            let mut text = fastrsc_java::regex::replace_all(
                &text,
                "(?m)^(\\s*)ws_server_port:.*$",
                &format!("$1ws_server_port: {}", port + 1),
            )?;
            if let Some(a) = auto_save {
                text =
                    fastrsc_java::regex::replace_all(&text, "(?m)^(\\s*)auto_save:.*$", &format!("$1auto_save: {a}"))?;
            }
            std::fs::write(root.join(&name), text)?;
        } else if name == "connections.conf" {
            let text = std::fs::read_to_string(&e)?;
            let text = fastrsc_java::regex::replace_all(&text, "(?m)^db_type:.*$", "db_type: mysql")?;
            let text = fastrsc_java::regex::replace_all(
                &text,
                "(?m)^(\\s*)db_host:.*$",
                &format!("$1db_host: 127.0.0.1:{db_port}"),
            )?;
            let text = fastrsc_java::regex::replace_all(
                &text,
                "(?m)^(\\s*)db_user:.*$",
                &format!("$1db_user: {}", crate::mariadb_server::USER),
            )?;
            std::fs::write(root.join(&name), text)?;
        } else {
            std::os::unix::fs::symlink(&e, root.join(&name))?;
        }
    }
    let trace = [REF_SAVE, REF_LOAD, REF_LOGIN, REF_ROUND_TRIP, REF_TICK, REF_NPCS].join(";");
    let mut cmd = jvm(opts, out, &trace)?;
    cmd.extend(["-cp".into(), jar(opts)?.display().to_string(), "com.openrsc.server.Server".into(), conf.to_string()]);
    start(&cmd, out, &root)
}

/// The conf's `db_name`, else upstream's default.
pub fn db_name(conf: &Path) -> Res<String> {
    let text = std::fs::read_to_string(conf)?;
    let p = fastrsc_java::regex::Pattern::compile("(?m)^\\s*db_name:\\s*(\\S+)")?;
    let mut m = p.matcher(&text);
    if m.find()? { Ok(m.group(1)?.unwrap_or("").to_string()) } else { Ok("preservation".into()) }
}

/// `fastrsc.backbone.Main` on a deployment file: one world, realm radium, on the bench's Postgres.
pub fn deployment(
    opts: &HashMap<String, String>,
    out: &Path,
    root: &Path,
    conf: &str,
    port: i32,
    pg_url: &str,
    auto_save: Option<&str>,
) -> Res<Launched> {
    let props = out.join("deployment.properties");
    let lines = [
        format!("database.url = {pg_url}"),
        "database.user = postgres".into(),
        format!("database.pool = {}", get(opts, "pool", "8")),
        "bus = memory".into(),
        "expiry_seconds = 30".into(),
        "heartbeat_seconds = 5".into(),
        "bus_retention_minutes = 60".into(),
        "realms = radium".into(),
        "world.1.name = Bench".into(),
        "world.1.realm = radium".into(),
        format!("world.1.data_root = {}", root.display()),
        format!("world.1.conf = {conf}"),
        format!(
            "world.1.overrides = server_port={port}, server_name=Bench{}",
            auto_save.map_or(String::new(), |a| format!(", auto_save={a}"))
        ),
        "world.1.take_over = true".into(),
        format!("world.1.store_lanes = {}", get(opts, "lanes", "8")),
        format!("world.1.lazy_autosaves = {}", get(opts, "lazy-autosaves", "false")),
        format!("world.1.log_dir = {}", out.join("logs").display()),
        String::new(),
    ];
    std::fs::write(&props, lines.join("\n"))?;
    let jar = jar(opts)?;
    let mut cmd: Vec<String>;
    if jar.extension().is_some_and(|e| e == "jar") {
        let mut trace = [PG_TX, PG_CHECK, PG_ALIVE, PG_READ, PG_ROUND_TRIP].join(";");
        if let Some(extra) = opts.get("trace-extra") {
            trace.push(';');
            trace.push_str(extra);
        }
        cmd = jvm(opts, out, &trace)?;
        cmd.extend([
            "-cp".into(),
            jar.display().to_string(),
            "fastrsc.backbone.Main".into(),
            props.display().to_string(),
        ]);
    } else {
        cmd = vec![jar.display().to_string(), props.display().to_string()];
    }
    start(&cmd, out, root)
}
