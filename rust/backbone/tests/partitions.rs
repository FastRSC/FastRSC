//! The partitions' upkeep (docs/schema.md §2.2, §2.4): `PartitionsTest`'s cases (backbone/src/test/java/fastrsc/
//! backbone/PartitionsTest.java), each with its expectations, on the Rust upkeep.

mod common;
mod fixtures;

use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment_config::{self, ConfigError};
use fastrsc_backbone::partitions::{self, DAY, LOCK, Pass};
use fastrsc_backbone::sql::get;
use fastrsc_backbone::store::{PgCharacterStore, RealmDefaults};
use fastrsc_java::properties::Properties;
use fastrsc_server::persist::character_store::CharacterStore;
use fastrsc_server::persist::game_log_row::{GameLogRow, Table, Value};
use fixtures::Fresh;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A day of game time, 2026-11-18 (UTC), as the game clock's seconds count days.
const D: i64 = 20_775;
const NOON: i64 = DAY / 2;

struct T {
    fresh: Fresh,
    db: Database,
    lines: Arc<Mutex<Vec<String>>>,
    _pg: Arc<common::Postgres>,
}

impl Drop for T {
    fn drop(&mut self) {
        self.db.close();
    }
}

fn up() -> Option<T> {
    let pg = fixtures::server()?;
    let fresh = fixtures::fresh(&pg);
    let db = fresh.open("partitions test");
    assert_eq!(partitions::day_name(D), "game_log_chunks_20261118");
    Some(T { fresh, db, lines: Arc::new(Mutex::new(Vec::new())), _pg: pg })
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

impl T {
    fn log(&self) -> impl Fn(&str) + use<> {
        let lines = self.lines.clone();
        move |line: &str| lines.lock().expect("the lines").push(line.to_string())
    }

    fn lines(&self) -> Vec<String> {
        self.lines.lock().expect("the lines").clone()
    }

    fn pass(&self, day: i64, retention: Option<i32>) -> Pass {
        partitions::upkeep(&self.db, Some(day * DAY + NOON), retention, None, &self.log()).expect("a pass")
    }

    fn exec(&self, sql: &str) {
        self.fresh.exec(sql);
    }

    fn one(&self, sql: &str) -> i64 {
        self.fresh.one(sql)
    }

    fn insert(&self, at: i64) {
        self.exec(&format!(
            "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) VALUES ({at}, {at}, 1, 'chat', ARRAY[{at}], ARRAY[1], ARRAY['x'])"
        ));
    }

    /// A chunk of `world`'s lines `from` to `to` of `kind`: line g at `base + g`, by actor g, "m" g.
    fn chunk(&self, world: i32, kind: &str, base: i64, from: i32, to: i32) {
        self.exec(&format!(
            "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) SELECT min({base} + g), max({base} + g), {world}, '{kind}', array_agg({base} + g ORDER BY g), array_agg(g::bigint ORDER BY g), array_agg('m' || g ORDER BY g) FROM generate_series({from}, {to}) g"
        ));
    }

    /// `table`'s indexes as `am name`, the table's name taken off the front, in name order.
    fn indexes(&self, table: &str) -> Option<String> {
        self.text(&format!(
            "SELECT string_agg(am.amname || ' ' || substr(i.relname, length('game_log_chunks') + 1), ',' ORDER BY i.relname) FROM pg_index x JOIN pg_class i ON i.oid = x.indexrelid JOIN pg_am am ON am.oid = i.relam WHERE x.indrelid = '{table}'::regclass"
        ))
    }

    /// This month's and next month's names by the database's clock, as the upkeep names them.
    fn months(&self) -> Vec<String> {
        vec![
            self.text("SELECT to_char(now() AT TIME ZONE 'UTC', 'YYYYMM')").expect("this month"),
            self.text("SELECT to_char(date_trunc('month', now() AT TIME ZONE 'UTC') + interval '1 month', 'YYYYMM')")
                .expect("next month"),
        ]
    }

    fn partitions(&self, table: &str) -> Vec<String> {
        let mut c = self.db.connection().expect("a connection");
        let rows = c
            .query(
                &format!(
                    "SELECT c.relname FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid WHERE i.inhparent = '{table}'::regclass ORDER BY c.relname"
                ),
                &[],
            )
            .expect("the partitions");
        c.rollback().expect("rolled back");
        rows.iter().map(|r| get::string(r, 1).expect("a name")).collect()
    }

    /// `sql`'s plan, the statements before its last run first in the same transaction.
    fn plan(&self, sql: &str) -> String {
        let mut c = self.db.connection().expect("a connection");
        let statements: Vec<&str> = sql.split("; ").collect();
        for s in &statements[..statements.len() - 1] {
            c.update(s, &[]).expect("a statement before the plan");
        }
        let rows = c.query(&format!("EXPLAIN (COSTS OFF) {}", statements[statements.len() - 1]), &[]).expect("a plan");
        c.rollback().expect("rolled back");
        rows.iter().map(|r| get::string(r, 1).expect("a line") + "\n").collect()
    }

    fn longs(&self, sql: &str) -> Vec<i64> {
        let mut c = self.db.connection().expect("a connection");
        let rows = c.query(sql, &[]).expect("the rows");
        c.rollback().expect("rolled back");
        rows.iter().map(|r| get::long(r, 1).expect("a number")).collect()
    }

    fn text(&self, sql: &str) -> Option<String> {
        self.db
            .idempotent(|c| Ok(c.query(sql, &[])?.first().map(|r| get::opt_string(r, 1)).transpose()?.flatten()))
            .expect("the text")
    }
}

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

#[test]
fn today_and_tomorrow_are_made_ahead_and_a_closed_day_is_indexed() {
    let Some(t) = up() else { return };
    let months = t.months();
    let first = t.pass(D - 1, None);
    assert!(first.ran);
    let mut made = Vec::new();
    for table in ["staff_actions", "handovers"] {
        made.push(format!("{table}_{}", months[0]));
        made.push(format!("{table}_{}", months[1]));
    }
    // The login history's months are the wall clock's, the day's: 2026-11 and the month after, but for those the
    // migration made, the database's this month and next.
    for table in ["game_session_log", "login_refusals"] {
        for m in ["202611", "202612"] {
            if !months.contains(&m.to_string()) {
                made.push(format!("{table}_{m}"));
            }
        }
    }
    made.push("game_log_chunks_20261117".to_string());
    made.push("game_log_chunks_20261118".to_string());
    assert_eq!(first.made, made);
    assert_eq!(
        first.indexed,
        strings(&[
            "game_log_chunks_20261117_open_actor",
            "game_log_chunks_20261117_open_target",
            "game_log_chunks_20261118_open_actor",
            "game_log_chunks_20261118_open_target"
        ]),
        "the open days' GINs, made with them"
    );
    t.insert(D * DAY - 1);
    t.insert(D * DAY);

    let second = t.pass(D, None);
    assert_eq!(second.made, strings(&["game_log_chunks_20261119"]));
    assert_eq!(
        second.indexed,
        strings(&[
            "game_log_chunks_20261119_open_actor",
            "game_log_chunks_20261119_open_target",
            "game_log_chunks_20261117_actor",
            "game_log_chunks_20261117_target"
        ]),
        "tomorrow's open GINs; yesterday, closed, gets its own"
    );
    assert_eq!(second.dropped, Vec::<String>::new());
    assert_eq!(
        t.text("SELECT indexdef FROM pg_indexes WHERE indexname = 'game_log_chunks_20261117_actor'"),
        some("CREATE INDEX game_log_chunks_20261117_actor ON public.game_log_chunks_20261117 USING gin (actor)")
    );
    assert_eq!(
        t.text("SELECT indexdef FROM pg_indexes WHERE indexname = 'game_log_chunks_20261117_target'"),
        some("CREATE INDEX game_log_chunks_20261117_target ON public.game_log_chunks_20261117 USING gin (target)")
    );
    assert_eq!(
        t.indexes("game_log_chunks_20261117"),
        some("gin _20261117_actor,brin _20261117_from_ws_to_ws_idx,gin _20261117_target"),
        "the closed day's open GINs are gone"
    );
    for today in ["game_log_chunks_20261118", "game_log_chunks_20261119"] {
        let day = &today["game_log_chunks".len()..];
        assert_eq!(
            t.indexes(today),
            Some(format!("brin {day}_from_ws_to_ws_idx,gin {day}_open_actor,gin {day}_open_target")),
            "{today}"
        );
        assert_eq!(
            t.text(&format!("SELECT indexdef FROM pg_indexes WHERE indexname = '{today}_open_actor'")),
            Some(format!("CREATE INDEX {today}_open_actor ON public.{today} USING gin (actor)")),
            "fastupdate, the default"
        );
        assert_eq!(
            t.text(&format!("SELECT reloptions::text FROM pg_class WHERE relname = '{today}'")),
            some("{toast_tuple_target=128}")
        );
    }
    assert_eq!(
        t.text(&format!("SELECT tableoid::regclass::text FROM game_log_chunks WHERE from_ws = {}", D * DAY - 1)),
        some("game_log_chunks_20261117")
    );
    assert_eq!(
        t.text(&format!("SELECT tableoid::regclass::text FROM game_log_chunks WHERE from_ws = {}", D * DAY)),
        some("game_log_chunks_20261118")
    );

    t.exec("INSERT INTO staff_actions (world, action, detail) VALUES (1, 'test', '{}')");
    t.exec(
        "INSERT INTO handovers (at, realm, world, save_pass, pairing, giver, taker, item_id, noted, amount, cause) VALUES (now(), 1, 1, 1, 0, 1, 2, 10, false, 5, 'trade')",
    );
    assert_eq!(
        t.text("SELECT tableoid::regclass::text FROM staff_actions"),
        Some(format!("staff_actions_{}", months[0]))
    );
    assert_eq!(t.text("SELECT tableoid::regclass::text FROM handovers"), Some(format!("handovers_{}", months[0])));

    let third = t.pass(D, None);
    assert_eq!(
        [third.made, third.indexed, third.dropped],
        [Vec::<String>::new(), Vec::new(), Vec::new()],
        "a pass with nothing to do does nothing"
    );
    assert_eq!(t.lines(), Vec::<String>::new());
}

#[test]
fn a_retention_drops_the_days_past_it_and_keeps_the_rest() {
    let Some(t) = up() else { return };
    for d in D..=D + 5 {
        assert!(t.pass(d, None).ran);
    }
    for d in D..=D + 6 {
        t.insert(d * DAY + NOON);
    }
    t.exec("INSERT INTO staff_actions (world, action, detail) VALUES (1, 'test', '{}')");
    t.exec(&format!(
        "INSERT INTO abuse_reports (at_ws, world, reporter_name, reported_name, reason) VALUES ({}, 1, 'a', 'b', 4)",
        D * DAY
    ));
    assert_eq!(t.pass(D + 5, None).dropped, Vec::<String>::new(), "unset, the retention keeps every day");
    assert_eq!(t.one("SELECT count(*) FROM game_log"), 7);

    let p = t.pass(D + 5, Some(2));
    assert_eq!(
        p.dropped,
        strings(&["game_log_chunks_20261118", "game_log_chunks_20261119", "game_log_chunks_20261120"]),
        "a day is dropped once its every line is two days old"
    );
    assert_eq!(
        t.partitions("game_log_chunks"),
        strings(&[
            "game_log_chunks_20261121",
            "game_log_chunks_20261122",
            "game_log_chunks_20261123",
            "game_log_chunks_20261124",
            "game_log_chunks_default"
        ])
    );
    assert_eq!(
        t.longs("SELECT at_ws FROM game_log ORDER BY at_ws"),
        vec![(D + 3) * DAY + NOON, (D + 4) * DAY + NOON, (D + 5) * DAY + NOON, (D + 6) * DAY + NOON]
    );
    assert_eq!(t.one("SELECT count(*) FROM staff_actions"), 1, "staff rows are kept whatever the retention");
    assert_eq!(t.one("SELECT count(*) FROM abuse_reports"), 1, "abuse reports likewise");
    assert_eq!(t.one("SELECT count(*) FROM game_log_chunks_default"), 0);
    assert_eq!(t.lines(), Vec::<String>::new());
}

/// The retention a deployment keeps unset, a year: a day of game_log is dropped whole once its every line is that
/// old, and the day after it is kept.
#[test]
fn the_default_retention_drops_a_day_once_it_is_a_year_old() {
    let Some(t) = up() else { return };
    let year = Some(deployment_config::RETENTION_DAYS);
    assert!(t.pass(D, year).ran);
    t.insert(D * DAY + NOON);
    t.insert((D + 1) * DAY + NOON);
    let later = D + i64::from(deployment_config::RETENTION_DAYS);
    assert_eq!(t.pass(later, year).dropped, Vec::<String>::new(), "the day is not yet a year old to its end");
    assert_eq!(t.pass(later + 1, year).dropped, strings(&["game_log_chunks_20261118"]));
    assert_eq!(t.longs("SELECT at_ws FROM game_log ORDER BY at_ws"), vec![(D + 1) * DAY + NOON]);
    assert_eq!(t.lines(), Vec::<String>::new());
}

/// The first day of `year`-`month`, as days since the epoch.
fn first_day(year: i64, month: i64) -> i64 {
    let (y, m) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `login_history_retention_days`: a month of the login history is dropped once its every row is that old.
#[test]
fn a_login_history_retention_drops_the_months_past_it() {
    let Some(t) = up() else { return };
    assert_eq!(first_day(2026, 11) + 17, D);
    for table in ["game_session_log", "login_refusals"] {
        for (y, m) in [(2026, 1), (2026, 5)] {
            t.exec(&format!(
                "CREATE TABLE {table}_{y}{m:02} PARTITION OF {table} FOR VALUES FROM ({}) TO ({})",
                first_day(y, m) * DAY * 1000,
                first_day(y, m + 1) * DAY * 1000
            ));
        }
    }
    let log = t.log();
    let unset = partitions::upkeep(&t.db, Some(D * DAY + NOON), None, None, &log).expect("a pass");
    assert_eq!(
        unset.dropped.iter().filter(|n| n.starts_with("login_")).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "unset, every month is kept"
    );
    t.exec("INSERT INTO staff_actions (world, action, detail) VALUES (1, 'test', '{}')");

    let p = partitions::upkeep(&t.db, Some(D * DAY + NOON), None, Some(200), &log).expect("a pass");
    let mut dropped = p.dropped.clone();
    dropped.sort();
    assert_eq!(
        dropped,
        strings(&["game_session_log_202601", "login_refusals_202601"]),
        "January's every row is more than 200 days old; May's last day is not"
    );
    assert!(t.partitions("game_session_log").contains(&"game_session_log_202605".to_string()));
    assert!(t.partitions("login_refusals").contains(&"login_refusals_202605".to_string()));
    assert_eq!(t.one("SELECT count(*) FROM staff_actions"), 1, "staff rows are kept whatever the retention");
    assert_eq!(t.lines(), Vec::<String>::new());
}

/// `Fixtures.defaults()`.
fn defaults() -> RealmDefaults {
    let level = (0..18).map(|i| if i == 3 { 10 } else { 1 }).collect();
    let xp = (0..18).map(|i| if i == 3 { 4000 } else { 0 }).collect();
    RealmDefaults { x: 216, y: 451, level, xp }
}

fn chat(at: i64, message: &str) -> GameLogRow {
    GameLogRow::of(Table::ChatLogs, at, 0, 0, vec![Value::Text("Alice".to_string()), Value::Text(message.to_string())])
        .expect("a chat line")
}

/// A row no day's partition covers lands in the default and is written; that day's partition is then an ALERT.
#[test]
fn a_row_before_any_day_partition_lands_in_the_default_and_is_not_refused() {
    let Some(t) = up() else { return };
    let deployment = fixtures::pg(t.fresh.open("partitions store"), Mode::Stepped);
    let node = deployment.register(3, "Three", fixtures::RADIUM, false).expect("three");
    let store = PgCharacterStore::new(node.clone(), Some(defaults()), 1).expect("the store");
    let logs = store.game_logs().expect("the store's game logs");
    logs.write(&[chat(D * DAY + NOON, "early")]).expect("written");
    assert_eq!(t.one("SELECT count(*) FROM game_log_chunks_default WHERE message = '{early}'"), 1);

    let p = t.pass(D, None);
    assert!(
        p.made.contains(&"game_log_chunks_20261119".to_string())
            && !p.made.contains(&"game_log_chunks_20261118".to_string()),
        "{:?}",
        p.made
    );
    assert!(p.made.iter().any(|n| n.starts_with("staff_actions_")), "the pass goes on past the refusal");
    let lines = t.lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with(&format!(
            "ALERT partitions: game_log_chunks_20261118 not made: game_log_chunks_default holds rows of its range, wall seconds {} to {}",
            D * DAY,
            (D + 1) * DAY
        )),
        "{}",
        lines[0]
    );

    logs.write(&[chat(D * DAY + NOON + 1, "later"), chat((D + 1) * DAY, "tomorrow")]).expect("written");
    assert_eq!(
        t.one("SELECT sum(cardinality(at_ws)) FROM game_log_chunks_default"),
        2,
        "today's lines still go to the default"
    );
    assert_eq!(
        t.text("SELECT tableoid::regclass::text FROM game_log_chunks WHERE message = '{tomorrow}'"),
        some("game_log_chunks_20261119"),
        "a batch across midnight is a chunk each side"
    );
    store.close();
    node.close();
    deployment.close();
}

#[test]
fn one_world_passes_at_a_time() {
    let Some(t) = up() else { return };
    {
        let mut c = t.db.dedicated("another world").expect("a connection");
        c.query(&format!("SELECT pg_advisory_lock({LOCK})"), &[]).expect("the lock");
        let held = t.pass(D, None);
        assert!(!held.ran, "another world's pass holds the lock");
        assert_eq!(t.partitions("game_log_chunks"), strings(&["game_log_chunks_default"]));
    }
    assert!(t.pass(D, None).ran);
    assert_eq!(
        t.partitions("game_log_chunks"),
        strings(&["game_log_chunks_20261118", "game_log_chunks_20261119", "game_log_chunks_default"])
    );
    let mut c = t.db.dedicated("the next world").expect("a connection");
    let rows = c.query(&format!("SELECT pg_try_advisory_lock({LOCK})"), &[]).expect("the lock");
    assert!(
        get::bool(&rows[0], 1).expect("a boolean"),
        "a pass that has returned holds the lock no longer, its session's end not waited for"
    );
}

/// A live heartbeat passes once the world's game clock is given: today's and tomorrow's partitions are made.
#[test]
fn a_live_heartbeat_keeps_the_partitions() {
    let Some(t) = up() else { return };
    let deployment = fixtures::pg(t.fresh.open("partitions beat"), Mode::Stepped);
    let node = deployment.register(3, "Three", fixtures::RADIUM, false).expect("three");
    let log = t.log();
    node.set_log(Arc::new(move |line| log(line)));
    node.start_heartbeat(Duration::from_millis(100));
    node.wall_clock(Arc::new(|| (D * DAY + NOON) * 1000));
    let until = Instant::now() + Duration::from_secs(20);
    while t.partitions("game_log_chunks").len() < 3 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        t.partitions("game_log_chunks"),
        strings(&["game_log_chunks_20261118", "game_log_chunks_20261119", "game_log_chunks_default"])
    );
    node.close();
    deployment.close();
}

