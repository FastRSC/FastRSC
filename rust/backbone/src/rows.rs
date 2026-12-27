//! A deployment's rows as text, the form `EmbeddedDeployment.rows` hashes for a replay's SAVED record: every table
//! of the schema but `schema_migrations`, a partitioned table whole under its own name and its partitions not
//! apart (they are named by date), each row's columns but its timestamps (the database's clock), an account's place
//! on the bus its socials stand at (the bus's ids) and the public handles of users and session tokens (its random
//! draws) as text, tab-separated with `\N` for null, the rows
//! sorted by every column in order byte by byte. A cache key is its name: `cache_keys`' ids are taken in the order
//! the worlds' store lanes first write each key, which they race for, so that table's ids are left out too; as are
//! those of `staff_actions` and `abuse_reports`. `game_log_chunks` is its lines, as the view `game_log` gives
//! them, under that name. The login history's tables are not among them.

use crate::database::Database;
use crate::sql::{Conn, Failure, P, get};
use fastrsc_server::persist::StoreError;
use sha2::{Digest, Sha256};

const RACED_IDS: [&str; 3] = ["cache_keys", "staff_actions", "abuse_reports"];
const CHUNKS: &str = "game_log_chunks";
const LINES: &str = "game_log";
const LINE_COLUMNS: [&str; 7] = ["at_ws", "world", "kind", "actor", "target", "message", "detail"];
const UNDIGESTED: [&str; 3] = ["game_session_log", "login_refusals", "character_last_world"];
const RANDOM_COLUMNS: [(&str, &str); 2] = [("users", "handle"), ("session_tokens", "handle")];
/// Columns that hold a place on the bus, an id of its messages: what the bus's tables are, apart.
const BUS_COLUMNS: [(&str, &str); 1] = [("accounts", "socials_version")];

/// One table's rows: its name, the columns read, and a line a row, without its line feed.
pub struct Table {
    pub name: String,
    pub columns: Vec<String>,
    pub lines: Vec<String>,
}

/// Column `name` of the row `t` as text; a `cache_key` array as its keys' names, in its order.
fn text(name: &str) -> String {
    let column = format!("t.\"{name}\"");
    if name == "cache_key" {
        format!(
            "CASE WHEN {column} IS NULL THEN NULL ELSE ARRAY(SELECT k.name FROM unnest({column}) WITH ORDINALITY u (id, o) JOIN cache_keys k ON k.id = u.id ORDER BY u.o)::text END"
        )
    } else {
        format!("{column}::text")
    }
}

fn tables(c: &mut Conn) -> Result<Vec<String>, Failure> {
    let mut out = Vec::new();
    for rs in c.query(
        "SELECT c.relname FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = current_schema() AND c.relkind IN ('r', 'p') AND NOT c.relispartition AND c.relname <> 'schema_migrations' ORDER BY c.relname COLLATE \"C\"",
        &[],
    )? {
        out.push(get::string(&rs, 1)?);
    }
    Ok(out)
}

fn columns(c: &mut Conn, table: &str) -> Result<Vec<String>, Failure> {
    let mut out = Vec::new();
    for rs in c.query(
        "SELECT column_name FROM information_schema.columns WHERE table_schema = current_schema() AND table_name = ? AND data_type NOT LIKE 'timestamp%' ORDER BY ordinal_position",
        &[P::str(table)],
    )? {
        out.push(get::string(&rs, 1)?);
    }
    Ok(out)
}

/// Every table's rows, by table name; `without` names further columns to leave out, each a table and a column.
pub fn tables_text(db: &Database, without: &[(&str, &str)]) -> Result<Vec<Table>, StoreError> {
    db.tx(|c| {
        let mut names: Vec<String> = tables(c)?.into_iter().filter(|t| !UNDIGESTED.contains(&t.as_str())).collect();
        if let Some(at) = names.iter().position(|t| t == CHUNKS) {
            names.remove(at);
            names.push(LINES.to_string());
            names.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
        }
        let mut out = Vec::new();
        for table in names {
            let mut read =
                if table == LINES { LINE_COLUMNS.iter().map(|s| s.to_string()).collect() } else { columns(c, &table)? };
            if RACED_IDS.contains(&table.as_str()) {
                read.retain(|name| name != "id");
            }
            read.retain(|name| {
                !RANDOM_COLUMNS
                    .iter()
                    .chain(&BUS_COLUMNS)
                    .chain(without)
                    .any(|(t, column)| *t == table && column == name)
            });
            let mut lines = Vec::new();
            if !read.is_empty() {
                let selected: Vec<String> =
                    read.iter().enumerate().map(|(i, name)| format!("{} c{i}", text(name))).collect();
                let order: Vec<String> = (0..read.len()).map(|i| format!("c{i} COLLATE \"C\"")).collect();
                let q = format!(
                    "SELECT * FROM (SELECT {} FROM \"{table}\" t) r ORDER BY {}",
                    selected.join(", "),
                    order.join(", ")
                );
                for rs in c.query(&q, &[])? {
                    let mut line = String::new();
                    for i in 1..=read.len() {
                        if i > 1 {
                            line.push('\t');
                        }
                        match get::opt_string(&rs, i)? {
                            Some(v) => line.push_str(&v),
                            None => line.push_str("\\N"),
                        }
                    }
                    lines.push(line);
                }
            }
            out.push(Table { name: table, columns: read, lines });
        }
        Ok(out)
    })
}

/// The deployment's rows, JSON `{"<table>":{"rows":n,"sha256":"<hex>"},…}` by table name, each line ended by LF.
pub fn digest(db: &Database) -> Result<String, StoreError> {
    let mut out = String::from("{");
    for table in tables_text(db, &[])? {
        let mut sha = Sha256::new();
        for line in &table.lines {
            sha.update(line.as_bytes());
            sha.update(b"\n");
        }
        if out.len() > 1 {
            out.push(',');
        }
        let hex: String = sha.finalize().iter().map(|b| format!("{b:02x}")).collect();
        out.push_str(&format!("\"{}\":{{\"rows\":{},\"sha256\":\"{hex}\"}}", table.name, table.lines.len()));
    }
    out.push('}');
    Ok(out)
}
