//! One MariaDB per test binary, as the Java tests' `MariaDb` runs one per JVM: MariaDB4j's own amd64 binaries of
//! 11.4.5, started as MariaDB4j starts them (its install script, then the server with no defaults and its grants
//! off), kept small, and a fresh database per test on it. The binaries are `FASTRSC_MARIADB_BASE`'s, the directory
//! `bin/mariadbd`, `scripts/mariadb-install-db` and `libs/` are in (`:rust:mariadbBinaries` unpacks MariaDB4j's jar
//! there), else where the Java tests unpack them under the lab's data directory.

use super::common::{self, HeldPort};
use mysql::prelude::Queryable;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

const VERSION: &str = "11.4.5";
/// The server's user: its grants are off, so any password does.
pub const USER: &str = "root";

static SERVER: Mutex<Weak<MariaDb>> = Mutex::new(Weak::new());
static SEQ: AtomicU32 = AtomicU32::new(0);

pub struct MariaDb {
    base: PathBuf,
    port: HeldPort,
    dir: PathBuf,
    server: Mutex<Child>,
}

/// The binaries' directory, or none in the public mode without them.
fn base() -> Option<PathBuf> {
    let named = std::env::var("FASTRSC_MARIADB_BASE")
        .ok()
        .map(PathBuf::from)
        .or_else(|| lab_data().map(|d| d.join("mariadb").join(format!("base-{VERSION}"))));
    if let Some(dir) = &named
        && dir.join("bin/mariadbd").is_file()
    {
        return named;
    }
    let at = named.map_or("no path".to_string(), |p| p.display().to_string());
    if common::public_mode() {
        eprintln!("skipped: no MariaDB {VERSION} binaries at {at}");
        return None;
    }
    panic!(
        "no MariaDB {VERSION} binaries at {at} (bin/mariadbd): FASTRSC_MARIADB_BASE names them, :rust:mariadbBinaries \
         unpacks them, FASTRSC_PUBLIC=true skips the tests that need them"
    );
}

/// The lab's data directory, as buildSrc's `LabPaths` reads it: `FASTRSC_DATA`, else the checkout's ops/paths.env.
fn lab_data() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("FASTRSC_DATA")
        && !d.is_empty()
    {
        return Some(PathBuf::from(d));
    }
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ops/paths.env")).ok()?;
    let home = std::env::var("HOME").ok()?;
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == "FASTRSC_DATA").then(|| PathBuf::from(v.trim().replace("${HOME}", &home).replace("$HOME", &home)))
    })
}

/// The binary's MariaDB while any test holds it: started by the first, stopped after the last lets it go.
pub fn server() -> Option<Arc<MariaDb>> {
    let base = base()?;
    let mut held = SERVER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(m) = held.upgrade() {
        return Some(m);
    }
    let m = Arc::new(MariaDb::start(base));
    *held = Arc::downgrade(&m);
    Some(m)
}

