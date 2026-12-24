//! `fastrsc.backbone.Partitions`: the partitions of the logs and records (docs/schema.md §2.2, §2.4):
//! `game_log_chunks` one a day of wall time (the UTC day of its lines' wall seconds), `staff_actions` and `handovers`
//! one a month of the database's clock (UTC), `game_session_log` and `login_refusals` one a month of wall ms (UTC). A
//! pass makes today's and tomorrow's day and this month's and next month's, packs each closed day's lines again into
//! chunks of up to a thousand and gives it its GINs on the chunks' actors and targets, and with a retention drops each
//! day whose every line is older than it, never deleting a row; with the login history's, each month of it whose every
//! row is older. A day still being written has GINs of its own on its actors and targets (`_open_actor`,
//! `_open_target`), so a staff read of what a character did today finds its chunks without reading the whole day
//! (docs/schema.md §3.5); the closed day's replace them, built once over the packed chunks. It also closes the login
//! history's sessions of instances no longer up that their going down did not close.
//! Each table's default partition takes a row no partition covers, so no write waits for a pass; while it holds rows
//! of a range, that range's partition cannot be made, which a pass logs as an ALERT and passes over.

use crate::database::Database;
use crate::sql::{Conn, SqlError, get};
use std::collections::{BTreeMap, HashSet};
use std::time::Duration;

/// The advisory lock a pass holds, so that one world's runs at a time; a world finding it held skips its pass.
pub const LOCK: i64 = 0x6661_7374_7273_6370;
pub const DAY: i64 = 86_400;
const MONTHLY: [&str; 2] = ["staff_actions", "handovers"];
/// The tables partitioned by a month of wall ms.
const MONTHLY_MS: [&str; 2] = ["game_session_log", "login_refusals"];
const DAILY: &str = "game_log_chunks";
const ACTOR: &str = "_actor";
const TARGET: &str = "_target";
/// A day's chunks' storage (V5__game_log_packed.sql): any chunk of more than a few lines goes to TOAST, compressed.
const DAY_STORAGE: &str = "toast_tuple_target = 128";
/// A closed day's chunk's lines at most (docs/schema.md §3.5).
const CHUNK: i32 = 1_000;
/// How long a pass's DDL waits for its table's lock before it gives up until the next pass.
const LOCK_TIMEOUT: &str = "5s";
/// How long a closed day's packing and index are waited for, which read the whole day.
const INDEX_TIMEOUT: Duration = Duration::from_millis(30 * 60_000);

/// What a pass did, by partition and index name, and how many login sessions it closed; `ran` false when another
/// world's pass held the lock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pass {
    pub ran: bool,
    pub made: Vec<String>,
    pub indexed: Vec<String>,
    pub dropped: Vec<String>,
    pub closed: u64,
}

/// A month of the proleptic Gregorian calendar (`YearMonth`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Month {
    year: i64,
    month: i64,
}

/// The days from 1970-01-01 of a civil date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day from 1970-01-01 (`civil_from_days`).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl Month {
    fn of_day(day: i64) -> Month {
        let (year, month, _) = civil_from_days(day);
        Month { year, month }
    }

    fn of_ms(ms: i64) -> Month {
        Month::of_day(ms.div_euclid(86_400_000))
    }

    fn plus(self, months: i64) -> Month {
        let n = self.year * 12 + self.month - 1 + months;
        Month { year: n.div_euclid(12), month: n.rem_euclid(12) + 1 }
    }

    /// Its first day, from 1970-01-01.
    fn first_day(self) -> i64 {
        days_from_civil(self.year, self.month, 1)
    }

    fn start_ms(self) -> i64 {
        self.first_day() * 86_400_000
    }

    /// `yyyyMM`.
    fn name(self) -> String {
        format!("{:04}{:02}", self.year, self.month)
    }

    /// `YearMonth.toString`: `yyyy-MM`.
    fn shown(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    /// `atDay(1)`'s `LocalDate.toString`: `yyyy-MM-01`.
    fn first_shown(self) -> String {
        format!("{}-01", self.shown())
    }
}

