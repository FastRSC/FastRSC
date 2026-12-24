//! Upstream's databases as the Java tests make them (`UpstreamDb`, `UpstreamFixture`, `UpstreamMysql`): its SQLite
//! schema as the reference creates one at boot, its MySQL schema on MariaDB as its own deployment makes one, and
//! accounts written the way upstream writes them, once for both.

use super::common;
use super::maria_db::{self, MariaDb};
use fastrsc_importer::UpstreamSchema;
use mysql::prelude::Queryable;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// An upstream database a test seeds and the importer reads. Seeds are written once for both: identifiers upstream's
/// MySQL reserves (`key`, `ignore`) quoted with backticks, which SQLite takes as well.
pub trait UpstreamDb: Sync {
    /// Runs each statement in order.
    fn exec(&self, sql: &[String]);

    /// The reader on this database.
    fn open(&self) -> UpstreamSchema;
}

/// The reference's database directory (server/database): `FASTRSC_UPSTREAM_DATABASE`, else the Gradle build's
/// `backbone.upstreamDatabase`.
pub fn schema_dir() -> Option<PathBuf> {
    let variable = "FASTRSC_UPSTREAM_DATABASE";
    let key = "backbone.upstreamDatabase";
    let path = std::env::var(variable).ok().map(PathBuf::from).or_else(|| default_of(key));
    if let Some(p) = &path
        && p.join("sqlite").is_dir()
    {
        return path;
    }
    let at = path.map_or("no path".to_string(), |p| p.display().to_string());
    if common::public_mode() {
        eprintln!("skipped: no {key} at {at} ({variable} names another)");
        return None;
    }
    panic!("no {key} at {at}: {variable} names another, FASTRSC_PUBLIC=true skips the tests that read it");
}

/// The maintainers' default path of `key` under the home directory (ops/test-inputs.properties).
fn default_of(key: &str) -> Option<PathBuf> {
    let text =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ops/test-inputs.properties")).ok()?;
    let rel = text.lines().find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix('=')))?.to_string();
    Some(PathBuf::from(std::env::var("HOME").ok()?).join(rel))
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// The SQLite database at `file`.
pub struct Sqlite {
    pub file: PathBuf,
}

impl UpstreamDb for Sqlite {
    fn exec(&self, sql: &[String]) {
        let c = rusqlite::Connection::open(&self.file).expect("the database opens");
        for q in sql {
            c.execute_batch(q).unwrap_or_else(|e| panic!("{q}: {e}"));
        }
    }

    fn open(&self) -> UpstreamSchema {
        UpstreamSchema::sqlite(&self.file).unwrap_or_else(|e| panic!("{}: {e}", self.file.display()))
    }
}

/// `UpstreamFixture.create`: a new database at `file` as the reference creates one at boot
/// (SqliteGameDatabaseConnection.java: the whole of database/sqlite/core.sqlite in one statement batch), then
/// upstream's SQLite patches with an empty table prefix and, with `addons`, its add-ons; no accounts.
pub fn create(file: &Path, addons: bool) -> Option<Sqlite> {
    let dir = schema_dir()?;
    let c = rusqlite::Connection::open(file).expect("the database opens");
    c.execute_batch(&read(&dir.join("sqlite/core.sqlite"))).expect("core.sqlite");
    for patch in ["2021_05_11_add_db_patches.sql", "2023_02_01_former_names.sql"] {
        c.execute_batch(&read(&dir.join("sqlite/patches").join(patch)).replace("_PREFIX_", "")).expect(patch);
    }
    if addons {
        for addon in [
            "add_auctionhouse.sqlite",
            "add_bank_presets.sqlite",
            "add_clans.sqlite",
            "add_equipment_tab.sqlite",
            "add_npc_kill_counting.sqlite",
        ] {
            c.execute_batch(&read(&dir.join("sqlite/addons").join(addon))).expect(addon);
        }
    }
    Some(Sqlite { file: file.to_path_buf() })
}

/// An account as upstream's registration and saves leave it (GameDatabase.java:352-400, PlayerService.savePlayer):
/// the players row, its three skills rows, then whatever `rows` adds. Registration writes each skill's start over the
/// schema's defaults, which differ: hits' experience is 4,616 on SQLite and 0 on MySQL once 2021_03_14_xp_rollover.sql
/// has run, and registration writes 4,000 (GameDatabase.java:388).
pub fn account(db: &dyn UpstreamDb, id: i64, username: &str, extra_columns: &str, extra_values: &str, rows: &[String]) {
    let mut sql = vec![
        format!(
            "INSERT INTO players (id, username, pass, creation_date, creation_ip{extra_columns}) VALUES ({id}, '{username}', \
             '$2y$10$abcdefghijklmnopqrstuuJ5hU8eQ0UO4yWm2b1x0b5Zf6wJ6wX4e', 1600000000, '10.9.8.7'{extra_values})"
        ),
        format!("INSERT INTO curstats (playerID) VALUES ({id})"),
        format!("INSERT INTO maxstats (playerID) VALUES ({id})"),
        format!("INSERT INTO experience (playerID) VALUES ({id})"),
        format!("UPDATE experience SET hits = 4000 WHERE playerID = {id}"),
    ];
    sql.extend(rows.iter().cloned());
    db.exec(&sql);
}

