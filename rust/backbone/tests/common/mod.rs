//! What the store's tests run on: a Postgres of their own, started from the binaries the Java tests' embedded one
//! unpacks (tools/embedded-postgres), on a port no other test's server here is given, and the Java server's jar.

#![allow(dead_code)]

use fastrsc_backbone::sql::{Conn, Target};
use rustix::fs::{FlockOperation, fcntl_lock};
use std::fs::File;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Whether a missing input skips its test: `FASTRSC_PUBLIC=true`, for a checkout without the build's outputs.
pub fn public_mode() -> bool {
    std::env::var("FASTRSC_PUBLIC").is_ok_and(|v| v == "true")
}

/// `what` is missing: skipped (none) in the public mode, a failure otherwise.
fn missing<T>(what: &str) -> Option<T> {
    if public_mode() {
        eprintln!("skipped: {what}");
        return None;
    }
    panic!("{what}; FASTRSC_PUBLIC=true skips the tests that need it");
}

/// The directory of `postgres` and `initdb`: `FASTRSC_PG_BIN` (`:embedded-postgres:binaries` names it), else where the
/// embedded Postgres of the Java tests unpacked its binaries on this machine.
pub fn pg_bin() -> Option<PathBuf> {
    let has = |dir: &Path| dir.join("postgres").is_file() && dir.join("initdb").is_file();
    if let Ok(named) = std::env::var("FASTRSC_PG_BIN") {
        let dir = PathBuf::from(&named);
        return if has(&dir) {
            Some(dir)
        } else {
            missing(&format!("no postgres and initdb in FASTRSC_PG_BIN ({named})"))
        };
    }
    let unpacked = Path::new("/tmp/embedded-pg");
    let mut found: Vec<PathBuf> = std::fs::read_dir(unpacked)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("bin"))
        .filter(|bin| has(bin))
        .collect();
    found.sort();
    match found.pop() {
        Some(dir) => Some(dir),
        None => missing(&format!(
            "no Postgres binaries: FASTRSC_PG_BIN names none and {} holds none (:embedded-postgres:binaries unpacks them)",
            unpacked.display()
        )),
    }
}

/// The Java server's jar with everything it runs on: `FASTRSC_SERVER_JAR`, else `:server:fatJar`'s in this checkout.
pub fn server_jar() -> Option<PathBuf> {
    let path = std::env::var("FASTRSC_SERVER_JAR").map_or_else(
        |_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/build/libs/fastrsc-server.jar")),
        PathBuf::from,
    );
    if path.is_file() {
        return Some(path);
    }
    missing(&format!(
        "no server jar at {} (:server:fatJar builds it, FASTRSC_SERVER_JAR names another)",
        path.display()
    ))
}

/// The JDK's launcher: `FASTRSC_JAVA`, else `JAVA_HOME`'s, else the path's.
pub fn java() -> PathBuf {
    if let Ok(named) = std::env::var("FASTRSC_JAVA") {
        return PathBuf::from(named);
    }
    match std::env::var("JAVA_HOME") {
        Ok(home) => Path::new(&home).join("bin/java"),
        Err(_) => PathBuf::from("java"),
    }
}

/// A TCP port no other test's server on this machine is given while it is held, by `HeldPort`'s rule
/// (tools/embedded-postgres): from below the ephemeral range, held by a lock on `/tmp/fastrsc-ports/<port>.lock`,
/// the lock a JVM's `FileChannel.tryLock` takes, so the Java tests' servers and these never share one.
pub struct HeldPort {
    pub number: u16,
    _lock: File,
}

const FIRST: u32 = 20000;
const COUNT: u32 = 12000;