/// One pass on a connection of its own, under the advisory lock; skipped while another world's holds it. A step the
/// database refuses is logged and the pass goes on to the next. `wall_seconds`: the world's wall clock, none while it
/// has none, when only the monthly tables are kept; `retention_days`: `game_log_retention_days`;
/// `login_retention_days`: `login_history_retention_days`.
pub fn upkeep(
    db: &Database,
    wall_seconds: Option<i64>,
    retention_days: Option<i32>,
    login_retention_days: Option<i32>,
    log: &dyn Fn(&str),
) -> Result<Pass, SqlError> {
    // The lock is the session's, so the connection's close releases it, a pass that fails midway included. A pass
    // that ends releases it first: the close ends the session only once its backend has exited, after the close
    // returns, and the next pass would find the lock still held until then.
    let mut c = db.dedicated("partitions")?;
    if !get::bool(&c.query(&format!("SELECT pg_try_advisory_lock({LOCK})"), &[])?[0], 1)? {
        return Ok(Pass::default());
    }
    c.update(&format!("SET lock_timeout = '{LOCK_TIMEOUT}'"), &[])?;
    let pass = pass(&mut c, wall_seconds, retention_days, login_retention_days, log)?;
    c.query(&format!("SELECT pg_advisory_unlock({LOCK})"), &[])?;
    Ok(pass)
}

fn pass(
    c: &mut Conn,
    wall_seconds: Option<i64>,
    retention_days: Option<i32>,
    login_retention_days: Option<i32>,
    log: &dyn Fn(&str),
) -> Result<Pass, SqlError> {
    let mut out = Pass { ran: true, ..Pass::default() };
    let now_ms = get::long(&c.query("SELECT (extract(epoch FROM now()) * 1000)::bigint", &[])?[0], 1)?;
    let month = Month::of_ms(now_ms);
    for table in MONTHLY {
        let have: Vec<String> = partitions(c, table)?.into_keys().collect();
        for m in [month, month.plus(1)] {
            let name = format!("{table}_{}", m.name());
            if !have.contains(&name) {
                make(
                    c,
                    table,
                    &name,
                    "",
                    &format!("'{} 00:00:00+00'", m.first_shown()),
                    &format!("'{} 00:00:00+00'", m.plus(1).first_shown()),
                    "",
                    &format!("{} (UTC)", m.shown()),
                    &mut out.made,
                    log,
                );
            }
        }
    }
    let wall_month = wall_seconds.map_or(month, |s| Month::of_ms(s * 1000));
    let wall_ms = wall_seconds.map_or(now_ms, |s| s * 1000);
    for table in MONTHLY_MS {
        let have: Vec<String> = partitions(c, table)?.into_keys().collect();
        for m in [wall_month, wall_month.plus(1)] {
            let name = format!("{table}_{}", m.name());
            if !have.contains(&name) {
                make(
                    c,
                    table,
                    &name,
                    "",
                    &m.start_ms().to_string(),
                    &m.plus(1).start_ms().to_string(),
                    "",
                    &format!("{} (UTC, wall ms)", m.shown()),
                    &mut out.made,
                    log,
                );
            }
        }
        if let Some(days) = login_retention_days {
            for name in &have {
                if let Some(m) = month_of(table, name)
                    && m.plus(1).start_ms() <= wall_ms - i64::from(days) * DAY * 1000
                    && run(c, &format!("DROP TABLE {name}"), &format!("{name} not dropped"), log)
                {
                    out.dropped.push(name.clone());
                }
            }
        }
    }
    out.closed = close_orphans(c, log);
    let Some(wall_seconds) = wall_seconds else { return Ok(out) };
    let today = wall_seconds.div_euclid(DAY);
    let days = partitions(c, DAILY)?;
    for d in today..=today + 1 {
        let name = day_name(d);
        if !days.contains_key(&name) {
            make(
                c,
                DAILY,
                &name,
                &format!(" (CHECK (to_ws < {}))", (d + 1) * DAY),
                &(d * DAY).to_string(),
                &((d + 1) * DAY).to_string(),
                &format!(" WITH ({DAY_STORAGE})"),
                &format!("wall seconds {} to {}", d * DAY, (d + 1) * DAY),
                &mut out.made,
                log,
            );
        }
    }
    let indexes = indexes(c, DAILY)?;
    for (partition, names) in &indexes {
        let Some(d) = day_of(partition) else { continue };
        if d < today || names.contains(&format!("{partition}{ACTOR}")) {
            continue;
        }
        for column in ["actor", "target"] {
            let index = format!("{partition}_open_{column}");
            if names.contains(&index) {
                continue;
            }
            let create = format!("INDEX IF NOT EXISTS {index} ON {partition} USING gin ({column})");
            if out.made.contains(partition) {
                if run(c, &format!("CREATE {create}"), &format!("{index} not made"), log) {
                    out.indexed.push(index);
                }
            } else if concurrently(c, &index, &create, log) {
                out.indexed.push(index);
            }
        }
    }
    for (partition, closed) in &days {
        let Some(d) = day_of(partition) else { continue };
        if let Some(r) = retention_days
            && (d + 1) * DAY <= wall_seconds - i64::from(r) * DAY
        {
            if run(c, &format!("DROP TABLE {partition}"), &format!("{partition} not dropped"), log) {
                out.dropped.push(partition.clone());
            }
        } else if d < today
            && (!closed || !indexes.get(partition).is_some_and(|n| n.contains(&format!("{partition}{TARGET}"))))
        {
            let index = format!("{partition}{ACTOR}");
            let target = format!("{partition}{TARGET}");
            let timeout = c.set_socket_timeout(INDEX_TIMEOUT);
            if !closed {
                if close(c, partition, &index, &target, log) {
                    out.indexed.push(index);
                    out.indexed.push(target);
                }
            } else if run(
                c,
                &format!("CREATE INDEX IF NOT EXISTS {target} ON {partition} USING gin (target)"),
                &format!("{target} not made"),
                log,
            ) {
                // a day closed before its targets were indexed
                out.indexed.push(target);
            }
            c.set_socket_timeout(timeout);
        }
    }
    Ok(out)
}