impl MariaDb {
    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(self.base.join(program));
        c.env("LD_LIBRARY_PATH", self.base.join("libs"));
        c
    }

    fn start(base: PathBuf) -> MariaDb {
        let port = HeldPort::take();
        let dir = std::env::temp_dir().join(format!("fastrsc-mariadb-{}-{}", std::process::id(), port.number));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["data", "tmp"] {
            std::fs::create_dir_all(dir.join(d)).expect("the server's directories");
        }
        let mut install = Command::new(base.join("scripts/mariadb-install-db"));
        install.env("LD_LIBRARY_PATH", base.join("libs"));
        let made = install
            .arg("--no-defaults")
            .arg("--force")
            .arg("--skip-name-resolve")
            .arg("--auth-root-authentication-method=normal")
            .arg(format!("--basedir={}", base.display()))
            .arg(format!("--datadir={}", dir.join("data").display()))
            .arg(format!("--tmpdir={}", dir.join("tmp").display()))
            .output()
            .expect("mariadb-install-db runs");
        assert!(
            made.status.success(),
            "mariadb-install-db failed: {}{}",
            String::from_utf8_lossy(&made.stdout),
            String::from_utf8_lossy(&made.stderr)
        );
        let log = std::fs::File::create(dir.join("server.log")).expect("the server's log");
        let mut command = Command::new(base.join("bin/mariadbd"));
        command.env("LD_LIBRARY_PATH", base.join("libs"));
        command
            .arg("--no-defaults")
            .arg("--console")
            .arg(format!("--basedir={}", base.display()))
            .arg(format!("--datadir={}", dir.join("data").display()))
            .arg(format!("--tmpdir={}", dir.join("tmp").display()))
            .arg(format!("--port={}", port.number))
            .arg(format!("--socket={}", dir.join("s.sock").display()))
            .arg("--skip-grant-tables")
            .arg("--bind-address=127.0.0.1")
            // The box's memory is shared: a small buffer pool, nothing that only a busy server needs.
            .args([
                "--innodb-buffer-pool-size=64M",
                "--innodb-log-file-size=16M",
                "--innodb-flush-log-at-trx-commit=0",
                "--performance-schema=OFF",
                "--key-buffer-size=4M",
                "--aria-pagecache-buffer-size=8M",
                "--max-connections=32",
                "--skip-log-bin",
                "--skip-name-resolve",
                "--skip-ssl",
            ]);
        let server = command.stdout(Stdio::null()).stderr(log).spawn().expect("mariadbd starts");
        let m = MariaDb { base, port, dir, server: Mutex::new(server) };
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if m.connect("").is_ok() {
                return m;
            }
            assert!(
                Instant::now() < until,
                "the MariaDB on port {} did not answer within a minute: {}",
                m.port.number,
                std::fs::read_to_string(m.dir.join("server.log")).unwrap_or_default()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The JDBC URL of `database` as upstream connects (MySQLDatabaseConnection.java:40-41).
    pub fn url(&self, database: &str) -> String {
        format!("jdbc:mysql://127.0.0.1:{}/{database}?useSSL=false&serverTimezone=UTC", self.port.number)
    }

    pub fn connect(&self, database: &str) -> Result<mysql::Conn, mysql::Error> {
        let opts = mysql::OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(self.port.number)
            .user(Some(USER))
            .pass(Some(""))
            .db_name((!database.is_empty()).then_some(database))
            .prefer_socket(false);
        mysql::Conn::new(opts)
    }

    /// A new empty database whose default character set is `charset`, the server's for none: its name.
    pub fn fresh(&self, charset: Option<&str>) -> String {
        let name = format!("t{}_{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed) + 1);
        let mut c = self.connect("").expect("a connection");
        let set = charset.map_or(String::new(), |s| format!(" CHARACTER SET {s}"));
        c.query_drop(format!("CREATE DATABASE `{name}`{set}")).expect("a database");
        name
    }

    /// Runs `script` on `database` through the server's own client, stopping at the first error.
    pub fn source(&self, database: &str, script: &str) {
        let input = self.dir.join("tmp").join(format!("source-{}.sql", SEQ.fetch_add(1, Ordering::Relaxed)));
        std::fs::write(&input, script).expect("the script's file");
        let ran = self
            .command("bin/mariadb")
            .arg("--no-defaults")
            .arg("--skip-ssl")
            .arg("--default-character-set=utf8")
            .arg(format!("--socket={}", self.dir.join("s.sock").display()))
            .args(["-u", USER, "-D", database])
            .stdin(std::fs::File::open(&input).expect("the script"))
            .output()
            .expect("the client runs");
        let _ = std::fs::remove_file(&input);
        assert!(
            ran.status.success(),
            "the client exited {} on {database}: {}{}",
            ran.status,
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

impl Drop for MariaDb {
    fn drop(&mut self) {
        let server = self.server.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = server.kill();
        let _ = server.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
