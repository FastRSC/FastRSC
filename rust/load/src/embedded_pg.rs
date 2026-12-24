//! An embedded Postgres as zonky's `EmbeddedPostgres` runs one (EmbeddedPostgres.java:254-330, :420-440): `initdb`
//! into a clean data directory, `pg_ctl start` on a free port with the builder's settings over its defaults, and
//! `pg_ctl stop -m fast` at the close, which deletes the directory. The binaries are the unpacked ones the build's
//! tests use: `FASTRSC_PG_BIN`, else the newest of `/tmp/embedded-pg/*/bin`.

use crate::error::{Res, fail};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct EmbeddedPostgres {
    bin: PathBuf,
    dir: PathBuf,
    port: u16,
    closed: bool,
}

/// The directory holding `postgres`, `initdb` and `pg_ctl`.
pub fn pg_bin() -> Res<PathBuf> {
    let has =
        |dir: &Path| dir.join("postgres").is_file() && dir.join("initdb").is_file() && dir.join("pg_ctl").is_file();
    if let Ok(named) = std::env::var("FASTRSC_PG_BIN") {
        let dir = PathBuf::from(&named);
        return if has(&dir) {
            Ok(dir)
        } else {
            fail(format!("no postgres, initdb and pg_ctl in FASTRSC_PG_BIN ({named})"))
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
        Some(dir) => Ok(dir),
        None => fail(format!(
            "no Postgres binaries: FASTRSC_PG_BIN names none and {} holds none (:embedded-postgres:binaries unpacks them)",
            unpacked.display()
        )),
    }
}

/// A port nothing listens on (EmbeddedPostgres.detectPort): one the system hands out.
fn detect_port() -> Res<u16> {
    let s = std::net::TcpListener::bind("0.0.0.0:0")?;
    Ok(s.local_addr()?.port())
}

fn system(command: &mut Command) -> Res<()> {
    let out = command.stdin(Stdio::null()).output()?;
    if !out.status.success() {
        return fail(format!(
            "{:?} failed with {}: {}{}",
            command,
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

impl EmbeddedPostgres {
    /// Started on `dir`, emptied first, with `settings` over zonky's defaults (timezone UTC, synchronous_commit off,
    /// max_connections 300).
    pub fn start(dir: &Path, settings: &[(&str, String)]) -> Res<EmbeddedPostgres> {
        EmbeddedPostgres::start_on(dir, None, settings)
    }

    /// [`EmbeddedPostgres::start`] on `port` where given (`setPort`), else on one the system hands out.
    pub fn start_on(dir: &Path, port: Option<u16>, settings: &[(&str, String)]) -> Res<EmbeddedPostgres> {
        let bin = pg_bin()?;
        if dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::create_dir_all(dir)?;
        let port = match port {
            Some(p) => p,
            None => detect_port()?,
        };
        system(
            Command::new(bin.join("initdb"))
                .args(["-A", "trust", "-U", "postgres", "-D"])
                .arg(dir)
                .args(["-E", "UTF-8"]),
        )?;
        let mut config: BTreeMap<String, String> = BTreeMap::new();
        config.insert("timezone".into(), "UTC".into());
        config.insert("synchronous_commit".into(), "off".into());
        config.insert("max_connections".into(), "300".into());
        for (k, v) in settings {
            config.insert(k.to_string(), v.clone());
        }
        let mut options = vec!["-p".to_string(), port.to_string(), "-F".to_string()];
        for (k, v) in &config {
            options.push("-c".into());
            options.push(format!("{k}={v}"));
        }
        // The server's output, which zonky hands its logger, kept in the data directory, removed with it.
        let log = dir.join("postmaster.log");
        let pg = EmbeddedPostgres { bin, dir: dir.to_path_buf(), port, closed: false };
        system(Command::new(pg.bin.join("pg_ctl")).arg("-D").arg(dir).args(["-l"]).arg(&log).args([
            "-o",
            &options.join(" "),
            "-w",
            "start",
        ]))?;
        pg.wait_for_startup()?;
        Ok(pg)
    }

    /// Connections accepted, up to 10 s (EmbeddedPostgres.waitForServerStartup).
    fn wait_for_startup(&self) -> Res<()> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match crate::seed::connect(&self.jdbc_url("postgres", "postgres"), "postgres")
                .and_then(|mut c| c.query("SELECT 1", &[]).map_err(Into::into))
            {
                Ok(_) => return Ok(()),
                Err(e) if Instant::now() >= deadline => return fail(format!("Postgres never answered: {e}")),
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// `getJdbcUrl(user, db)`.
    pub fn jdbc_url(&self, user: &str, db: &str) -> String {
        format!("jdbc:postgresql://localhost:{}/{}?user={}", self.port, db, user)
    }

    /// The postmaster's pid: `postmaster.pid`'s first line.
    pub fn postmaster(&self) -> Res<i64> {
        let text = std::fs::read_to_string(self.dir.join("postmaster.pid"))?;
        Ok(text.lines().next().unwrap_or("").trim().parse()?)
    }

    /// `pg_ctl stop -m fast -t 5 -w`, then the data directory removed.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Err(e) = system(
            Command::new(self.bin.join("pg_ctl"))
                .arg("-D")
                .arg(&self.dir)
                .args(["stop", "-m", "fast", "-t", "5", "-w"]),
        ) {
            eprintln!("could not stop the postmaster: {e}");
        }
        if let Err(e) = std::fs::remove_dir_all(&self.dir) {
            eprintln!("could not clean up {}: {e}", self.dir.display());
        }
    }
}

impl Drop for EmbeddedPostgres {
    fn drop(&mut self) {
        self.close();
    }
}