/// The login history's sessions still open of an instance that is not its world's up instance: written by a world's
/// writer after its instance went down (a partition, a reap), which the going down did not see. Closed as the going
/// down closes them (`Deployment.closeHistory`), at the database's now.
fn close_orphans(c: &mut Conn, log: &dyn Fn(&str)) -> u64 {
    match c.update(
        "UPDATE game_session_log l SET logout_ms = greatest(l.login_ms, (extract(epoch FROM now()) * 1000)::bigint), logout_reason = 'server_stop', logout_estimated = true WHERE l.logout_ms IS NULL AND NOT EXISTS (SELECT 1 FROM worlds w WHERE w.number = l.world AND w.instance = l.instance AND w.up)",
        &[],
    ) {
        Ok(n) => n,
        Err(e) => {
            log(&format!(
                "partitions: the login history's orphaned sessions not closed, trying again at the next pass: {}",
                e.message
            ));
            0
        }
    }
}

/// Closes `day`: its open day's GINs dropped, its lines packed again a world and kind at a time, in their order, into
/// chunks of up to [`CHUNK`] lines, then its GINs on actors and targets made, in one transaction, so a day with its
/// index on actors is one already packed. The day is locked first: a line of it still being written waits for the
/// commit and lands in the packed day.
fn close(c: &mut Conn, day: &str, index: &str, target: &str, log: &dyn Fn(&str)) -> bool {
    if let Err(e) = c.set_auto_commit(false) {
        log(&format!("partitions: {index} not made, trying again at the next pass: {}", e.message));
        return false;
    }
    let packed = (|| {
        c.update(&format!("LOCK TABLE {day} IN ACCESS EXCLUSIVE MODE"), &[])?;
        c.update(
            &format!(
                "CREATE TEMP TABLE game_log_repack ON COMMIT DROP AS SELECT world, kind, (n - 1) / {CHUNK} AS chunk, min(at_ws) AS from_ws, max(at_ws) AS to_ws, array_agg(at_ws ORDER BY n) AS at_ws, CASE WHEN count(actor) > 0 THEN array_agg(actor ORDER BY n) END AS actor, CASE WHEN count(target) > 0 THEN array_agg(target ORDER BY n) END AS target, CASE WHEN count(message) > 0 THEN array_agg(message ORDER BY n) END AS message, CASE WHEN count(detail) > 0 THEN array_agg(detail ORDER BY n) END AS detail FROM (SELECT c.world, c.kind, l.at_ws, l.actor, l.target, l.message, l.detail, row_number() OVER (PARTITION BY c.world, c.kind ORDER BY c.id, l.line) AS n FROM {day} c CROSS JOIN LATERAL unnest(c.at_ws, c.actor, c.target, c.message, c.detail) WITH ORDINALITY AS l (at_ws, actor, target, message, detail, line)) lines GROUP BY world, kind, (n - 1) / {CHUNK}"
            ),
            &[],
        )?;
        c.update(&format!("TRUNCATE {day}"), &[])?;
        c.update(&format!("DROP INDEX IF EXISTS {day}_open_actor, {day}_open_target"), &[])?;
        c.update(
            &format!(
                "INSERT INTO {day} (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail) SELECT from_ws, to_ws, world, kind, at_ws, actor, target, message, detail FROM game_log_repack ORDER BY world, kind, chunk"
            ),
            &[],
        )?;
        c.update(&format!("CREATE INDEX {index} ON {day} USING gin (actor)"), &[])?;
        c.update(&format!("CREATE INDEX {target} ON {day} USING gin (target)"), &[])?;
        c.commit()
    })();
    let done = match packed {
        Ok(()) => true,
        Err(e) => {
            // the failure that caused the rollback is the one reported
            let _ = c.rollback();
            log(&format!("partitions: {index} not made, trying again at the next pass: {}", e.message));
            false
        }
    };
    // a connection lost here is closed with the pass
    let _ = c.set_auto_commit(true);
    done
}

