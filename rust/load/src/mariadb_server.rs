//! `MariadbServer`: a MariaDB 11.4 server (MariaDB4j's binaries) configured as upstream's deployment runs one:
//! `server/inc/my.cnf` and `innodb.cnf` (skip-name-resolve, binary log off, `innodb_flush_method=littlesync`, native
//! AIO off, a 1 GB packet limit) and docker-compose.yml's `wait_timeout`; MariaDB's defaults otherwise, durable
//! commits (`innodb_flush_log_at_trx_commit=1`) among them. The buffer pool is set to `buffer_pool`, which upstream's
//! deployment leaves at the default 128 MB.
//!
//! It is started as MariaDB4j's `DB` starts one (DB.java:136-160, :206-270): `mariadb-install-db` into an empty data
//! directory, then `mariadbd --no-defaults --console` with its arguments, ready once it logs that it is. The binaries
//! are the unpacked `base-11.4.5`: `FASTRSC_MARIADB_BASE`, else `$FASTRSC_DATA/mariadb/base-11.4.5`, where the
//! backbone tests' copy is unpacked.

use crate::error::{Res, fail};
use mysql::prelude::Queryable;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

pub const USER: &str = "root";
const VERSION: &str = "11.4.5";

pub struct MariadbServer {
    base: PathBuf,
    server: Option<Child>,
    pub port: u16,
    pub data: PathBuf,
    pid_file: PathBuf,
    socket: PathBuf,
}

fn base() -> Res<PathBuf> {
    let base = match std::env::var("FASTRSC_MARIADB_BASE") {
        Ok(b) if !b.is_empty() => PathBuf::from(b),
        _ => match std::env::var("FASTRSC_DATA") {
            Ok(d) if !d.is_empty() => PathBuf::from(d).join("mariadb").join(format!("base-{VERSION}")),
            _ => {
                return fail(
                    "no MariaDB binaries: set FASTRSC_MARIADB_BASE, or FASTRSC_DATA holding mariadb/base-11.4.5",
                );
            }
        },
    };
    if !base.join("bin/mariadbd").is_file() {
        return fail(format!("no MariaDB {VERSION} binaries at {} (bin/mariadbd)", base.display()));
    }
    Ok(base)
}

impl MariadbServer {
    fn command(base: &Path, program: &Path) -> Command {
        let mut c = Command::new(program);
        c.env("LD_LIBRARY_PATH", base.join("libs")).current_dir(base);
        c
    }