/// A closed day's lines are packed again a world and kind at a time, in their order, into chunks of up to a thousand,
/// before its GIN is made; a day with its index is left alone.
#[test]
fn a_closed_day_is_packed_again_into_runs_of_a_thousand() {
    let Some(t) = up() else { return };
    t.pass(D - 1, None);
    let base = (D - 1) * DAY + 10;
    t.chunk(1, "chat", base, 1, 600);
    t.chunk(2, "chat", base, 1, 2);
    t.chunk(1, "chat", base, 601, 1500);
    t.chunk(1, "generic", base, 1, 1);
    assert_eq!(t.pass(D - 1, None).indexed, Vec::<String>::new(), "the open day is left as written");

    let p = t.pass(D, None);
    assert_eq!(
        p.indexed,
        strings(&[
            "game_log_chunks_20261119_open_actor",
            "game_log_chunks_20261119_open_target",
            "game_log_chunks_20261117_actor",
            "game_log_chunks_20261117_target"
        ])
    );
    assert_eq!(
        t.text(
            "SELECT string_agg(concat_ws(' ', world, kind, cardinality(at_ws), from_ws, to_ws), ', ' ORDER BY id) FROM game_log_chunks_20261117"
        ),
        Some(format!(
            "1 chat 1000 {} {}, 1 chat 500 {} {}, 1 generic 1 {} {}, 2 chat 2 {} {}",
            base + 1,
            base + 1000,
            base + 1001,
            base + 1500,
            base + 1,
            base + 1,
            base + 1,
            base + 2
        ))
    );
    assert_eq!(
        t.one(&format!(
            "SELECT count(*) FROM (SELECT at_ws, actor, message, row_number() OVER (ORDER BY chunk, line) AS r FROM game_log WHERE world = 1 AND kind = 'chat') x WHERE at_ws = {base} + r AND actor = r AND message = 'm' || r"
        )),
        1500,
        "every line kept, in its order"
    );
    assert_eq!(t.one("SELECT count(*) FROM game_log_chunks_20261117 WHERE kind = 'generic' AND target IS NULL"), 1);
    let ids = t.text("SELECT string_agg(id::text, ',' ORDER BY id) FROM game_log_chunks_20261117");

    assert_eq!(t.pass(D, None).indexed, Vec::<String>::new());
    assert_eq!(
        t.text("SELECT string_agg(id::text, ',' ORDER BY id) FROM game_log_chunks_20261117"),
        ids,
        "a packed day is left alone"
    );
    assert_eq!(t.lines(), Vec::<String>::new());
}

