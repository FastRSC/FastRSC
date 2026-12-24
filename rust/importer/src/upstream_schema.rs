//! `fastrsc.backbone.importer.UpstreamSchema`: a reader of upstream's schema in one of its databases, MySQL or
//! SQLite (database/mysql/core.sql, database/sqlite/core.sqlite at `273e630b6`), with whichever patches and add-on
//! tables it has: a table or column a database lacks reads as absent, as on a server that never ran that patch or
//! add-on. Read only.
//!
//! Values read as upstream's server reads them (MySqlGameDatabase.java:555-597, :667-890): a NULL number is 0, as
//! `getInt` has it, and a flag is set only by 1. A value upstream's `getInt` could not hold, or one that does not
//! parse, makes the account [`Failure::Unreadable`]; a failure of the database itself is [`Failure::Sql`].
//!
//! Each column's value is the object the JDBC driver's `getObject` would hand the Java reader ([`Value`]): by its
//! storage class on SQLite (sqlite-jdbc), by its column type on MySQL (Connector/J with `tinyInt1isBit=false` and
//! `zeroDateTimeBehavior=CONVERT_TO_NULL`).

use crate::upstream_account::{
    Cache, ContactDetails, FormerName, Friend, Ignore, IronMan, Item, Recovery, RecoveryAttempt, Row, Security,
    SecurityChange, SkillColumns, Tables, UpstreamAccount, Value,
};
use fastrsc_java::string::{to_lower_case, trim};
use std::collections::HashMap;
use std::fmt;
use std::path::Path;

/// A failure of the source database itself: its SQL state, its vendor code and its message, as a `SQLException`
/// carries them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceError {
    pub state: Option<String>,
    pub code: i32,
    pub message: String,
}

impl SourceError {
    fn new(state: Option<&str>, code: i32, message: impl Into<String>) -> SourceError {
        SourceError { state: state.map(str::to_string), code, message: message.into() }
    }
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<rusqlite::Error> for SourceError {
    fn from(e: rusqlite::Error) -> SourceError {
        let code = match &e {
            rusqlite::Error::SqliteFailure(f, _) => f.extended_code.get(),
            _ => 0,
        };
        SourceError::new(None, code, e.to_string())
    }
}

impl From<mysql::Error> for SourceError {
    fn from(e: mysql::Error) -> SourceError {
        match e {
            mysql::Error::MySqlError(m) => SourceError::new(Some(&m.state), i32::from(m.code), m.message),
            other => SourceError::new(Some("08S01"), 0, other.to_string()),
        }
    }
}

/// What reading fails with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// `UpstreamSchema.Unreadable`: an account whose rows the reader cannot make sense of, refused alone, the rest
    /// of the import going on.
    Unreadable(String),
    /// The source database's own failure (`SQLException`).
    Sql(SourceError),
    /// `IllegalStateException`: a database the reader refuses whole.
    IllegalState(String),
    /// Any other `RuntimeException`.
    Runtime(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Unreadable(m) | Failure::IllegalState(m) | Failure::Runtime(m) => f.write_str(m),
            Failure::Sql(e) => f.write_str(&e.message),
        }
    }
}

impl From<SourceError> for Failure {
    fn from(e: SourceError) -> Failure {
        Failure::Sql(e)
    }
}

/// What reading one account's rows fails with, before [`UpstreamSchema::account`] sorts it.
enum Fail {
    Sql(SourceError),
    /// `NumberFormatException` and `ArithmeticException`: the value, not the database.
    Number(String),
    Unreadable(String),
    Runtime(String),
}

impl From<SourceError> for Fail {
    fn from(e: SourceError) -> Fail {
        Fail::Sql(e)
    }
}

/// The durability every item upstream makes holds (ItemStatus.java:15, Item.java:66).
pub const DURABILITY_MADE: i32 = 100;

/// A statement's parameter: `setObject` of a `Long` or a `String`.
enum Arg {
    Long(i64),
    Str(String),
}

/// A query's columns' names and its rows' values.
struct Answer {
    names: Vec<String>,
    rows: Vec<Vec<Value>>,
}

enum Db {
    Sqlite(rusqlite::Connection),
    Mysql(Box<mysql::Conn>),
    Closed,
}

pub struct UpstreamSchema {
    c: Db,
    prefix: String,
    /// Each table's columns, lower-cased; an absent table maps to none.
    columns: HashMap<String, Option<Vec<String>>>,
}

impl UpstreamSchema {
    fn new(c: Db, prefix: &str) -> Result<UpstreamSchema, SourceError> {
        let mut s = UpstreamSchema { c, prefix: prefix.to_string(), columns: HashMap::new() };
        // Each account is read in one transaction, one snapshot of a database its server may still be writing.
        s.begin()?;
        Ok(s)
    }