/// `day`'s partition name: `game_log_chunks_` and its UTC date.
pub fn day_name(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{DAILY}_{y:04}{m:02}{d:02}")
}

fn digits(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_digit())
}

/// The month a partition of `table`'s name is of, or none for a name a pass did not give.
fn month_of(table: &str, name: &str) -> Option<Month> {
    let rest = name.strip_prefix(table)?.strip_prefix('_')?;
    if !digits(rest, 6) {
        return None;
    }
    let (year, month) = (rest[..4].parse().ok()?, rest[4..].parse().ok()?);
    // `yyyy` is the year of the era, from 1
    (year >= 1 && (1..=12).contains(&month)).then_some(Month { year, month })
}

/// The day a partition's name is of, or none for a name a pass did not give. Parsed as `LocalDate.parse` does with
/// its smart resolver: the year of the era from 1, and a day of 29 to 31 past its month's end is the month's last.
fn day_of(name: &str) -> Option<i64> {
    let rest = name.strip_prefix(DAILY)?.strip_prefix('_')?;
    if !digits(rest, 8) {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (rest[..4].parse().ok()?, rest[4..6].parse().ok()?, rest[6..].parse().ok()?);
    let days_in = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => return None,
    };
    (y >= 1 && (1..=31).contains(&d)).then(|| days_from_civil(y, m, d.min(days_in)))
}

/// An open day's GIN made on a day already being written, built concurrently, outside any transaction (the pass's
/// connection commits each statement), so the log's writers go on; one a failed build left invalid is dropped first.
fn concurrently(c: &mut Conn, index: &str, create: &str, log: &dyn Fn(&str)) -> bool {
    let timeout = c.set_socket_timeout(INDEX_TIMEOUT);
    let made = run(c, &format!("DROP INDEX CONCURRENTLY IF EXISTS {index}"), &format!("{index} not made"), log)
        && run(
            c,
            &format!("CREATE {}", create.replacen("INDEX ", "INDEX CONCURRENTLY ", 1)),
            &format!("{index} not made"),
            log,
        );
    c.set_socket_timeout(timeout);
    made
}