    pub fn start(dir: &Path, port: u16, buffer_pool: &str) -> Res<MariadbServer> {
        let base = base()?;
        let data = dir.join("mariadb-data");
        let tmp = dir.join("mariadb-tmp");
        std::fs::create_dir_all(&tmp)?;
        std::fs::create_dir_all(&data)?;
        let pid = dir.join("mariadbd.pid");
        let socket = dir.join("mariadb.sock");
        if std::fs::read_dir(&data)?.next().is_none() {
            let install = ["bin/mariadb-install-db", "bin/mysql_install_db", "scripts/mariadb-install-db"]
                .iter()
                .map(|p| base.join(p))
                .find(|p| p.exists())
                .unwrap_or_else(|| base.join("scripts/mariadb-install-db"));
            let made = Self::command(&base, &install)
                .arg(format!("--datadir={}", data.display()))
                .arg(format!("--basedir={}", base.display()))
                .args(["--no-defaults", "--force", "--skip-name-resolve"])
                .stdin(Stdio::null())
                .output()?;
            if !made.status.success() {
                return fail(format!(
                    "mariadb-install-db failed: {}{}",
                    String::from_utf8_lossy(&made.stdout),
                    String::from_utf8_lossy(&made.stderr)
                ));
            }
        }
        let args = [
            format!("--pid-file={}", pid.display()),
            "--skip-name-resolve".into(),
            "--skip-log-bin".into(),
            "--innodb-flush-method=littlesync".into(),
            "--innodb-use-native-aio=OFF".into(),
            "--innodb-data-file-path=ibdata1:10M:autoextend".into(),
            "--max-allowed-packet=1024M".into(),
            "--wait-timeout=360000".into(),
            format!("--innodb-buffer-pool-size={buffer_pool}"),
            "--max-connections=64".into(),
        ];
        let mut server = Self::command(&base, &base.join("bin/mariadbd"));
        server.args(["--no-defaults", "--console", "--skip-grant-tables"]);
        if !args.iter().any(|a| a.starts_with("--max_allowed_packet")) {
            server.arg("--max_allowed_packet=64M");
        }
        server
            .arg(format!("--basedir={}", base.display()))
            .arg(format!("--datadir={}", data.display()))
            .arg(format!("--tmpdir={}", tmp.display()))
            .arg(format!("--port={port}"))
            .arg(format!("--socket={}", socket.display()))
            .args(&args);
        let mut child = server.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        // Ready once it says so on its console (DB.getReadyForConnectionsTag); its output is drained from then on.
        let (tx, rx) = mpsc::channel::<String>();
        for stream in [
            child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
            child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        ]
        .into_iter()
        .flatten()
        {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    let _ = tx.send(line);
                }
            });
        }
        drop(tx);
        let mut last: Vec<String> = Vec::new();
        loop {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(line) => {
                    if line.contains(": ready for connections.") {
                        break;
                    }
                    last.push(line);
                }
                Err(_) => {
                    let _ = child.kill();
                    return fail(format!("mariadbd never became ready for connections: {}", last.join("\n")));
                }
            }
        }
        std::thread::spawn(move || for _ in rx {});
        Ok(MariadbServer { base, server: Some(child), port, data, pid_file: pid, socket })
    }

    pub fn pid(&self) -> i64 {
        std::fs::read_to_string(&self.pid_file).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(-1)
    }

    pub fn url(&self, database: &str) -> String {
        format!(
            "jdbc:mysql://127.0.0.1:{}/{database}?useSSL=false&serverTimezone=UTC&rewriteBatchedStatements=true",
            self.port
        )
    }

    pub fn connect(&self, database: &str) -> Res<mysql::Conn> {
        let mut opts = mysql::OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(self.port)
            .user(Some(USER))
            .pass(Some(""))
            .prefer_socket(false);
        if !database.is_empty() {
            opts = opts.db_name(Some(database));
        }
        mysql::Conn::new(opts).map_err(|e| crate::error::Error(e.to_string()))
    }

    /// Runs `script` through the server's own client, as `make import-custom-mariadb` does (DB.run: DB.java:470-520).
    pub fn source(&self, database: &str, script: &str) -> Res<()> {
        use std::io::Write;
        let mut client = Self::command(&self.base, &self.base.join("bin/mariadb"))
            .arg("--default-character-set=utf8")
            .args(["-u", USER, "-D", database])
            .arg(format!("--socket={}", self.socket.display()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = client.stdin.take().expect("a piped stdin");
        let script = script.to_string();
        let writer = std::thread::spawn(move || stdin.write_all(script.as_bytes()));
        let out = client.wait_with_output()?;
        writer.join().expect("the script's writer")?;
        if !out.status.success() {
            return fail(format!(
                "the mysql client failed: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        Ok(())
    }

    /// Upstream's schema in a new database, as its deployment makes one (Makefile:121-123, :139-148): the database in
    /// the server's default character set, core.sql and the seven add-ons, then what the server's boot does
    /// (Server.java:379-387): each patch in date order with `_PREFIX_` gone (no prefix, connections.conf:7), each
    /// recorded in `db_patches` (JDBCPatchApplier.java:48-63, :90-104), so the server's own boot finds them run.
    pub fn create_upstream_schema(&self, database: &str, schema_dir: &Path) -> Res<()> {
        self.connect("")?
            .query_drop(format!("CREATE DATABASE `{database}`"))
            .map_err(|e| crate::error::Error(e.to_string()))?;
        let mysql = schema_dir.join("mysql");
        self.source(database, &std::fs::read_to_string(mysql.join("core.sql"))?)?;
        for addon in [
            "add_auctionhouse.sql",
            "add_bank_presets.sql",
            "add_clans.sql",
            "add_equipment_tab.sql",
            "add_harvesting.sql",
            "add_npc_kill_counting.sql",
            "add_runecraft.sql",
        ] {
            self.source(database, &std::fs::read_to_string(mysql.join("addons").join(addon))?)?;
        }
        let mut patches: Vec<String> = std::fs::read_dir(mysql.join("patches"))?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| fastrsc_java::string::length(n) > 10 && n.ends_with(".sql"))
            .collect();
        patches.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
        for patch in &patches {
            let text = std::fs::read_to_string(mysql.join("patches").join(patch))?;
            self.source(database, &text.replace("_PREFIX_", ""))?;
        }
        let mut c = self.connect(database)?;
        for patch in &patches {
            c.query_drop(format!("INSERT INTO db_patches VALUES ('{patch}', CURRENT_DATE)"))
                .map_err(|e| crate::error::Error(e.to_string()))?;
        }
        Ok(())
    }

    /// `SHOW GLOBAL STATUS`, the numeric ones.
    pub fn status(&self) -> Res<BTreeMap<String, i64>> {
        let rows: Vec<(String, String)> =
            self.connect("")?.query("SHOW GLOBAL STATUS").map_err(|e| crate::error::Error(e.to_string()))?;
        Ok(rows.into_iter().filter_map(|(k, v)| v.parse::<i64>().ok().map(|n| (k, n))).collect())
    }

    /// SIGTERM, as MariaDB4j's `stop` destroys the process, and its exit waited for.
    pub fn close(&mut self) {
        if let Some(mut child) = self.server.take() {
            crate::servers::terminate(child.id());
            let _ = child.wait();
        }
    }
}

impl Drop for MariadbServer {
    fn drop(&mut self) {
        self.close();
    }
}