    /// Upstream's SQLite database in `file`, read only.
    pub fn sqlite(file: &Path) -> Result<UpstreamSchema, SourceError> {
        let file = std::path::absolute(file).map_err(|e| SourceError::new(None, 0, e.to_string()))?;
        let c = rusqlite::Connection::open_with_flags(&file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        UpstreamSchema::new(Db::Sqlite(c), "")
    }

    /// Upstream's MySQL or MariaDB database at a JDBC URL (`jdbc:mysql://host[:port]/database[?...]`), its tables
    /// named with `db_table_prefix` (MySqlQueries.java:43). The URL's properties are Connector/J's, which this
    /// client has no use for: it never uses TLS, as upstream's servers connect (MySQLDatabaseConnection.java:40-41).
    pub fn mysql(url: &str, user: &str, password: &str, prefix: &str) -> Result<UpstreamSchema, SourceError> {
        let (host, port, database) = jdbc_url(url)?;
        let opts = mysql::OptsBuilder::new()
            .ip_or_hostname(Some(host))
            .tcp_port(port)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password))
            .prefer_socket(false);
        let mut c = mysql::Conn::new(opts)?;
        // The read only connection and its isolation, as Connector/J's setReadOnly and setTransactionIsolation set
        // them; a zero date reads as NULL rather than failing, and a TINYINT(1) as a number (core.sql:263-277,
        // :307, which upstream reads with getInt, MySqlGameDatabase.java:559, :881).
        use mysql::prelude::Queryable;
        c.query_drop("SET SESSION TRANSACTION READ ONLY")?;
        c.query_drop("SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ")?;
        UpstreamSchema::new(Db::Mysql(Box::new(c)), prefix)
    }

    fn table(&self, name: &str) -> String {
        format!("`{}{name}`", self.prefix)
    }

    fn closed() -> SourceError {
        SourceError::new(Some("08003"), 0, "No operations allowed after connection closed.")
    }

    fn begin(&mut self) -> Result<(), SourceError> {
        match &mut self.c {
            Db::Sqlite(c) => c.execute_batch("BEGIN")?,
            Db::Mysql(c) => {
                use mysql::prelude::Queryable;
                c.query_drop("SET autocommit=0")?;
            }
            Db::Closed => return Err(UpstreamSchema::closed()),
        }
        Ok(())
    }

    fn commit(&mut self) -> Result<(), SourceError> {
        match &mut self.c {
            Db::Sqlite(c) => c.execute_batch("COMMIT; BEGIN")?,
            Db::Mysql(c) => {
                use mysql::prelude::Queryable;
                c.query_drop("COMMIT")?;
            }
            Db::Closed => return Err(UpstreamSchema::closed()),
        }
        Ok(())
    }

    fn roll_back(&mut self) -> Result<(), SourceError> {
        match &mut self.c {
            Db::Sqlite(c) => c.execute_batch("ROLLBACK; BEGIN")?,
            Db::Mysql(c) => {
                use mysql::prelude::Queryable;
                c.query_drop("ROLLBACK")?;
            }
            Db::Closed => return Err(UpstreamSchema::closed()),
        }
        Ok(())
    }

    /// Runs `sql`, each row's columns as `getObject` reads them.
    fn query(&mut self, sql: &str, args: &[Arg]) -> Result<Answer, SourceError> {
        match &mut self.c {
            Db::Sqlite(c) => {
                let mut s = c.prepare(sql)?;
                let names: Vec<String> = s.column_names().map(|n| n.to_string()).collect();
                for (i, a) in args.iter().enumerate() {
                    match a {
                        Arg::Long(v) => s.raw_bind_parameter(i + 1, v)?,
                        Arg::Str(v) => s.raw_bind_parameter(i + 1, v)?,
                    }
                }
                let n = names.len();
                let mut rows = Vec::new();
                let mut q = s.raw_query();
                while let Some(r) = q.next()? {
                    let mut row = Vec::with_capacity(n);
                    for i in 0..n {
                        row.push(sqlite_object(r.get_ref(i)?));
                    }
                    rows.push(row);
                }
                Ok(Answer { names, rows })
            }
            Db::Mysql(c) => {
                use mysql::prelude::Queryable;
                let params: Vec<mysql::Value> = args
                    .iter()
                    .map(|a| match a {
                        Arg::Long(v) => mysql::Value::Int(*v),
                        Arg::Str(v) => mysql::Value::Bytes(v.as_bytes().to_vec()),
                    })
                    .collect();
                let params = if params.is_empty() { mysql::Params::Empty } else { mysql::Params::Positional(params) };
                let mut result = c.exec_iter(sql, params)?;
                let columns: Vec<mysql::Column> = result.columns().as_ref().to_vec();
                let names = columns.iter().map(|k| k.name_str().into_owned()).collect();
                let mut rows = Vec::new();
                for r in result.by_ref() {
                    let r = r?;
                    let values = r.unwrap_raw();
                    let mut row = Vec::with_capacity(columns.len());
                    for (k, v) in columns.iter().zip(values) {
                        row.push(mysql_object(k, v.unwrap_or(mysql::Value::NULL)));
                    }
                    rows.push(row);
                }
                Ok(Answer { names, rows })
            }
            Db::Closed => Err(UpstreamSchema::closed()),
        }
    }

    /// The table's columns, lower-cased; none when the database has no such table.
    pub fn columns(&mut self, name: &str) -> Result<Option<Vec<String>>, SourceError> {
        if let Some(known) = self.columns.get(name) {
            return Ok(known.clone());
        }
        let out = match self.query(&format!("SELECT * FROM {} WHERE 1 = 0", self.table(name)), &[]) {
            Ok(a) => {
                let mut cols: Vec<String> = Vec::new();
                for n in a.names {
                    let lower = to_lower_case(&n);
                    if !cols.contains(&lower) {
                        cols.push(lower);
                    }
                }
                Some(cols)
            }
            Err(e) if UpstreamSchema::no_such_table(&e) => None,
            Err(e) => return Err(e),
        };
        self.columns.insert(name.to_string(), out.clone());
        Ok(out)
    }

    /// The refusal of a table that is not there, MySQL's ER_NO_SUCH_TABLE or SQLite's; any other failure is the
    /// database's.
    fn no_such_table(e: &SourceError) -> bool {
        e.state.as_deref() == Some("42S02") || e.code == 1146 || e.message.contains("no such table")
    }

    fn has(&mut self, table: &str) -> Result<bool, SourceError> {
        Ok(self.columns(table)?.is_some())
    }

    fn has_column(&mut self, table: &str, column: &str) -> Result<bool, SourceError> {
        let lower = to_lower_case(column);
        Ok(self.columns(table)?.is_some_and(|cols| cols.contains(&lower)))
    }

    /// Every account's id, in id order. Refuses a database from before upstream's 5.0.0 upgrade, whose skills
    /// columns are `cur_attack` and `exp_attack` (upgrades/2_alter_redundant_columns_5.0.0.sql): read by name, every
    /// skill would come over at its start.
    pub fn accounts(&mut self) -> Result<Vec<i64>, Failure> {
        for t in ["curstats", "maxstats", "experience"] {
            if let Some(cols) = self.columns(t)?
                && cols.iter().any(|k| k.starts_with("cur_") || k.starts_with("exp_"))
            {
                return Err(Failure::IllegalState(format!(
                    "{}{t} has the skills columns of a schema before upstream's 5.0.0 upgrade ([{}]): run upstream's database/mysql/upgrades on it first",
                    self.prefix,
                    cols.join(", ")
                )));
            }
        }
        let a = self.query(&format!("SELECT `id` FROM {} ORDER BY `id`", self.table("players")), &[])?;
        let mut out = Vec::new();
        for r in &a.rows {
            out.push(get_long(&r[0])?);
        }
        self.commit()?;
        Ok(out)
    }

    /// The account with `players.id` `id`, every table about it, read in one transaction.
    pub fn account(&mut self, id: i64) -> Result<UpstreamAccount, Failure> {
        let a = match self.read(id) {
            Ok(a) => a,
            Err(Fail::Sql(e)) => {
                self.rollback();
                // Class 22, a data exception: the value, not the database.
                if e.state.as_deref().is_some_and(|s| s.starts_with("22")) {
                    return Err(Failure::Unreadable(format!("account {id}: {}", e.message)));
                }
                return Err(Failure::Sql(e));
            }
            Err(Fail::Number(m)) => {
                self.rollback();
                return Err(Failure::Unreadable(format!("account {id}: {m}")));
            }
            Err(Fail::Unreadable(m)) => {
                self.rollback();
                return Err(Failure::Unreadable(m));
            }
            Err(Fail::Runtime(m)) => {
                self.rollback();
                return Err(Failure::Runtime(m));
            }
        };
        self.commit()?;
        Ok(a)
    }

    /// A rollback whose own failure is the first failure's to carry, not the reader's to throw.
    fn rollback(&mut self) {
        let _ = self.roll_back();
    }

    fn read(&mut self, id: i64) -> Result<UpstreamAccount, Fail> {
        let p = self
            .rows("players", "`id` = ?", "`id`", Arg::Long(id))?
            .into_iter()
            .next()
            .ok_or_else(|| Fail::Unreadable(format!("no players row {id}")))?;
        let skills = self.skills(id)?;
        let inventory = self.items("invitems", id, true)?;
        let equipped = if self.has("equipped")? { self.items("equipped", id, false)? } else { Vec::new() };
        let bank = self.items("bank", id, true)?;
        let mut cache = Vec::new();
        for r in self.rows("player_cache", "`playerID` = ?", "`dbid`", Arg::Long(id))? {
            cache.push(Cache {
                type_: integer(&r, "type", 1)?,
                key: string(&r, "key", ""),
                value: string(&r, "value", ""),
            });
        }
        let mut quests = Vec::new();
        for r in self.rows("quests", "`playerID` = ?", "`dbid`", Arg::Long(id))? {
            quests.push((integer(&r, "id", 0)?, integer(&r, "stage", 0)?));
        }
        let mut kills: std::collections::BTreeMap<i32, i32> = std::collections::BTreeMap::new();
        if self.has("npckills")? {
            for r in self.rows("npckills", "`playerID` = ?", "`ID`", Arg::Long(id))? {
                let count = integer(&r, "killcount", 0)?;
                let e = kills.entry(integer(&r, "npcid", 0)?).or_insert(0);
                *e = e.wrapping_add(count);
            }
        }
        let mut friends = Vec::new();
        for r in self.rows("friends", "`playerID` = ?", "`dbid`", Arg::Long(id))? {
            friends.push(Friend {
                hash: number(&r, "friend")?,
                name: string(&r, "friendname", ""),
                former_name: string(&r, "friendformername", ""),
            });
        }
        let mut ignores = Vec::new();
        for r in self.rows("ignores", "`playerID` = ?", "`dbid`", Arg::Long(id))? {
            ignores.push(Ignore { hash: number(&r, "ignore")?, former_hash: number(&r, "ignoreformer")? });
        }
        let mut iron_man = None;
        if self.has("ironman")? {
            for r in self.rows("ironman", "`playerID` = ?", "`playerID`", Arg::Long(id))? {
                iron_man = Some(IronMan {
                    mode: integer(&r, "iron_man", 0)?,
                    restriction: integer(&r, "iron_man_restriction", 1)?,
                    hc_death: integer(&r, "hc_ironman_death", 0)?,
                });
            }
        } else if self.has_column("players", "iron_man")? {
            // A database that never ran 2021_05_27_move_ironman_to_separate_table.sql keeps the mode in players.
            iron_man = Some(IronMan {
                mode: integer(&p, "iron_man", 0)?,
                restriction: integer(&p, "iron_man_restriction", 1)?,
                hc_death: integer(&p, "hc_ironman_death", 0)?,
            });
        }
        let mut former = Vec::new();
        if self.has("former_names")? {
            for r in self.rows("former_names", "`playerId` = ?", "`dbid`", Arg::Long(id))? {
                former.push(FormerName {
                    name: string(&r, "formername", ""),
                    change_type: integer(&r, "changetype", 0)?,
                    time: number(&r, "time")?,
                    who_changed: string(&r, "whochanged", ""),
                    reason: string(&r, "reason", ""),
                });
            }
        }
        let auctions = if self.has("auctions")? {
            self.rows("auctions", "`seller` = ?", "`auctionID`", Arg::Long(id))?
        } else {
            Vec::new()
        };
        let expired = if self.has("expired_auctions")? {
            self.rows("expired_auctions", "`playerID` = ?", "`claim_id`", Arg::Long(id))?
        } else {
            Vec::new()
        };
        let mut leftovers = Tables::default();
        if self.has("capped_experience")? {
            // Registration makes every account's row (GameDatabase.java:360), each skill NULL until capped: an empty
            // row says nothing.
            let r: Vec<Row> = self
                .rows("capped_experience", "`playerID` = ?", "`playerID`", Arg::Long(id))?
                .into_iter()
                .filter(|row| row.columns.iter().any(|(k, v)| k != "playerid" && *v != Value::Null))
                .collect();
            if !r.is_empty() {
                leftovers.put("capped_experience", r);
            }
        }
        // Upstream's load applies the rows in the order the database returns them, a later one of a slot over an
        // earlier (MySqlGameDatabase.java:746-788, PlayerService.java:324-329): in id order, the order they were
        // written in.
        let bank_presets = if self.has_column("bankpresets", "id")? {
            self.rows("bankpresets", "`playerID` = ?", "`id`", Arg::Long(id))?
        } else {
            self.rows("bankpresets", "`playerID` = ?", "`slot`", Arg::Long(id))?
        };
        if self.has("clan_players")? {
            let r = self.rows(
                "clan_players",
                "LOWER(`username`) = LOWER(?)",
                "`id`",
                Arg::Str(string(&p, "username", "")),
            )?;
            if !r.is_empty() {
                leftovers.put("clan_players", r);
            }
        }
        let mut durable = Vec::new();
        for container in [&inventory, &equipped, &bank] {
            for it in container {
                // Only upstream's saves read a durability (MySqlGameDatabase.java:1677, :1708, :2048, :2085,
                // SqliteGameDatabase.java:91), and a row an insert made holds the column's default, 0 (core.sql:557):
                // neither value says anything.
                if it.durability != 0 && it.durability != DURABILITY_MADE {
                    let mut r = Row::new();
                    r.put("catalogID", Value::Int(it.catalog_id));
                    r.put("durability", Value::Int(it.durability));
                    durable.push(r);
                }
            }
        }
        if !durable.is_empty() {
            leftovers.put("itemstatuses.durability", durable);
        }
        let mut a = UpstreamAccount {
            id,
            username: string(&p, "username", ""),
            former_name: string(&p, "former_name", ""),
            pass: string(&p, "pass", ""),
            salt: string(&p, "salt", ""),
            group_id: integer(&p, "group_id", 10)?,
            x: integer(&p, "x", 216)?,
            y: integer(&p, "y", 451)?,
            fatigue: integer(&p, "fatigue", 0)?,
            combat_style: integer(&p, "combatstyle", 0)?,
            block_chat: integer(&p, "block_chat", 0)?,
            block_private: integer(&p, "block_private", 0)?,
            block_trade: integer(&p, "block_trade", 0)?,
            block_duel: integer(&p, "block_duel", 0)?,
            camera_auto: integer(&p, "cameraauto", 1)? == 1,
            one_mouse: integer(&p, "onemouse", 0)? == 1,
            sound_off: integer(&p, "soundoff", 0)? == 1,
            hair_colour: integer(&p, "haircolour", 2)?,
            top_colour: integer(&p, "topcolour", 8)?,
            trouser_colour: integer(&p, "trousercolour", 14)?,
            skin_colour: integer(&p, "skincolour", 0)?,
            head_sprite: integer(&p, "headsprite", 1)?,
            body_sprite: integer(&p, "bodysprite", 2)?,
            male: integer(&p, "male", 1)? == 1,
            creation_date: number(&p, "creation_date")?,
            creation_ip: string(&p, "creation_ip", "0.0.0.0"),
            login_date: number(&p, "login_date")?,
            login_ip: string(&p, "login_ip", "0.0.0.0"),
            banned: string(&p, "banned", "0"),
            muted: string(&p, "muted", "0"),
            offences: integer(&p, "offences", 0)?,
            kills: integer(&p, "kills", 0)?,
            deaths: integer(&p, "deaths", 0)?,
            npc_kills: integer(&p, "npc_kills", 0)?,
            quest_points: integer(&p, "quest_points", 0)?,
            skills,
            inventory,
            equipped,
            bank,
            cache,
            quests,
            npc_kill_counts: kills.into_iter().collect(),
            friends,
            ignores,
            iron_man,
            former_names: former,
            auctions,
            expired_auctions: expired,
            bank_presets,
            leftovers,
            security: Security::default(),
        };
        a.security = self.security(id)?;
        Ok(a)
    }

    /// The account's recovery questions, their pending change, contact details, recovery attempts and security
    /// change rows, as upstream's server reads them (MySqlGameDatabase.java:1050-1085, :1145-1169): every column as
    /// stored, the answers and the passwords before still hashed. `players.lastRecoveryTryId`, which nothing reads,
    /// is not.
    fn security(&mut self, id: i64) -> Result<Security, Fail> {
        let mut recovery = None;
        let mut pending = None;
        for t in ["player_recovery", "player_change_recovery"] {
            for r in self.rows(t, "`playerID` = ?", "`playerID`", Arg::Long(id))? {
                let mut q = Vec::new();
                let mut a = Vec::new();
                for k in 1..=5 {
                    q.push(string(&r, &format!("question{k}"), ""));
                    a.push(string(&r, &format!("answer{k}"), ""));
                }
                let change = t == "player_change_recovery";
                let made = Recovery {
                    questions: q,
                    answers: a,
                    date_set: number(&r, "date_set")?,
                    ip_set: string(&r, "ip_set", "0.0.0.0"),
                    previous_pass: if change { None } else { text(&r, "previous_pass")? },
                    earlier_pass: if change { None } else { text(&r, "earlier_pass")? },
                };
                if change {
                    pending = Some(made);
                } else {
                    recovery = Some(made);
                }
            }
        }
        let mut contact = None;
        for r in self.rows("player_contact_details", "`playerID` = ?", "`playerID`", Arg::Long(id))? {
            contact = Some(ContactDetails {
                full_name: string(&r, "fullname", ""),
                zip_code: string(&r, "zipcode", ""),
                country: string(&r, "country", ""),
                email: text(&r, "email")?,
                date_modified: number(&r, "date_modified")?,
                ip: string(&r, "ip", "0.0.0.0"),
            });
        }
        let mut attempts = Vec::new();
        for r in self.rows("recovery_attempts", "`playerID` = ?", "`dbid`", Arg::Long(id))? {
            attempts.push(RecoveryAttempt {
                username: string(&r, "username", ""),
                time: number(&r, "time")?,
                ip: string(&r, "ip", "0.0.0.0"),
            });
        }
        let mut changes = Vec::new();
        for r in self.rows("player_security_changes", "`playerID` = ?", "`id`", Arg::Long(id))? {
            changes.push(SecurityChange {
                event: string(&r, "eventalias", ""),
                date: number(&r, "date")?,
                ip: string(&r, "ip", "0.0.0.0"),
                message: string(&r, "message", ""),
            });
        }
        Ok(Security { recovery, pending_recovery: pending, contact_details: contact, attempts, changes })
    }

    /// `curstats`, `maxstats` and `experience`, by their shared column names; [`NO_SKILL_ROW`] where a table has no
    /// row, a value no int column holds.
    fn skills(&mut self, id: i64) -> Result<Vec<(String, SkillColumns)>, Fail> {
        let mut out: Vec<(String, SkillColumns)> = Vec::new();
        let tables = ["curstats", "maxstats", "experience"];
        for (t, table) in tables.iter().enumerate() {
            for r in self.rows(table, "`playerID` = ?", "`playerID`", Arg::Long(id))? {
                for (k, _) in &r.columns {
                    if k == "playerid" {
                        continue;
                    }
                    let v = i64::from(integer(&r, k, 0)?);
                    match out.iter_mut().find(|(n, _)| n == k) {
                        Some(e) => e.1[t] = v,
                        None => {
                            let mut made = [NO_SKILL_ROW; 3];
                            made[t] = v;
                            out.push((k.clone(), made));
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// A container's items through `itemstatuses`, in slot order where the container keeps one.
    fn items(&mut self, container: &str, id: i64, slotted: bool) -> Result<Vec<Item>, Fail> {
        let sql = format!(
            "SELECT s.`catalogID`, s.`amount`, s.`noted`, s.`wielded`, s.`durability` FROM {} i JOIN {} s ON i.`itemID` = s.`itemID` WHERE i.`playerID` = ? ORDER BY {}i.`itemID`",
            self.table(container),
            self.table("itemstatuses"),
            if slotted { "i.`slot`, " } else { "" }
        );
        let a = self.query(&sql, &[Arg::Long(id)])?;
        let mut out = Vec::new();
        for r in &a.rows {
            out.push(Item {
                catalog_id: narrow(get_long(&r[0])?, "catalogID")?,
                amount: narrow(get_long(&r[1])?, "amount")?,
                noted: get_long(&r[2])? == 1,
                wielded: get_long(&r[3])? == 1,
                durability: narrow(get_long(&r[4])?, "durability")?,
            });
        }
        Ok(out)
    }

    /// Every row of `table` matching `where_`, each by lower-cased column name; none when the table is absent.
    fn rows(&mut self, table: &str, where_: &str, order: &str, arg: Arg) -> Result<Vec<Row>, Fail> {
        if !self.has(table)? {
            return Ok(Vec::new());
        }
        let a = self.query(&format!("SELECT * FROM {} WHERE {where_} ORDER BY {order}", self.table(table)), &[arg])?;
        let names: Vec<String> = a.names.iter().map(|n| to_lower_case(n)).collect();
        let mut out = Vec::new();
        for values in a.rows {
            let mut r = Row::new();
            for (n, v) in names.iter().zip(values) {
                r.put(n, v);
            }
            out.push(r);
        }
        Ok(out)
    }

    /// Rolls back what is open and closes the connection.
    pub fn close(&mut self) -> Result<(), SourceError> {
        let rolled = match &mut self.c {
            Db::Sqlite(c) => c.execute_batch("ROLLBACK").map_err(SourceError::from),
            Db::Mysql(c) => {
                use mysql::prelude::Queryable;
                c.query_drop("ROLLBACK").map_err(SourceError::from)
            }
            Db::Closed => Ok(()),
        };
        self.c = Db::Closed;
        rolled
    }
}

impl Drop for UpstreamSchema {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// A skill a table has no row for.
pub const NO_SKILL_ROW: i64 = i64::MIN;

/// `jdbc:mysql://host[:port]/database[?properties]`'s host, port and database.
fn jdbc_url(url: &str) -> Result<(String, u16, String), SourceError> {
    let bad = || SourceError::new(Some("08001"), 0, format!("not a MySQL JDBC URL: {url}"));
    let rest = url.strip_prefix("jdbc:mysql://").or_else(|| url.strip_prefix("jdbc:mariadb://")).ok_or_else(bad)?;
    let rest = rest.split('?').next().unwrap_or("");
    let (authority, database) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| bad())?),
        None => (authority, 3306),
    };
    Ok((host.to_string(), port, database.to_string()))
}

/// sqlite-jdbc's `getObject`: by the value's storage class, an INTEGER that fits an int an `Integer`.
fn sqlite_object(v: rusqlite::types::ValueRef<'_>) -> Value {
    use rusqlite::types::ValueRef;
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => i32::try_from(i).map_or(Value::Long(i), Value::Int),
        ValueRef::Real(d) => Value::Double(d),
        ValueRef::Text(t) => Value::Text(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => Value::Bytes(b.to_vec()),
    }
}

/// The binary collation's id: a column of bytes rather than text.
const BINARY: u16 = 63;

/// Connector/J's `getObject` of a column of `k`'s type.
fn mysql_object(k: &mysql::Column, v: mysql::Value) -> Value {
    use mysql::consts::{ColumnFlags, ColumnType as T};
    let unsigned = k.flags().contains(ColumnFlags::UNSIGNED_FLAG);
    let int = |v: &mysql::Value| -> i128 {
        match v {
            mysql::Value::Int(i) => i128::from(*i),
            mysql::Value::UInt(u) => i128::from(*u),
            mysql::Value::Bytes(b) => String::from_utf8_lossy(b).trim().parse().unwrap_or(0),
            _ => 0,
        }
    };
    if v == mysql::Value::NULL {
        return Value::Null;
    }
    match k.column_type() {
        T::MYSQL_TYPE_TINY | T::MYSQL_TYPE_SHORT | T::MYSQL_TYPE_INT24 => Value::Int(int(&v) as i32),
        T::MYSQL_TYPE_LONG => {
            if unsigned {
                Value::Long(int(&v) as i64)
            } else {
                Value::Int(int(&v) as i32)
            }
        }
        T::MYSQL_TYPE_LONGLONG => {
            if unsigned {
                Value::BigInt(int(&v))
            } else {
                Value::Long(int(&v) as i64)
            }
        }
        T::MYSQL_TYPE_FLOAT => match v {
            mysql::Value::Float(f) => Value::Float(f),
            mysql::Value::Double(d) => Value::Float(d as f32),
            _ => Value::Float(0.0),
        },
        T::MYSQL_TYPE_DOUBLE => match v {
            mysql::Value::Double(d) => Value::Double(d),
            mysql::Value::Float(f) => Value::Double(f64::from(f)),
            _ => Value::Double(0.0),
        },
        T::MYSQL_TYPE_DECIMAL | T::MYSQL_TYPE_NEWDECIMAL => match v {
            mysql::Value::Bytes(b) => Value::Decimal(String::from_utf8_lossy(&b).into_owned()),
            other => Value::Decimal(format!("{}", int(&other))),
        },
        T::MYSQL_TYPE_BIT if k.column_length() == 1 => match v {
            mysql::Value::Bytes(b) => Value::Bool(b.first().is_some_and(|&x| x != 0)),
            other => Value::Bool(int(&other) != 0),
        },
        T::MYSQL_TYPE_DATE | T::MYSQL_TYPE_NEWDATE => match v {
            mysql::Value::Date(0, 0, 0, ..) => Value::Null,
            mysql::Value::Date(y, m, d, ..) => Value::Temporal("Date", format!("{y:04}-{m:02}-{d:02}")),
            _ => Value::Null,
        },
        T::MYSQL_TYPE_DATETIME | T::MYSQL_TYPE_DATETIME2 => match v {
            mysql::Value::Date(0, 0, 0, ..) => Value::Null,
            mysql::Value::Date(y, mo, d, h, mi, s, us) => {
                let mut t = format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}");
                if s != 0 || us != 0 {
                    t.push_str(&format!(":{s:02}"));
                }
                if us != 0 {
                    let mut f = format!("{:06}", us);
                    // LocalTime.toString: three digits a group, as many groups as the fraction needs.
                    while f.ends_with("000") {
                        f.truncate(f.len() - 3);
                    }
                    t.push('.');
                    t.push_str(&f);
                }
                Value::Temporal("LocalDateTime", t)
            }
            _ => Value::Null,
        },
        T::MYSQL_TYPE_TIMESTAMP | T::MYSQL_TYPE_TIMESTAMP2 => match v {
            mysql::Value::Date(0, 0, 0, ..) => Value::Null,
            mysql::Value::Date(y, mo, d, h, mi, s, us) => {
                let mut f = format!("{:09}", u64::from(us) * 1000);
                while f.len() > 1 && f.ends_with('0') {
                    f.pop();
                }
                Value::Temporal("Timestamp", format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}.{f}"))
            }
            _ => Value::Null,
        },
        T::MYSQL_TYPE_TIME | T::MYSQL_TYPE_TIME2 => match v {
            mysql::Value::Time(neg, d, h, mi, s, _) => {
                let hours = i64::from(d) * 24 + i64::from(h);
                Value::Temporal("Time", format!("{}{hours:02}:{mi:02}:{s:02}", if neg { "-" } else { "" }))
            }
            _ => Value::Null,
        },
        T::MYSQL_TYPE_YEAR => Value::Temporal("Date", format!("{:04}-01-01", int(&v))),
        _ => match v {
            mysql::Value::Bytes(b) if k.character_set() == BINARY => Value::Bytes(b),
            mysql::Value::Bytes(b) => Value::Text(String::from_utf8_lossy(&b).into_owned()),
            mysql::Value::Int(i) => Value::Long(i),
            mysql::Value::UInt(u) => Value::BigInt(i128::from(u)),
            mysql::Value::Float(f) => Value::Float(f),
            mysql::Value::Double(d) => Value::Double(d),
            _ => Value::Null,
        },
    }
}

/// `ResultSet.getLong` of a column as `getObject` read it: a NULL is 0, text read as its number.
fn get_long(v: &Value) -> Result<i64, SourceError> {
    match v {
        Value::Null => Ok(0),
        Value::BigInt(b) => i64::try_from(*b).map_err(|_| {
            SourceError::new(Some("22003"), 0, format!("Value '{b}' is outside of valid range for type java.lang.Long"))
        }),
        n if n.is_number() => Ok(n.long_value()),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Text(s) => Ok(text_long(s)),
        Value::Bytes(b) => Ok(text_long(&String::from_utf8_lossy(b))),
        _ => Err(SourceError::new(Some("22018"), 0, format!("Cannot convert {v} to long"))),
    }
}

/// SQLite's reading of text as an integer: the leading whitespace, a sign and the digits that follow, 0 for none,
/// held at a long's ends.
fn text_long(s: &str) -> i64 {
    let t = s.trim_start();
    let (negative, digits) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let mut v: i128 = 0;
    for b in digits.bytes().take_while(u8::is_ascii_digit) {
        v = (v * 10 + i128::from(b - b'0')).min(i128::from(i64::MAX) + 1);
    }
    let v = if negative { -v } else { v };
    v.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

/// Text as the row holds it; NULL text reads as `absent` too, since fastrsc's columns hold none.
fn string(r: &Row, column: &str, absent: &str) -> String {
    match r.get(column) {
        None | Some(Value::Null) => absent.to_string(),
        Some(v) => v.to_string(),
    }
}

/// `(String) r.get(column)`: text, or none for a NULL or an absent column.
fn text(r: &Row, column: &str) -> Result<Option<String>, Fail> {
    match r.get(column) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Text(s)) => Ok(Some(s.clone())),
        Some(v) => {
            Err(Fail::Runtime(format!("class of {column}'s value {v} cannot be cast to class java.lang.String")))
        }
    }
}

/// `Long.parseLong(v.toString().trim())`.
fn parse_long(v: &Value) -> Result<i64, Fail> {
    let s = v.to_string();
    let t = trim(&s);
    fastrsc_java::number::parse_long(t, 10).map_err(|_| Fail::Number(fastrsc_java::number::parse_message(t, 10)))
}

/// A number as `getInt` reads it: a NULL is 0. A column the database lacks reads as `absent`, its patch's default.
fn integer(r: &Row, column: &str, absent: i32) -> Result<i32, Fail> {
    let Some(v) = r.get(column) else {
        return Ok(absent);
    };
    if *v == Value::Null {
        return Ok(0);
    }
    let n = if v.is_number() { whole(v)? } else { parse_long(v)? };
    narrow(n, column)
}

fn number(r: &Row, column: &str) -> Result<i64, Fail> {
    match r.get(column) {
        None | Some(Value::Null) => Ok(0),
        Some(v) if v.is_number() => whole(v),
        Some(v) => parse_long(v),
    }
}

/// A whole number, a BIGINT UNSIGNED's included, that fits a long.
fn whole(n: &Value) -> Result<i64, Fail> {
    match n {
        Value::BigInt(b) => i64::try_from(*b).map_err(|_| Fail::Number("BigInteger out of long range".to_string())),
        other => Ok(other.long_value()),
    }
}

/// `v` as an int, which every number upstream reads with getInt is; past it, upstream's own load fails too.
fn narrow(v: i64, column: &str) -> Result<i32, Fail> {
    i32::try_from(v).map_err(|_| Fail::Number(format!("{column} {v} is past an int")))
}
