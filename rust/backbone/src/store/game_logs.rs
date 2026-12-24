//! `fastrsc.backbone.store.GameLogs`: where a world's game log rows go: the lossy logs (chat, private messages,
//! trades, generic lines, the live feed, NPCs' drops) into `game_log_chunks`, a row a kind and UTC day of the batch
//! holding its lines' columns as arrays in the batch's order, all of a batch in one statement (`game_log` is the
//! view of them a line a row); staff rows into `staff_actions` and abuse reports into `abuse_reports`, which are
//! records. A batch of lossy rows alone commits without waiting for the log's flush; one with a record waits for
//! it.
//!
//! A row's characters are its `actor` and `target`; a name the row's character stands for is left out of `detail`,
//! and one with no character (a typed name not online, `Global$`) is kept there under its column's name. No row is
//! refused for what it holds: text loses its NUL characters, which Postgres's text and jsonb cannot hold, to
//! U+FFFD, and a column of a type the value is not takes its text or NULL.

use crate::sql::{Conn, Failure, P};
use fastrsc_server::persist::game_log_row::{GameLogRow, Table, Value};

/// The UTC day a line's wall second is of, which its chunk is of: a day's partition of `game_log_chunks` holds
/// only that day's lines (V5__game_log_packed.sql), so a drain across midnight writes a chunk each side.
const DAY: i64 = 86_400;

/// `rows` written by `world` in `c`'s transaction, on a connection whose transactions commit without waiting for
/// the flush (`synchronous_commit = off`, the session's): one holding a record waits for it.
pub fn write(c: &mut Conn, world: i32, rows: &[GameLogRow]) -> Result<(), Failure> {
    let (mut lossy, mut staff, mut reports) = (Vec::new(), Vec::new(), Vec::new());
    for r in rows {
        match r.table {
            Table::StaffLogs | Table::StaffCommands => staff.push(r),
            Table::GameReports => reports.push(r),
            _ => lossy.push(r),
        }
    }
    if !staff.is_empty() || !reports.is_empty() {
        c.update("SET LOCAL synchronous_commit = on", &[])?;
    }
    if !lossy.is_empty() {
        write_lossy(c, world, &lossy)?;
    }
    if !staff.is_empty() {
        write_staff(c, world, &staff)?;
    }
    if !reports.is_empty() {
        write_reports(c, world, &reports)?;
    }
    Ok(())
}

/// One chunk's lines of a batch, in the batch's order; a column whose every line is NULL is written NULL.
struct Chunk {
    kind: &'static str,
    day: i64,
    from: i64,
    to: i64,
    at: Vec<Option<i64>>,
    actor: Vec<Option<i64>>,
    target: Vec<Option<i64>>,
    message: Vec<Option<String>>,
    detail: Vec<Option<String>>,
}