/// `table`'s partitions, each with the names of its valid indexes: one a failed concurrent build left is not.
fn indexes(c: &mut Conn, table: &str) -> Result<BTreeMap<String, HashSet<String>>, SqlError> {
    let mut out: BTreeMap<String, HashSet<String>> = BTreeMap::new();
    for row in c.query(
        &format!(
            "SELECT c.relname, ic.relname FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid LEFT JOIN pg_index x ON x.indrelid = c.oid AND x.indisvalid LEFT JOIN pg_class ic ON ic.oid = x.indexrelid WHERE i.inhparent = '{table}'::regclass"
        ),
        &[],
    )? {
        let names = out.entry(get::string(&row, 1)?).or_default();
        if let Some(index) = get::opt_string(&row, 2)? {
            names.insert(index);
        }
    }
    Ok(out)
}

/// `table`'s partitions, each with whether it has the closed day's index.
fn partitions(c: &mut Conn, table: &str) -> Result<BTreeMap<String, bool>, SqlError> {
    let mut out = BTreeMap::new();
    for row in c.query(
        &format!(
            "SELECT c.relname, EXISTS (SELECT 1 FROM pg_index x JOIN pg_class ic ON ic.oid = x.indexrelid WHERE x.indrelid = c.oid AND ic.relname = c.relname || '_actor') FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid WHERE i.inhparent = '{table}'::regclass"
        ),
        &[],
    )? {
        out.insert(get::string(&row, 1)?, get::bool(&row, 2)?);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn make(
    c: &mut Conn,
    table: &str,
    name: &str,
    constraint: &str,
    from: &str,
    to: &str,
    with: &str,
    range: &str,
    made: &mut Vec<String>,
    log: &dyn Fn(&str),
) {
    match c.update(
        &format!("CREATE TABLE IF NOT EXISTS {name} PARTITION OF {table}{constraint} FOR VALUES FROM ({from}) TO ({to}){with}"),
        &[],
    ) {
        Ok(_) => made.push(name.to_string()),
        Err(e) if e.state.as_deref() == Some("23514") => log(&format!(
            "ALERT partitions: {name} not made: {table}_default holds rows of its range, {range}, which stay there; {table}'s rows of that range go there until they are moved out: {}",
            e.message
        )),
        Err(e) => log(&format!("partitions: {name} not made, trying again at the next pass: {}", e.message)),
    }
}

fn run(c: &mut Conn, sql: &str, failure: &str, log: &dyn Fn(&str)) -> bool {
    match c.update(sql, &[]) {
        Ok(_) => true,
        Err(e) => {
            log(&format!("partitions: {failure}, trying again at the next pass: {}", e.message));
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_is_java_time_s() {
        assert_eq!(day_name(0), "game_log_chunks_19700101");
        assert_eq!(day_name(20_446), "game_log_chunks_20251224");
        assert_eq!(day_of("game_log_chunks_20251224"), Some(20_446));
        assert_eq!(day_of("game_log_chunks_20250230"), day_of("game_log_chunks_20250228"));
        assert_eq!(day_of("game_log_chunks_20240231"), day_of("game_log_chunks_20240229"));
        assert_eq!(day_of("game_log_chunks_20250431"), day_of("game_log_chunks_20250430"));
        assert_eq!(day_of("game_log_chunks_20250232"), None);
        assert_eq!(day_of("game_log_chunks_20250100"), None);
        assert_eq!(day_of("game_log_chunks_20251301"), None);
        assert_eq!(day_of("game_log_chunks_00000101"), None);
        assert_eq!(day_of("game_log_chunks_00010101"), Some(-719_162));
        assert_eq!(month_of("handovers", "handovers_000001"), None);
        assert_eq!(month_of("handovers", "handovers_202613"), None);
        assert_eq!(Month::of_ms(1_767_225_600_000).shown(), "2026-01");
        assert_eq!(Month { year: 2026, month: 12 }.plus(1).first_shown(), "2027-01-01");
        assert_eq!(month_of("handovers", "handovers_202612"), Some(Month { year: 2026, month: 12 }));
        assert_eq!(month_of("handovers", "handovers_default"), None);
    }
}