/// An upstream MySQL database on [`MariaDb`], made the way upstream's own deployment makes one:
/// the database with the server's default character set (`make create-mariadb`, Makefile:121-123), which is latin1
/// on MariaDB 11.4, so the tables core.sql gives no character set (`ironman`, `db_patches`) are latin1; core.sql and
/// the add-ons through the server's client (`make import-custom-mariadb`, Makefile:139-148); then what the server's
/// boot does (Server.java:379-387): each patch in date order with `_PREFIX_` replaced by the table prefix
/// (PatchApplier.java:49-64, JDBCPatchApplier.java:90-104), run as a script that stops at its first error, and each
/// recorded in `db_patches` with the day it ran (JDBCPatchApplier.java:48-63). The prefix is upstream's default,
/// none (connections.conf:7).
pub struct UpstreamMysql {
    pub server: Arc<MariaDb>,
    pub database: String,
    pub prefix: String,
}

pub const ADDONS: [&str; 7] = [
    "add_auctionhouse.sql",
    "add_bank_presets.sql",
    "add_clans.sql",
    "add_equipment_tab.sql",
    "add_harvesting.sql",
    "add_npc_kill_counting.sql",
    "add_runecraft.sql",
];

/// The day the patches are recorded as run, as markPatchExecuted writes `LocalDate.now()`.
pub const PATCHED_ON: &str = "2026-11-14";

impl UpstreamMysql {
    /// A new database: the schema, its add-ons and patches, and no accounts. None in the public mode without the
    /// schema or the server's binaries.
    pub fn create() -> Option<UpstreamMysql> {
        let dir = schema_dir()?.join("mysql");
        let server = maria_db::server()?;
        let name = server.fresh(None);
        server.source(&name, &read(&dir.join("core.sql")));
        for addon in ADDONS {
            server.source(&name, &read(&dir.join("addons").join(addon)));
        }
        let mut patches: Vec<String> = std::fs::read_dir(dir.join("patches"))
            .expect("the patches")
            .map(|e| e.expect("a patch").file_name().to_string_lossy().into_owned())
            .filter(|n| n.chars().count() > 10 && n.contains(".sql"))
            .collect();
        patches.sort();
        for patch in &patches {
            server.source(&name, &read(&dir.join("patches").join(patch)).replace("_PREFIX_", ""));
        }
        let db = UpstreamMysql { server, database: name, prefix: String::new() };
        let marks: Vec<String> =
            patches.iter().map(|p| format!("INSERT INTO db_patches VALUES ('{p}', '{PATCHED_ON}')")).collect();
        db.exec(&marks);
        Some(db)
    }

    /// This database's tables renamed with `to`, as a server whose `db_table_prefix` names them so reads them
    /// (MySqlQueries.java:43): every table, the one core.sql already calls `_PREFIX_ironman` too.
    pub fn prefixed(self, to: &str) -> UpstreamMysql {
        let mut c = self.server.connect(&self.database).expect("a connection");
        let tables: Vec<String> = c.query("SHOW TABLES").expect("the tables");
        let renames: Vec<String> =
            tables.iter().map(|t| format!("RENAME TABLE `{t}` TO `{to}{}`", &t[self.prefix.len()..])).collect();
        self.exec(&renames);
        UpstreamMysql { server: self.server, database: self.database, prefix: to.to_string() }
    }

    /// The JDBC URL as an upstream server's conf names it (MySQLDatabaseConnection.java:40-41).
    pub fn url(&self) -> String {
        self.server.url(&self.database) + "&autoReconnect=true&rewriteBatchedStatements=true"
    }

    pub fn connect(&self) -> mysql::Conn {
        self.server.connect(&self.database).expect("a connection")
    }
}

impl UpstreamDb for UpstreamMysql {
    fn exec(&self, sql: &[String]) {
        let mut c = self.connect();
        for q in sql {
            c.query_drop(q).unwrap_or_else(|e| panic!("{q}: {e}"));
        }
    }

    fn open(&self) -> UpstreamSchema {
        UpstreamSchema::mysql(&self.url(), maria_db::USER, "", &self.prefix).unwrap_or_else(|e| panic!("{e}"))
    }
}

/// Statements as owned strings, for [`UpstreamDb::exec`] and [`account`].
pub fn sql(statements: &[&str]) -> Vec<String> {
    statements.iter().map(|s| s.to_string()).collect()
}