fn write_lossy(c: &mut Conn, world: i32, rows: &[&GameLogRow]) -> Result<(), Failure> {
    let mut chunks: Vec<Chunk> = Vec::new();
    for r in rows {
        let v = &r.values;
        let mut message = None;
        let mut d = Json::default();
        let kind = match r.table {
            Table::ChatLogs => {
                message = text(&v[1]);
                d.name_unless(r.actor, "sender", &v[0]);
                "chat"
            }
            Table::PrivateMessageLogs => {
                message = text(&v[1]);
                d.name_unless(r.actor, "sender", &v[0]);
                d.name_unless(r.target, "receiver", &v[2]);
                "private"
            }
            Table::TradeLogs => {
                d.name_unless(r.actor, "player1", &v[0]);
                d.name_unless(r.target, "player2", &v[1]);
                d.put("player1_items", &v[2]);
                d.put("player2_items", &v[3]);
                d.put("player1_ip", &v[4]);
                d.put("player2_ip", &v[5]);
                "trade"
            }
            Table::GenericLogs => {
                message = text(&v[0]);
                "generic"
            }
            Table::LiveFeeds => {
                message = text(&v[1]);
                d.name_unless(r.actor, "username", &v[0]);
                "live_feed"
            }
            Table::Droplogs => {
                d.put("item", &v[0]);
                d.put("amount", &v[2]);
                d.put("npc", &v[3]);
                "drop"
            }
            Table::StaffLogs | Table::StaffCommands | Table::GameReports => unreachable!("a record, not a lossy row"),
        };
        let day = r.time.div_euclid(DAY);
        let at = match chunks.iter().position(|k| k.kind == kind && k.day == day) {
            Some(at) => at,
            None => {
                chunks.push(Chunk {
                    kind,
                    day,
                    from: i64::MAX,
                    to: i64::MIN,
                    at: Vec::new(),
                    actor: Vec::new(),
                    target: Vec::new(),
                    message: Vec::new(),
                    detail: Vec::new(),
                });
                chunks.len() - 1
            }
        };
        let k = &mut chunks[at];
        k.from = k.from.min(r.time);
        k.to = k.to.max(r.time);
        k.at.push(Some(r.time));
        k.actor.push(id(r.actor));
        k.target.push(id(r.target));
        k.message.push(message);
        k.detail.push(d.or_null());
    }
    let longs = |v: Vec<Option<i64>>| if v.iter().any(Option::is_some) { P::LongsOrNull(v) } else { P::NullArray };
    let texts = |v: Vec<Option<String>>| if v.iter().any(Option::is_some) { P::TextsOrNull(v) } else { P::NullArray };
    let each: Vec<Vec<P>> = chunks
        .into_iter()
        .map(|k| {
            vec![
                P::Long(k.from),
                P::Long(k.to),
                P::Int(world),
                P::str(k.kind),
                P::LongsOrNull(k.at),
                longs(k.actor),
                longs(k.target),
                texts(k.message),
                texts(k.detail),
            ]
        })
        .collect();
    c.insert_batch(
        "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail) VALUES (?, ?, ?, ?::log_kind, ?::bigint[], ?::bigint[], ?::bigint[], ?::text[], ?::jsonb[])",
        &each,
    )?;
    Ok(())
}

/// The reference's staff_logs rows, and this server's staff command rows (`staff_command`), as staff rows: the
/// issuer the staff member's name and account, the account the affected player's, and the rest, the characters'
/// ids and the wall second among them, in `detail`.
fn write_staff(c: &mut Conn, world: i32, rows: &[&GameLogRow]) -> Result<(), Failure> {
    let each: Vec<Vec<P>> = rows
        .iter()
        .map(|r| {
            let v = &r.values;
            let mut d = Json::default();
            d.put("time_ws", &Value::Long(r.time));
            d.put("staff_character", &id(r.actor).map_or(Value::Null, Value::Long));
            d.put("affected_character", &id(r.target).map_or(Value::Null, Value::Long));
            let columns = r.table.columns();
            let command = r.table == Table::StaffCommands;
            for k in (if command { 1 } else { 2 })..columns.len() {
                d.put(columns[k], &v[k]);
            }
            let action = if command {
                "staff_command".to_string()
            } else {
                format!("staff_log {}", text(&v[1]).unwrap_or_else(|| "null".to_string()))
            };
            vec![
                P::Int(world),
                id(r.target).map_or(P::NullLong, P::Long),
                P::Str(text(&v[0])),
                id(r.actor).map_or(P::NullLong, P::Long),
                P::Str(Some(action)),
                P::Str(Some(d.or_empty())),
            ]
        })
        .collect();
    c.insert_batch(
        "INSERT INTO staff_actions (world, account_id, issuer, issuer_id, action, detail) VALUES (?, (SELECT account_id FROM characters WHERE id = ?), ?, (SELECT account_id FROM characters WHERE id = ?), ?, ?::jsonb)",
        &each,
    )?;
    Ok(())
}