/// `game_log_between` reads only the days of its time, the default aside, and of them the chunks the BRIN finds;
/// `game_log_by_actor` reads a closed day by its GIN. Their lines come in their order.
#[test]
fn a_bounded_read_reads_only_its_days_and_chunks() {
    let Some(t) = up() else { return };
    t.pass(D - 1, None);
    t.pass(D + 1, None);
    t.exec(&format!(
        "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) VALUES ({}, {}, 1, 'chat', ARRAY[{}, {}], ARRAY[7, NULL], ARRAY['b', 'a']), ({}, {}, 1, 'generic', ARRAY[{}], NULL, ARRAY['c'])",
        D * DAY + 10,
        D * DAY + 12,
        D * DAY + 12,
        D * DAY + 10,
        D * DAY + 20,
        D * DAY + 20,
        D * DAY + 20
    ));
    let a = D * DAY;
    let b = (D + 1) * DAY - 1;
    let plan = t.plan(&format!("SELECT * FROM game_log_between({a}, {b})"));
    assert!(plan.contains("game_log_chunks_20261118") && plan.contains("game_log_chunks_default"), "{plan}");
    assert!(
        !(plan.contains("game_log_chunks_20261117")
            || plan.contains("game_log_chunks_20261119")
            || plan.contains("game_log_chunks_20261120")),
        "{plan}"
    );
    assert_eq!(
        t.longs(&format!("SELECT at_ws FROM game_log_between({a}, {b}) ORDER BY chunk, line")),
        vec![a + 12, a + 10, a + 20]
    );
    assert_eq!(
        t.longs(&format!("SELECT at_ws FROM game_log_between({}, {})", a + 11, a + 13)),
        vec![a + 12],
        "from the first second up to the last"
    );

    let by_actor = t
        .plan(&format!("SET LOCAL enable_seqscan = off; SELECT * FROM game_log_by_actor(7) WHERE chunk_from_ws < {b}"));
    assert!(
        by_actor.contains("game_log_chunks_20261118_actor") && !by_actor.contains("game_log_chunks_20261119"),
        "{by_actor}"
    );
    assert_eq!(t.longs("SELECT at_ws FROM game_log_by_actor(7)"), vec![a + 12]);
    assert_eq!(t.lines(), Vec::<String>::new());
}