impl HeldPort {
    pub fn take() -> HeldPort {
        let dir = Path::new("/tmp/fastrsc-ports");
        std::fs::create_dir_all(dir).expect("the ports' directory");
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let start = (std::process::id() ^ nanos) % COUNT;
        for i in 0..COUNT {
            let port = (FIRST + (start + i) % COUNT) as u16;
            let file = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join(format!("{port}.lock")))
                .expect("a port's lock file");
            if fcntl_lock(&file, FlockOperation::NonBlockingLockExclusive).is_err() {
                continue;
            }
            // Something else listening on it: passed over.
            if TcpListener::bind(("0.0.0.0", port)).is_err() {
                continue;
            }
            return HeldPort { number: port, _lock: file };
        }
        panic!("no port free in {FIRST} to {}", FIRST + COUNT - 1);
    }
}

/// A Postgres server of the test's own, its data in a temporary directory, logging every statement to `log`.
pub struct Postgres {
    pub port: HeldPort,
    pub log: PathBuf,
    data: PathBuf,
    server: Child,
}

impl Postgres {
    /// Started as the Java tests start theirs (`TestPostgres`): small buffers, no fsync, no autovacuum.
    pub fn start(bin: &Path) -> Postgres {
        let port = HeldPort::take();
        let data = std::env::temp_dir().join(format!("fastrsc-backbone-test-{}-{}", std::process::id(), port.number));
        let _ = std::fs::remove_dir_all(&data);
        let made = Command::new(bin.join("initdb"))
            .args(["-A", "trust", "-U", "postgres", "-E", "UTF-8", "--no-sync", "-D"])
            .arg(&data)
            .stdout(Stdio::null())
            .output()
            .expect("initdb runs");
        assert!(made.status.success(), "initdb failed: {}", String::from_utf8_lossy(&made.stderr));
        let log = data.join("statements.log");
        let out = File::create(&log).expect("the server's log");
        let mut command = Command::new(bin.join("postgres"));
        command.arg("-D").arg(&data).arg("-p").arg(port.number.to_string());
        for setting in [
            "listen_addresses=127.0.0.1",
            "unix_socket_directories=",
            "shared_buffers=16MB",
            "max_connections=80",
            "work_mem=1MB",
            "maintenance_work_mem=8MB",
            "fsync=off",
            "synchronous_commit=off",
            "full_page_writes=off",
            "max_wal_size=64MB",
            "checkpoint_timeout=15min",
            "autovacuum=off",
            "timezone=UTC",
            "lc_messages=C",
            "log_statement=all",
            "log_line_prefix=|%p|%d|%a| ",
        ] {
            command.arg("-c").arg(setting);
        }
        let server = command.stdout(Stdio::null()).stderr(out).spawn().expect("postgres starts");
        let started = Postgres { port, log, data, server };
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if Conn::connect(&started.target("postgres", "fastrsc test start")).is_ok() {
                return started;
            }
            assert!(
                Instant::now() < until,
                "the Postgres on port {} did not answer within a minute",
                started.port.number
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn host(&self) -> String {
        format!("127.0.0.1:{}", self.port.number)
    }

    pub fn target(&self, database: &str, name: &str) -> Target {
        Target {
            host: "127.0.0.1".to_string(),
            port: self.port.number,
            database: database.to_string(),
            user: "postgres".to_string(),
            password: None,
            application_name: name.to_string(),
            connect_timeout: Duration::from_secs(5),
            socket_timeout: Duration::from_secs(60),
        }
    }

    pub fn statements(&self) -> String {
        String::from_utf8_lossy(&std::fs::read(&self.log).expect("the server's log")).into_owned()
    }
}

impl Drop for Postgres {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

/// Runs the Java side (tests/parity/StoreParity.java) on the server's jar; its standard output.
pub fn store_parity(jar: &Path, args: &[&str]) -> Result<String, String> {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parity/StoreParity.java");
    let ran = Command::new(java())
        .arg("-Duser.timezone=UTC")
        .arg("-cp")
        .arg(jar)
        .arg(source)
        .args(args)
        .output()
        .map_err(|e| format!("java did not start: {e}"))?;
    let out = String::from_utf8_lossy(&ran.stdout).into_owned();
    if ran.status.success() {
        Ok(out)
    } else {
        Err(format!("StoreParity {args:?} failed:\n{out}\n{}", String::from_utf8_lossy(&ran.stderr)))
    }
}