/// The reference's game_reports rows: the characters where the engine knew them, the names as typed beside them.
fn write_reports(c: &mut Conn, world: i32, rows: &[&GameLogRow]) -> Result<(), Failure> {
    let int = |v: &Value| P::int_or_null(integer(v));
    let flag = |v: &Value| boolean(v).map_or(P::NullBool, P::Bool);
    let each: Vec<Vec<P>> = rows
        .iter()
        .map(|r| {
            let v = &r.values;
            vec![
                P::Long(r.time),
                P::Int(world),
                id(r.actor).map_or(P::NullLong, P::Long),
                P::Str(Some(text(&v[0]).unwrap_or_default())),
                id(r.target).map_or(P::NullLong, P::Long),
                P::Str(Some(text(&v[1]).unwrap_or_default())),
                P::Int(integer(&v[2]).unwrap_or(0)),
                P::Str(text(&v[3])),
                int(&v[4]),
                int(&v[5]),
                int(&v[6]),
                int(&v[7]),
                flag(&v[8]),
                flag(&v[9]),
            ]
        })
        .collect();
    c.insert_batch(
        "INSERT INTO abuse_reports (at_ws, world, reporter, reporter_name, reported, reported_name, reason, chatlog, reporter_x, reporter_y, reported_x, reported_y, suggests_or_mutes, tried_apply_action) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, coalesce(?, 0), ?, ?, ?)",
        &each,
    )?;
    Ok(())
}

/// A character's id, none for none.
fn id(character: i64) -> Option<i64> {
    (character != 0).then_some(character)
}

/// `String.valueOf` of the value; none for null.
fn value_of(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::Int(n) => Some(n.to_string()),
        Value::Long(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Text(s) => Some(s.clone()),
    }
}

/// The value's text, its NUL characters U+FFFD; none for null.
fn text(v: &Value) -> Option<String> {
    value_of(v).map(|s| if s.contains('\0') { s.replace('\0', "\u{fffd}") } else { s })
}

fn integer(v: &Value) -> Option<i32> {
    match v {
        Value::Int(n) => Some(*n),
        Value::Long(n) => i32::try_from(*n).ok(),
        Value::Text(s) => fastrsc_java::number::parse_int(fastrsc_java::string::trim(s), 10).ok(),
        Value::Null | Value::Bool(_) => None,
    }
}

fn boolean(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Int(n) => Some(*n != 0),
        Value::Long(n) => Some(*n != 0),
        Value::Null => None,
        Value::Text(s) => Some(fastrsc_java::string::trim(s).eq_ignore_ascii_case("true")),
    }
}

/// A JSON object built field by field: a whole number or a boolean as itself, any other value as its text.
#[derive(Default)]
struct Json {
    b: String,
}

impl Json {
    /// `name`'s value, unless `character` is the one the value names.
    fn name_unless(&mut self, character: i64, name: &str, value: &Value) {
        if character == 0 {
            self.put(name, value);
        }
    }

    fn put(&mut self, name: &str, value: &Value) {
        self.b.push_str(if self.b.is_empty() { "{" } else { ", " });
        self.string(name);
        self.b.push_str(": ");
        match value {
            Value::Null => self.b.push_str("null"),
            Value::Int(n) => self.b.push_str(&n.to_string()),
            Value::Long(n) => self.b.push_str(&n.to_string()),
            Value::Bool(v) => self.b.push_str(&v.to_string()),
            Value::Text(s) => self.string(s),
        }
    }

    /// The string as Java's holds it, a UTF-16 unit at a time: a lone surrogate, which Rust's text cannot hold,
    /// never reaches here.
    fn string(&mut self, s: &str) {
        self.b.push('"');
        for ch in s.chars() {
            match ch {
                '"' => self.b.push_str("\\\""),
                '\\' => self.b.push_str("\\\\"),
                '\0' => self.b.push('\u{fffd}'),
                ch if (ch as u32) < 0x20 => self.b.push_str(&format!("\\u{:04x}", ch as u32)),
                ch => self.b.push(ch),
            }
        }
        self.b.push('"');
    }

    /// The object, or none when it has no field.
    fn or_null(self) -> Option<String> {
        if self.b.is_empty() { None } else { Some(self.b + "}") }
    }

    fn or_empty(self) -> String {
        self.or_null().unwrap_or_else(|| "{}".to_string())
    }
}