/// A day made before the open days had GINs is given them by the next pass, and a day closed before closed days had
/// a GIN on targets is given that one, neither packed again.
#[test]
fn days_made_before_the_targets_gin_are_given_it() {
    let Some(t) = up() else { return };
    t.pass(D, None);
    t.exec("DROP INDEX game_log_chunks_20261118_open_actor, game_log_chunks_20261118_open_target");
    t.insert(D * DAY + 5);
    assert_eq!(
        t.pass(D, None).indexed,
        strings(&["game_log_chunks_20261118_open_actor", "game_log_chunks_20261118_open_target"])
    );
    t.pass(D + 1, None);
    t.exec("DROP INDEX game_log_chunks_20261118_target");
    let ids = t.text("SELECT string_agg(id::text, ',' ORDER BY id) FROM game_log_chunks_20261118");
    assert_eq!(t.pass(D + 1, None).indexed, strings(&["game_log_chunks_20261118_target"]));
    assert_eq!(
        t.text("SELECT string_agg(id::text, ',' ORDER BY id) FROM game_log_chunks_20261118"),
        ids,
        "not packed again"
    );
    assert_eq!(t.lines(), Vec::<String>::new());
}

/// A character's lines by target and by either party, today's by the open day's GINs and a closed day's by its own:
/// `game_log_by_target`, `game_log_by_party` and `game_log_by_actor`.
#[test]
fn reads_by_actor_target_and_party_use_each_days_gins() {
    let Some(t) = up() else { return };
    t.pass(D, None);
    let at = D * DAY + 100;
    t.exec(&format!(
        "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, target, message) VALUES ({at}, {}, 1, 'private', ARRAY[{at}, {}, {}], ARRAY[7, 8, 9], ARRAY[8, 7, NULL], ARRAY['to 8', 'to 7', 'alone']), ({}, {}, 1, 'trade', ARRAY[{}], ARRAY[9], ARRAY[7], NULL)",
        at + 2,
        at + 1,
        at + 2,
        at + 3,
        at + 3,
        at + 3
    ));
    for day in ["open", "closed"] {
        if day == "closed" {
            t.pass(D + 1, None);
        }
        let index = if day == "open" { "game_log_chunks_20261118_open_" } else { "game_log_chunks_20261118_" };
        let by_target = t.plan("SET LOCAL enable_seqscan = off; SELECT * FROM game_log_by_target(7)");
        assert!(by_target.contains(&format!("{index}target")), "{by_target}");
        let by_party = t.plan("SET LOCAL enable_seqscan = off; SELECT * FROM game_log_by_party(7)");
        assert!(
            by_party.contains(&format!("{index}target")) && by_party.contains(&format!("{index}actor")),
            "{by_party}"
        );
        assert!(
            t.plan("SET LOCAL enable_seqscan = off; SELECT * FROM game_log_by_actor(7)")
                .contains(&format!("{index}actor")),
            "{day}"
        );
        assert_eq!(t.longs("SELECT at_ws FROM game_log_by_target(7) ORDER BY at_ws"), vec![at + 1, at + 3], "{day}");
        assert_eq!(t.longs("SELECT at_ws FROM game_log_by_party(7) ORDER BY at_ws"), vec![at, at + 1, at + 3], "{day}");
        assert_eq!(t.longs("SELECT at_ws FROM game_log_by_actor(7) ORDER BY at_ws"), vec![at], "{day}");
        assert_eq!(t.longs("SELECT at_ws FROM game_log_by_party(10)"), Vec::<i64>::new(), "{day}");
    }
    assert_eq!(t.lines(), Vec::<String>::new());
}

/// `game_log_retention_days` and `login_history_retention_days`: unset keep 365 days; a day at least.
#[test]
fn the_retentions_keep_a_year_by_default_and_a_day_at_least() {
    let mut p = Properties::new();
    for (k, v) in [
        ("database.url", "jdbc:postgresql://localhost/x"),
        ("database.user", "x"),
        ("realms", "radium"),
        ("world.1.name", "One"),
        ("world.1.realm", "radium"),
        ("world.1.data_root", "/srv"),
        ("world.1.conf", "a.conf"),
    ] {
        p.put(k.to_string(), v.to_string());
    }
    let base = Path::new("/");
    let of = |p: &Properties| deployment_config::of(p, base);
    assert_eq!(of(&p).expect("a config").game_log_retention_days, Some(365));
    p.put("game_log_retention_days".to_string(), " 90 ".to_string());
    assert_eq!(of(&p).expect("a config").game_log_retention_days, Some(90));
    p.put("game_log_retention_days".to_string(), "0".to_string());
    match of(&p) {
        Err(ConfigError::Invalid(message)) => {
            assert_eq!(message, "game_log_retention_days is at least 1, not 0; unset keeps 365 days")
        }
        other => panic!("refused as an IllegalArgumentException: {other:?}"),
    }
    p.put("game_log_retention_days".to_string(), "90".to_string());
    assert_eq!(of(&p).expect("a config").login_history_retention_days, Some(365));
    p.put("login_history_retention_days".to_string(), "30".to_string());
    assert_eq!(of(&p).expect("a config").login_history_retention_days, Some(30));
}
