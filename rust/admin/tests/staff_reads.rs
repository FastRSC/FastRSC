//! `StaffReadsTest`: the staff reads: every read refused below its capability for every group, one staff row a call
//! whatever its outcome, addresses and private messages absent on every read path below the groups the rules give them
//! to, the log searched a day at a time newest first with a cursor, a cancel and a timeout, and a report's evidence.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod users_kit;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

use fastrsc_admin::accounts::{Accounts, Clock, Error, MapPolicy, MapSession, Refusal};
use fastrsc_admin::json::{self, Value};
use fastrsc_admin::log_query::LogQuery;
use fastrsc_admin::login_history_reads::{self, Filter, Range};
use fastrsc_admin::staff_actor::{StaffActor, test_actors};
use fastrsc_admin::staff_reads::{
    self, ACTION, Former, ListedCharacter, LogLine, LogResult, LogSink, MAX_ACTIONS, Match, Online, Page, Skill, Slot,
    StaffReads, StaffRow, TradeItem,
};
use fastrsc_admin::staff_rule_rows;
use fastrsc_admin::staff_view::StaffView;
use fastrsc_admin::users::{Proved, RankChange, STEP_UP_MS};
use fastrsc_backbone::partitions;
use fastrsc_backbone::sql::{P, get};
use fastrsc_backbone::world_node::Node;
use fastrsc_server::staff::staff_rules::{self, Capability, StaffRules};
use users_kit::{KIMCHI, Kit, RADIUM, run};

/// `LocalDate.of(2026, 11, 18).toEpochDay()`.
const D: i64 = 20_775;
const DAY: i64 = 86_400;
/// Noon of day D, the report's time.
const T: i64 = D * DAY + DAY / 2;
const PEER: &str = "192.168.7.9";
const GROUPS: [i32; 9] = [0, 1, 2, 3, 5, 7, 8, 9, 10];

fn everyone() -> MapPolicy {
    MapPolicy::of(true)
}

fn clock_at(ms: i64) -> Clock {
    Arc::new(move || ms)
}

/// The test's deployment, accounts, reads and world, with `up`'s accounts, characters, log lines, report, ban and
/// staff row.
struct Fx<'k> {
    k: &'k Kit,
    accounts: Arc<Accounts>,
    reads: StaffReads,
    world: Option<Node>,
    victim: i64,
    other: i64,
    report: i64,
    tokens: RefCell<HashMap<String, Option<String>>>,
}

fn test(name: &str, body: impl FnOnce(&Fx)) {
    run(name, clock_at((T + 3600) * 1000), |k| {
        let fx = Fx::up(k);
        body(&fx);
        fx.down();
    });
}

impl<'k> Fx<'k> {
    fn up(k: &'k Kit) -> Fx<'k> {
        let accounts = k.accounts.clone();
        let reads = StaffReads::new(
            k.deployment.clone(),
            Arc::downgrade(&accounts),
            k.deployment.db().clone(),
            Duration::from_secs(30),
            clock_at((T + 3600) * 1000),
        );
        let world = k.deployment.register(3, "Three", RADIUM, false).expect("world 3");
        let mut fx =
            Fx { k, accounts, reads, world: Some(world), victim: 0, other: 0, report: 0, tokens: RefCell::default() };
        fx.accounts.create("Victim", "hunter22", "10.1.1.1").expect("Victim");
        fx.accounts.create("Other", "hunter22", "10.2.2.2").expect("Other");
        fx.victim = fx.character("Victim", RADIUM, "10.9.9.9");
        fx.character("Victim", KIMCHI, "10.9.9.8");
        fx.other = fx.character("Other", RADIUM, "10.8.8.8");
        k.exec(
            "INSERT INTO game_sessions (account_id, realm, world, instance) SELECT a.id, w.realm, 3, w.instance FROM accounts a, \
             worlds w WHERE a.username = 'Victim' AND w.number = 3 ON CONFLICT (account_id, realm) DO UPDATE SET world = excluded.world, \
             instance = excluded.instance",
        );
        for d in D - 2..=D {
            partitions::upkeep(k.deployment.db(), Some(d * DAY + 60), None, None, &|_| {}).expect("the upkeep");
        }
        let (victim, other) = (fx.victim, fx.other);
        // Day D: chat, a private message, a global chat line, a trade with IPs; the two days before, a line each.
        fx.line(T - 100, "chat", victim, None, Some("hello"), None);
        fx.line(T - 90, "private", victim, Some(other), Some("secret"), None);
        fx.line(T - 80, "private", victim, None, Some("to all"), Some("{\"receiver\": \"Global$\"}"));
        fx.line(
            T - 70,
            "trade",
            victim,
            Some(other),
            None,
            Some(
                "{\"player1_items\": \"10:5,546:2,\", \"player2_items\": \"\", \"player1_ip\": \"10.9.9.9\", \
                 \"player2_ip\": \"10.8.8.8\"}",
            ),
        );
        fx.line(T - 60, "generic", victim, None, Some("Victim dropped bones"), None);
        fx.line(T + 10, "chat", other, None, Some("reply"), None);
        fx.line(T + 900, "chat", other, None, Some("too late for the evidence"), None);
        fx.line(T - 2 * DAY, "chat", victim, None, Some("two days ago"), None);
        fx.line(T - DAY, "chat", victim, None, Some("yesterday"), None);
        fx.line(
            T - 3 * DAY / 2,
            "trade",
            other,
            Some(victim),
            None,
            Some(
                "{\"player1_items\": \"\", \"player2_items\": \"995:1000,\", \"player1_ip\": \"10.8.8.8\", \
                 \"player2_ip\": \"10.9.9.9\"}",
            ),
        );
        k.exec(&format!(
            "INSERT INTO abuse_reports (at_ws, world, reporter, reporter_name, reported, reported_name, reason, chatlog, reporter_x, \
             reporter_y, reported_x, reported_y) VALUES ({T}, 3, {other}, 'Other', {victim}, 'Victim', 4, '[12:00] Victim: hello', \
             120, 648, 121, 648)"
        ));
        fx.report = k.one("SELECT id FROM abuse_reports");
        fx.accounts.ban("Victim", 60, Some("operator")).expect("the ban");
        k.exec(
            "INSERT INTO staff_actions (world, account_id, issuer, action, detail) SELECT 3, id, 'Grp1', 'staff_log ipmute', \
             '{\"staff_ip\": \"10.7.7.7\", \"extra\": \"Grp1 muted IP 10.9.9.9 for 60 minutes\"}' FROM accounts WHERE username = 'Victim'",
        );
        fx
    }

    fn down(mut self) {
        if let Some(w) = self.world.take() {
            w.close();
        }
    }

    fn user_of(&self, account: &str) -> i64 {
        self.k.one(&format!("SELECT user_id FROM accounts WHERE username = '{account}'"))
    }

    fn handle_of(&self, account: &str) -> String {
        self.k.text(&format!(
            "SELECT u.handle FROM users u JOIN accounts a ON a.user_id = u.id WHERE a.username = '{account}'"
        ))
    }

    fn actor(&self, group: i32) -> StaffActor {
        let name = format!("Grp{group}");
        if self.k.one(&format!("SELECT count(*) FROM accounts WHERE username = '{name}'")) == 0 {
            self.accounts.create(&name, "hunter22", &format!("10.0.0.{}", group + 1)).expect("the account");
            if group != 10 {
                self.accounts.set_group(&name, &group.to_string(), group == 0).expect("the group");
            }
        }
        let s = sign_in(&self.accounts, &name, &everyone()).expect("the sign-in");
        self.tokens.borrow_mut().insert(s.id.clone(), s.token.clone());
        self.accounts.staff_actor(s.token.as_deref(), Some(PEER), &everyone()).expect("the actor")
    }

    fn token(&self, session: &str) -> Option<String> {
        self.tokens.borrow().get(session).cloned().flatten()
    }

    fn character(&self, account: &str, realm: &str, ip: &str) -> i64 {
        self.k.exec(&format!(
            "INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, \
             top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private, \
             block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id, \
             quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted, \
             inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style, \
             fatigue, x, y) SELECT a.id, r.id, {T}, '{ip}', 2, 8, 14, 0, 1, 2, true, \
             0, 0, 0, 0, false, false, false, '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{}}', '{{10}}', '{{5}}', \
             '{{f}}', '{{f}}', '{{7}}', '{{8}}', '{{397}}', 0, 0, 0, 0, 0, 0, 120, 648 FROM accounts a, realms r \
             WHERE a.username = '{account}' AND r.name = '{realm}'"
        ));
        let id = self.k.one(&format!(
            "SELECT ch.id FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm \
             WHERE a.username = '{account}' AND r.name = '{realm}'"
        ));
        self.k.exec(&format!(
            "INSERT INTO character_banks (character_id, item, amount, noted) VALUES ({id}, '{{995}}', '{{1234}}', '{{t}}')"
        ));
        id
    }

    fn line(&self, at: i64, kind: &str, actor: i64, target: Option<i64>, message: Option<&str>, detail: Option<&str>) {
        self.k.exec(&format!(
            "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, target, message, detail) VALUES ({at}, \
             {at}, 3, '{kind}', ARRAY[{at}], ARRAY[{actor}]::bigint[], {}, {}, {})",
            target.map_or("NULL".to_string(), |t| format!("ARRAY[{t}]::bigint[]")),
            message.map_or("NULL".to_string(), |m| format!("ARRAY['{m}']")),
            detail.map_or("NULL".to_string(), |d| format!("ARRAY['{d}'::jsonb]")),
        ));
    }

    fn read_rows(&self) -> i64 {
        self.k.one("SELECT count(*) FROM staff_actions WHERE action = 'staff_read'")
    }

    fn account_id(&self, name: &str) -> i64 {
        self.k.one(&format!("SELECT id FROM accounts WHERE username = '{name}'"))
    }

    fn last_read(&self) -> Value {
        json::read(&self.k.text(
            "SELECT jsonb_build_object('issuer', issuer, 'issuer_id', issuer_id, 'issuer_user_id', issuer_user_id, \
             'account_id', account_id, 'user_id', user_id, \
             'world', world, 'detail', detail)::text FROM staff_actions WHERE action = 'staff_read' ORDER BY id DESC LIMIT 1",
        ))
        .expect("a staff row")
    }

    fn lines(&self, a: &StaffActor, q: &LogQuery) -> Vec<LogLine> {
        let mut out = Vec::new();
        self.reads.logs(a, q, &mut sink(&mut out)).expect("the search");
        out
    }

    fn messages(&self, a: &StaffActor, q: &LogQuery) -> Vec<Option<String>> {
        self.lines(a, q).into_iter().map(|l| l.message).collect()
    }

    fn at_of(&self, a: &StaffActor, q: &LogQuery) -> Vec<i64> {
        self.lines(a, q).into_iter().map(|l| l.at_ws).collect()
    }

    fn texts(&self, sql: &str) -> Vec<String> {
        let rows = self.k.connect().query(sql, &[]).expect("the query");
        rows.iter().map(|r| get::string(r, 1).expect("a text")).collect()
    }
}

/// `SignIns.of`, its refusal returned: a website session of an account's user, its Discord login linked by the
/// operator first when the user has none.
fn sign_in(accounts: &Accounts, account: &str, policy: &MapPolicy) -> Result<MapSession, Error> {
    let users = accounts.users();
    let user = users.resolve(Some(&format!("account:{account}")))?.unwrap_or_else(|| panic!("no account {account}"));
    let found = users.user(user)?.logins.into_iter().find(|l| l.provider == "discord");
    let subject = match found {
        Some(l) => l.subject,
        None => {
            let subject = format!("account-{}", fastrsc_java::string::to_lower_case(account));
            users.link(None, user, Some("discord"), Some(&subject), false)?;
            subject
        }
    };
    let signed = users.sign_in_making(&Proved::of("discord", &subject, account, account, ""), false)?.expect("a user");
    accounts.user_login(signed.user, signed.login, Some(PEER), Some("test"), policy)
}

fn query(kinds: &[&str]) -> LogQuery {
    LogQuery::new(
        (D - 2) * DAY,
        (D + 1) * DAY,
        None,
        None,
        None,
        kinds.iter().map(|k| k.to_string()).collect(),
        BTreeSet::new(),
        None,
        None,
        None,
        100,
    )
    .expect("a query")
}

#[allow(clippy::too_many_arguments)]
fn log_query(
    from: i64,
    to: i64,
    actor: Option<&str>,
    target: Option<&str>,
    party: Option<&str>,
    realm: Option<&str>,
    text: Option<&str>,
    cursor: Option<&str>,
    limit: i32,
) -> LogQuery {
    LogQuery::new(
        from,
        to,
        actor.map(str::to_string),
        target.map(str::to_string),
        party.map(str::to_string),
        BTreeSet::new(),
        BTreeSet::new(),
        realm.map(str::to_string),
        text.map(str::to_string),
        cursor.map(str::to_string),
        limit,
    )
    .expect("a query")
}

fn with_limit(q: &LogQuery, limit: i32, cursor: Option<&str>) -> LogQuery {
    LogQuery::new(
        q.from_ws,
        q.to_ws,
        q.actor.clone(),
        q.target.clone(),
        q.party.clone(),
        q.kinds.clone(),
        q.worlds.clone(),
        q.realm.clone(),
        q.text.clone(),
        cursor.map(str::to_string),
        limit,
    )
    .expect("a query")
}

fn sink(into: &mut Vec<LogLine>) -> impl FnMut(LogLine) -> bool + '_ {
    move |line| {
        into.push(line);
        true
    }
}

fn kind_of<T: std::fmt::Debug>(r: Result<T, Error>) -> Refusal {
    match r {
        Err(Error::Refused(r)) => r.kind(),
        other => panic!("a refusal expected: {other:?}"),
    }
}

fn field<'v>(v: &'v Value, key: &str) -> &'v Value {
    v.get(key).unwrap_or_else(|| panic!("{key} in {}", json::write(v)))
}

fn long(v: &Value, key: &str) -> Option<i64> {
    field(v, key).as_long()
}

fn string(v: &Value, key: &str) -> Option<String> {
    field(v, key).as_str().map(str::to_string)
}

fn show(ip: &Option<String>) -> String {
    ip.clone().unwrap_or_else(|| "null".to_string())
}

/// Every read, by every group: refused below its capability under the default rules, one staff row a call either way.
#[test]
fn every_read_by_every_group() {
    test("staff reads test", |f| {
        let reads = &f.reads;
        let handle = f.handle_of("Victim");
        for g in GROUPS {
            let a = f.actor(g);
            type Call<'c> = Box<dyn Fn() -> Result<(), Error> + 'c>;
            let calls: Vec<(&str, Capability, Call)> = vec![
                (
                    "characters",
                    Capability::Search,
                    Box::new(|| reads.characters(&a, Some(RADIUM), None, false, None, None, None, 10).map(|_| ())),
                ),
                (
                    "user logins",
                    Capability::Search,
                    Box::new(|| reads.user_logins(&a, None, None, None, None, 10).map(|_| ())),
                ),
                ("account", Capability::Account, Box::new(|| reads.account(&a, Some("Victim")).map(|_| ()))),
                ("player", Capability::Account, Box::new(|| reads.player(&a, Some("Victim"), None).map(|_| ()))),
                (
                    "player activity",
                    Capability::History,
                    Box::new(|| reads.activity(&a, Some(&handle), None, None, None, 10).map(|_| ())),
                ),
                (
                    "player sessions",
                    Capability::Sessions,
                    Box::new(|| reads.user_sessions(&a, Some(&handle), None, None, None, 10).map(|_| ())),
                ),
                (
                    "character",
                    Capability::Character,
                    Box::new(|| reads.character(&a, Some("Victim"), Some(RADIUM)).map(|_| ())),
                ),
                (
                    "history",
                    Capability::History,
                    Box::new(|| reads.history(&a, Some("Victim"), None, None, None, 10).map(|_| ())),
                ),
                (
                    "actions",
                    Capability::AuditOwn,
                    Box::new(|| {
                        reads.actions(&a, None, None, None, false, None, None, None, None, None, 10).map(|_| ())
                    }),
                ),
                ("action kinds", Capability::AuditOwn, Box::new(|| reads.action_kinds(&a).map(|_| ()))),
                ("reports", Capability::Reports, Box::new(|| reads.reports(&a, None, 10).map(|_| ()))),
                ("report", Capability::Reports, Box::new(|| reads.report(&a, f.report).map(|_| ()))),
                (
                    "logs chat",
                    Capability::LogsChat,
                    Box::new(|| reads.logs(&a, &query(&["chat"]), &mut sink(&mut Vec::new())).map(|_| ())),
                ),
                (
                    "logs trade",
                    Capability::LogsPlay,
                    Box::new(|| reads.logs(&a, &query(&["trade"]), &mut sink(&mut Vec::new())).map(|_| ())),
                ),
                (
                    "logs private",
                    Capability::SeePrivate,
                    Box::new(|| reads.logs(&a, &query(&["private"]), &mut sink(&mut Vec::new())).map(|_| ())),
                ),
                (
                    "sessions",
                    Capability::Sessions,
                    Box::new(|| reads.sessions(&a, Some("Victim"), None, 10).map(|_| ())),
                ),
                (
                    "logins online",
                    Capability::Sessions,
                    Box::new(|| reads.online(&a, T * 1000, None, None, 10).map(|_| ())),
                ),
                (
                    "login refusals",
                    Capability::Sessions,
                    Box::new(|| reads.login_refusals(&a, None, None, None, None, None, 10).map(|_| ())),
                ),
                (
                    "logins by address",
                    Capability::SeePrivate,
                    Box::new(|| {
                        let filter =
                            Filter { ip: Some(Range::of("10.9.9.0/24").expect("a range")), ..Filter::default() };
                        reads.logins(&a, &filter, None, 10).map(|_| ())
                    }),
                ),
                (
                    "login addresses",
                    Capability::SeePrivate,
                    Box::new(|| reads.addresses_of(&a, "Victim", None, None, 10).map(|_| ())),
                ),
                (
                    "login accounts",
                    Capability::SeePrivate,
                    Box::new(|| {
                        reads.accounts_on(&a, &Range::of("10.9.9.9").expect("a range"), None, None, 10).map(|_| ())
                    }),
                ),
            ];
            for (name, needs, call) in calls {
                let may = StaffRules::default().allows(g, needs);
                let before = f.read_rows();
                let refused = match call() {
                    Ok(()) => None,
                    Err(Error::Refused(r)) => Some(r),
                    Err(e) => panic!("{name} by group {g}: {e:?}"),
                };
                assert_eq!(may, refused.is_none(), "{name} by group {g}: {refused:?}");
                if let Some(r) = refused {
                    assert_eq!(Refusal::Forbidden, r.kind(), "{name} by group {g}");
                }
                assert_eq!(before + 1, f.read_rows(), "{name} by group {g} leaves one staff row");
            }
        }
    });
}

/// The login history through the staff reads: addresses and devices for those who see addresses alone, each read
/// recorded.
#[test]
fn the_login_history_by_group() {
    test("staff reads test", |f| {
        f.k.exec(&format!(
            "INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, username, ip, net, port, \
             websocket, client_family, client_version, android, client_uid, reconnect, response, login_x) SELECT {}, 7, 1, 3, 1, \
             a.id, {}, 'Victim', '10.9.9.9', '10.9.9.9', 50001, false, 'custom', 10010, false, 99, false, 64, 120 \
             FROM accounts a WHERE a.username = 'Victim'",
            T * 1000,
            f.victim
        ));
        let m = f.actor(3);
        let seen = f.reads.sessions(&m, Some("Victim"), None, 10).expect("the sessions").items.remove(0);
        for field in login_history_reads::ADMIN_FIELDS {
            assert!(!seen.contains_key(field), "{field}: {}", json::write(&seen));
        }
        assert!(!json::write(&seen).contains("10.9.9.9"), "{}", json::write(&seen));
        let row = f.last_read();
        assert_eq!(Some(m.user_id()), long(&row, "issuer_user_id"));
        assert!(field(&row, "issuer_id").is_null());
        assert_eq!(Some(f.account_id("Victim")), long(&row, "account_id"));
        let detail = field(&row, "detail");
        assert_eq!(Some("logins".to_string()), string(detail, "op"));
        assert_eq!(Some(1), long(detail, "rows"));
        let as_admin = f.reads.sessions(&f.actor(1), Some("Victim"), None, 10).expect("the sessions").items.remove(0);
        assert_eq!(Some("10.9.9.9".to_string()), string(&as_admin, "ip"));
        let on = f
            .reads
            .accounts_on(&f.actor(1), &Range::of("10.9.9.0/24").expect("a range"), None, None, 10)
            .expect("the accounts");
        assert_eq!(vec![Some("Victim".to_string())], on.iter().map(|m| string(m, "account")).collect::<Vec<_>>());
        staff_rule_rows::set(f.k.deployment.db(), Capability::SeePrivate, staff_rules::SUPER_MOD).expect("the rule");
        let moved = f.reads.sessions(&f.actor(2), Some("Victim"), None, 10).expect("the sessions").items.remove(0);
        assert_eq!(Some("10.9.9.9".to_string()), string(&moved, "ip"), "the rules move it too");
    });
}

/// A logs search by a group with no log capability at all is refused before it reads, and recorded.
#[test]
fn a_group_without_any_log_capability_is_refused() {
    test("staff reads test", |f| {
        let dev = f.actor(5);
        assert_eq!(Refusal::Forbidden, kind_of(f.reads.logs(&dev, &query(&[]), &mut sink(&mut Vec::new()))));
        assert_eq!(
            "{\"op\": \"logs\", \"refused\": \"forbidden\"}",
            f.k.text(
                "SELECT jsonb_build_object('op', detail -> 'op', 'refused', \
                 detail -> 'refused')::text FROM staff_actions WHERE action = 'staff_read' ORDER BY id DESC LIMIT 1"
            )
        );
    });
}

/// A read's staff row: the issuer from the session, the account looked at, the read and its counts, the session and
/// address.
#[test]
fn a_read_leaves_its_staff_row() {
    test("staff reads test", |f| {
        let m = f.actor(3);
        let v = f.reads.account(&m, Some("victim")).expect("the account");
        assert_eq!("Victim", v.name);
        let row = f.last_read();
        assert_eq!(Some(m.user_id()), long(&row, "issuer_user_id"));
        assert!(field(&row, "issuer_id").is_null());
        assert_eq!(Some("Grp3".to_string()), string(&row, "issuer"));
        assert_eq!(Some(f.account_id("Victim")), long(&row, "account_id"));
        assert_eq!(Some(0), long(&row, "world"));
        let detail = field(&row, "detail");
        assert_eq!(Some("account".to_string()), string(detail, "op"));
        assert_eq!(&Value::map().with("name", "victim"), field(detail, "args"));
        assert_eq!(Some(1), long(detail, "rows"));
        assert_eq!(Some(m.session().to_string()), string(detail, "session"));
        assert_eq!(Some(PEER.to_string()), string(detail, "peer"));

        assert_eq!(Refusal::NotFound, kind_of(f.reads.account(&m, Some("Nobody"))));
        let missed = f.last_read();
        assert_eq!(Some("not_found".to_string()), string(field(&missed, "detail"), "error"));

        let mut lines = Vec::new();
        let r = f
            .reads
            .logs(
                &m,
                &log_query(T - 3 * DAY, T + DAY, Some("Victim"), None, None, None, None, None, 100),
                &mut sink(&mut lines),
            )
            .expect("the search");
        let row = f.last_read();
        let logs = field(&row, "detail");
        assert_eq!(Some("logs".to_string()), string(logs, "op"));
        assert_eq!(Some(i64::from(r.lines)), long(logs, "rows"), "completed with its counts at its end");
        assert_eq!(Some(i64::from(r.days)), long(logs, "days"));
        assert_eq!(Some(false), field(logs, "cancelled").as_bool());
        assert_eq!(Some(f.account_id("Victim")), long(&row, "account_id"));
        assert_eq!(lines.len(), r.lines as usize);
    });
}

/// A rank set on the website: by the rank capability alone, as `::setgroup` sets one, below the staff member's own and
/// for a user below it (Event.java:1037-1042), never their own; written with its staff row by the staff member's user.
#[test]
fn a_rank_set_from_the_website() {
    test("staff reads test", |f| {
        let admin = test_actors::stepped_up(&f.actor(1));
        let owner = test_actors::stepped_up(&f.actor(0));
        let super_mod = test_actors::stepped_up(&f.actor(2));
        let user = f.user_of("Victim");
        let users = f.accounts.users();
        let a = f.actor(1);
        let stale = test_actors::signed_in_at(&a, a.signed_in_ms() - STEP_UP_MS - 1);
        assert_eq!(Refusal::StepUp, kind_of(users.set_rank_by_staff(&stale, user, 3)), "a sign-in no longer fresh");
        assert_eq!(
            RankChange { user, label: "Victim".to_string(), before: 10, after: 3 },
            users.set_rank_by_staff(&admin, user, 3).expect("the rank")
        );
        assert_eq!(3, f.k.one(&format!("SELECT rank FROM users WHERE id = {user}")));
        assert_eq!(
            admin.user_id(),
            f.k.one(&format!(
                "SELECT issuer_user_id FROM staff_actions WHERE action = 'setgroup' AND user_id = {user}"
            ))
        );
        assert_eq!(
            1,
            f.k.one("SELECT count(*) FROM staff_actions WHERE action = 'setgroup' AND detail ->> 'from' = '10'")
        );
        let setgroup = [Some("setgroup".to_string())];
        assert_eq!(
            vec![Some("setgroup".to_string())],
            f.reads
                .actions(&owner, Some("Grp1"), None, Some(&setgroup), false, None, None, None, None, None, 10)
                .expect("the audit")
                .rows
                .into_iter()
                .map(|r| r.action)
                .collect::<Vec<_>>(),
            "the audit finds it by its issuer"
        );

        let m = f.actor(3);
        type Change<'c> = Box<dyn Fn() -> Result<RankChange, Error> + 'c>;
        let refused: Vec<Change> = vec![
            Box::new(|| users.set_rank_by_staff(&admin, user, 1)),
            Box::new(|| users.set_rank_by_staff(&admin, user, 0)),
            Box::new(|| users.set_rank_by_staff(&admin, owner.user_id(), 10)),
            Box::new(|| users.set_rank_by_staff(&admin, admin.user_id(), 10)),
            Box::new(|| users.set_rank_by_staff(&super_mod, user, 8)),
            Box::new(|| users.set_rank_by_staff(&m, user, 8)),
        ];
        for r in refused {
            assert_eq!(Refusal::Forbidden, kind_of(r()));
        }
        assert_eq!(Refusal::Rules, kind_of(users.set_rank_by_staff(&admin, user, 4)));
        assert_eq!(3, f.k.one(&format!("SELECT rank FROM users WHERE id = {user}")), "no refusal changed it");
        assert_eq!(
            RankChange { user: super_mod.user_id(), label: "Grp2".to_string(), before: 2, after: 1 },
            users.set_rank_by_staff(&owner, super_mod.user_id(), 1).expect("the rank")
        );
    });
}

/// A player by an account's name or the user's handle: the user's rank and ban, its accounts and their characters, the
/// accounts' former names; its activity the staff rows about the user or any of its accounts but lookups; its sessions
/// every account's; each read's row naming the user looked at.
#[test]
fn a_player_its_activity_and_its_sessions() {
    test("staff reads test", |f| {
        let m = f.actor(3);
        let user = f.user_of("Victim");
        let handle = f.handle_of("Victim");
        f.k.exec(
            "INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason) \
             SELECT id, 0, 'Vic', 1, 1000, 'Grp1', '' FROM accounts WHERE username = 'Victim'",
        );
        let p = f.reads.player(&m, Some("victim"), None).expect("the player");
        assert_eq!(handle, p.handle);
        assert!(p.banned_until > 0, "the ban is the user's: {p:?}");
        assert_eq!(vec!["Victim"], p.accounts.iter().map(|a| a.name.as_str()).collect::<Vec<_>>());
        let account = &p.accounts[0];
        assert_eq!(
            vec![Former {
                name: Some("Vic".to_string()),
                changed_ms: 1_000_000,
                changed_by: Some("Grp1".to_string()),
                reason: Some(String::new())
            }],
            account.former_names
        );
        assert_eq!(vec![KIMCHI, RADIUM], account.characters.iter().map(|c| c.realm.as_str()).collect::<Vec<_>>());
        assert_eq!(p, f.reads.player(&m, None, Some(&handle)).expect("the player"), "by the user's handle alike");
        let row = f.last_read();
        assert_eq!(Some(user), long(&row, "user_id"));
        assert_eq!(Refusal::NotFound, kind_of(f.reads.player(&m, None, Some("zzzzzzzz"))));
        assert_eq!(
            Some("not_found".to_string()),
            string(field(&f.last_read(), "detail"), "error"),
            "an unknown handle is a staff row too"
        );

        f.reads.history(&m, Some("Victim"), None, None, None, 10).expect("the history");
        let actions: Vec<String> = f
            .reads
            .activity(&m, Some(&handle), None, None, None, 50)
            .expect("the activity")
            .rows
            .into_iter()
            .filter_map(|r| r.action)
            .collect();
        assert!(actions.iter().any(|a| a == "staff_log ipmute") && actions.iter().any(|a| a == "ban"), "{actions:?}");
        assert!(!actions.iter().any(|a| a == ACTION), "no lookups: {actions:?}");
        assert_eq!(Some(user), long(&f.last_read(), "user_id"));

        f.k.exec(&format!(
            "INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id, character_id, username, ip, net, port, \
             websocket, client_family, client_version, android, client_uid, reconnect, response, login_x, user_id) SELECT {}, 7, 1, 3, 1, \
             a.id, {}, 'Victim', '10.9.9.9', '10.9.9.9', 50001, false, 'custom', 10010, false, 99, false, 64, \
             120, a.user_id FROM accounts a WHERE a.username = 'Victim'",
            T * 1000,
            f.victim
        ));
        let sessions = f.reads.user_sessions(&m, Some(&handle), None, None, None, 10).expect("the sessions").items;
        assert_eq!(1, sessions.len());
        assert!(!sessions[0].contains_key("ip"), "a Moderator's: {}", json::write(&Value::List(sessions.clone())));
        let admins =
            f.reads.user_sessions(&f.actor(1), Some(&handle), None, None, None, 10).expect("the sessions").items;
        assert_eq!(Some("10.9.9.9".to_string()), string(&admins[0], "ip"));
    });
}

/// Addresses and private messages are absent on every read path below Admin, present for Admins and Owners.
#[test]
fn addresses_and_private_messages_by_group() {
    test("staff reads test", |f| {
        for g in [0, 1, 2, 3, 8] {
            let a = f.actor(g);
            let admin = g <= 1;
            check(f, &a, admin, admin, &format!("group {g}"));
        }
    });
}

/// The deployment's rules move the one threshold of addresses and private messages for every read at once.
#[test]
fn the_rules_move_the_threshold() {
    test("staff reads test", |f| {
        let db = f.k.deployment.db();
        staff_rule_rows::set(db, Capability::SeePrivate, staff_rules::SUPER_MOD).expect("the rule");
        check(f, &f.actor(2), true, true, "a Super Moderator, both given to Super Moderators");
        check(f, &f.actor(3), false, false, "a Moderator");
        staff_rule_rows::set(db, Capability::SeePrivate, staff_rules::OWNER).expect("the rule");
        check(f, &f.actor(1), false, false, "an Admin, both kept for Owners");
        check(f, &f.actor(0), true, true, "the Owner");
    });
}

fn check(f: &Fx, a: &StaffActor, ips: bool, pms: bool, who: &str) {
    let reads = &f.reads;
    let rules = reads.rules().expect("the rules");
    let v = reads.account(a, Some("Victim")).expect("the account");
    assert_eq!(if ips { Some("10.1.1.1".to_string()) } else { None }, v.creation_ip, "{who}");
    for c in &v.characters {
        assert_eq!(ips, c.last_ip.is_some(), "{who} {}", c.realm);
    }
    assert_eq!(vec![Online { world: 3, world_name: Some("Three".to_string()) }], v.online);
    if rules.allows(a.group(), Capability::Character) {
        assert_eq!(
            if ips { Some("10.9.9.9".to_string()) } else { None },
            reads.character(a, Some("Victim"), Some(RADIUM)).expect("the character").last_ip,
            "{who}"
        );
    }
    let listed = |realm: &str, q: &str| -> Vec<ListedCharacter> {
        reads.characters(a, Some(realm), Some(q), false, None, None, None, 10).expect("the characters").rows
    };
    let by_ip: Vec<String> =
        listed(KIMCHI, "10.9.9.9").iter().map(|h| format!("{} {}", h.account, show(&h.last_ip))).collect();
    assert_eq!(
        if ips { vec!["Victim 10.9.9.8".to_string()] } else { vec![] },
        by_ip,
        "{who}: the account whose Radium character was last on it"
    );
    assert_eq!(
        by_ip,
        listed(KIMCHI, "/10.9.9.9:43594")
            .iter()
            .map(|h| format!("{} {}", h.account, show(&h.last_ip)))
            .collect::<Vec<_>>(),
        "{who}: any form of the address finds it"
    );
    assert_eq!(
        if ips { vec!["Victim".to_string()] } else { vec![] },
        listed(RADIUM, "10.1.1.1").into_iter().map(|h| h.account).collect::<Vec<_>>(),
        "{who}: the account made from it"
    );
    assert_eq!(if ips { Some("10.9.9.9".to_string()) } else { None }, listed(RADIUM, "Vic").remove(0).last_ip, "{who}");
    let player = reads.player(a, Some("Victim"), None).expect("the player");
    let mine = &player.accounts[0];
    assert_eq!(if ips { Some("10.1.1.1".to_string()) } else { None }, mine.creation_ip, "{who}");
    for c in &mine.characters {
        assert_eq!(ips, c.last_ip.is_some(), "{who} {}", c.realm);
        assert_eq!(
            rules.allows(a.group(), Capability::Character),
            c.x.is_some(),
            "{who}: the tile is the stored character's"
        );
    }
    let activity = format!(
        "{:?}",
        reads.activity(a, Some(&f.handle_of("Victim")), None, None, None, 50).expect("the activity").rows
    );
    assert_eq!(ips, activity.contains("10.9.9.9"), "{who}: the address in a staff row's text: {activity}");

    let history = format!("{:?}", reads.history(a, Some("Victim"), None, None, None, 50).expect("the history").rows);
    assert_eq!(ips, history.contains("10.7.7.7"), "{who}: {history}");
    assert_eq!(ips, history.contains("10.9.9.9"), "{who}: the address in a staff row's text: {history}");
    if !ips {
        assert!(history.contains("muted IP [ip] for 60 minutes"), "{history}");
    }
    let own_rows = reads.actions(a, None, None, None, true, None, None, None, None, None, 50).expect("the audit").rows;
    assert!(!own_rows.is_empty());
    let own = format!("{own_rows:?}");
    assert_eq!(ips, own.contains(PEER), "{who}: the staff member's own rows' addresses: {own}");

    let lines = f.lines(a, &query(&[]));
    let kinds: Vec<&str> = lines.iter().map(|l| l.kind.as_str()).collect();
    assert_eq!(pms, kinds.contains(&"private"), "{who} {kinds:?}");
    assert_eq!(pms, lines.iter().any(|l| l.message.as_deref() == Some("secret")), "{who}");
    assert!(kinds.contains(&"global"), "{who} sees global chat");
    assert!(kinds.contains(&"chat"), "{who}");
    if rules.allows(a.group(), Capability::LogsPlay) {
        let trade = lines.iter().find(|l| l.kind == "trade").expect("a trade");
        let detail = trade.detail.clone().unwrap_or_else(Value::map);
        assert_eq!(ips, detail.contains_key("player1_ip"), "{who} {}", json::write(&detail));
        assert_eq!(ips, detail.contains_key("player2_ip"), "{who} {}", json::write(&detail));
        assert_eq!(
            Some(vec![TradeItem { id: 10, amount: 5, noted: None }, TradeItem { id: 546, amount: 2, noted: None }]),
            trade.actor_items
        );
        assert_eq!(Some(vec![]), trade.target_items);
        assert!(!detail.contains_key("player1_items"));
    }
    let r = reads.report(a, f.report).expect("the report");
    assert_eq!(pms, r.lines.iter().any(|l| l.message.as_deref() == Some("secret")), "{who} in a report's evidence");
    for t in &r.trades {
        assert_eq!(ips, t.detail.as_ref().is_some_and(|d| d.contains_key("player1_ip")), "{who} in a report's trades");
    }
    assert_eq!(ips, format!("{:?}", r.sanctions).contains("10.7.7.7"), "{who} in a report's sanctions");
}

/// A sink that keeps the days and the lines.
struct Days<'a> {
    days: &'a mut Vec<i64>,
    all: &'a mut Vec<LogLine>,
}

impl LogSink for Days<'_> {
    fn day(&mut self, day_ws: i64) {
        self.days.push(day_ws);
    }

    fn line(&mut self, line: LogLine) -> bool {
        self.all.push(line);
        true
    }
}

/// The log by day, newest first: a day line before each day's lines, a cursor that continues, a cancel, a timeout.
#[test]
fn the_log_streams_newest_first_a_day_at_a_time() {
    test("staff reads test", |f| {
        let admin = f.actor(1);
        let mut days = Vec::new();
        let mut all = Vec::new();
        let q = log_query((D - 2) * DAY, (D + 1) * DAY, Some("Victim"), None, None, None, None, None, 100);
        let r = f.reads.logs(&admin, &q, &mut Days { days: &mut days, all: &mut all }).expect("the search");
        assert_eq!(vec![D * DAY, (D - 1) * DAY, (D - 2) * DAY], days);
        assert_eq!(None, r.cursor, "it reached its start");
        let at: Vec<i64> = all.iter().map(|l| l.at_ws).collect();
        assert_eq!(vec![T - 60, T - 70, T - 80, T - 90, T - 100, T - DAY, T - 2 * DAY], at);
        assert_eq!(Some("Victim".to_string()), all[0].actor_name);
        assert_eq!(Some("Other".to_string()), all[3].target_name);

        let mut page = Vec::new();
        let first = f.reads.logs(&admin, &with_limit(&q, 3, None), &mut sink(&mut page)).expect("the first");
        assert_eq!(3, first.lines);
        assert!(first.cursor.is_some());
        let rest = f
            .reads
            .logs(&admin, &with_limit(&q, 100, first.cursor.as_deref()), &mut sink(&mut page))
            .expect("the rest");
        assert_eq!(None, rest.cursor);
        assert_eq!(
            at,
            page.iter().map(|l| l.at_ws).collect::<Vec<_>>(),
            "the cursor continues with no line twice or missed"
        );

        let mut two: Vec<LogLine> = Vec::new();
        let cancelled = f
            .reads
            .logs(&admin, &q, &mut |line| {
                two.push(line);
                two.len() < 2
            })
            .expect("the search");
        assert!(cancelled.cancelled);
        assert_eq!(2, two.len());
        assert_eq!(Some(two[1].cursor.clone()), cancelled.cursor);

        assert_eq!(
            vec![Some("hello".to_string())],
            f.messages(&admin, &log_query(q.from_ws, q.to_ws, None, None, None, None, Some("HELL"), None, 100))
        );
        assert_eq!(
            vec![T - 70, T - 90],
            f.at_of(&admin, &log_query(q.from_ws, q.to_ws, None, Some("Other"), None, None, None, None, 100)),
            "by target"
        );
        assert_eq!(
            vec![T + 900, T + 10, T - 70, T - 90, T - 3 * DAY / 2],
            f.at_of(&admin, &log_query(q.from_ws, q.to_ws, None, None, Some("Other"), None, None, None, 100)),
            "by either party"
        );
        assert_eq!(
            Vec::<i64>::new(),
            f.at_of(&admin, &log_query(q.from_ws, q.to_ws, Some("Victim"), None, None, Some(KIMCHI), None, None, 100)),
            "the realm's characters and worlds alone"
        );

        f.k.exec(&format!(
            "INSERT INTO game_log_chunks (from_ws, to_ws, world, kind, at_ws, actor, message) SELECT {}, {}, 3, 'chat', \
             array_agg({} + g % 1000), array_agg(g::bigint), array_agg(md5(g::text)) FROM generate_series(1, 400000) g",
            T - 5000,
            T - 4000,
            T - 5000
        ));
        let slow = StaffReads::new(
            f.k.deployment.clone(),
            Arc::downgrade(&f.accounts),
            f.k.deployment.db().clone(),
            Duration::from_millis(1),
            clock_at(T * 1000),
        );
        let timed_out: LogResult = slow
            .logs(
                &admin,
                &log_query(q.from_ws, q.to_ws, None, None, None, None, Some("no such text"), None, 100),
                &mut sink(&mut Vec::new()),
            )
            .expect("the search");
        assert!(timed_out.timed_out, "{timed_out:?}");
        assert_eq!(Some(true), field(field(&f.last_read(), "detail"), "timed_out").as_bool());
    });
}

/// A report with both characters' lines either side of it, their trades with each other, and the reported's staff
/// rows.
#[test]
fn a_report_has_its_evidence() {
    test("staff reads test", |f| {
        let admin = f.actor(1);
        let r = f.reads.report(&admin, f.report).expect("the report");
        assert_eq!(Some("Victim".to_string()), r.report.reported_account);
        assert_eq!(Some("Other".to_string()), r.report.reporter_account);
        assert_eq!(Some("[12:00] Victim: hello".to_string()), r.report.chatlog);
        assert_eq!(
            vec![T + 10, T - 60, T - 70, T - 80, T - 90, T - 100],
            r.lines.iter().map(|l| l.at_ws).collect::<Vec<_>>()
        );
        assert_eq!(vec![T - 70, T - 3 * DAY / 2], r.trades.iter().map(|l| l.at_ws).collect::<Vec<_>>());
        assert!(r.sanctions.iter().any(|s| s.action.as_deref() == Some("ban")), "{:?}", r.sanctions);
        assert!(r.sanctions.iter().all(|s| s.action.as_deref() != Some(ACTION)));

        let pmod = f.actor(8);
        let seen = f.reads.report(&pmod, f.report).expect("the report");
        assert_eq!(
            BTreeSet::from(["chat", "global"]),
            seen.lines.iter().map(|l| l.kind.as_str()).collect::<BTreeSet<_>>(),
            "a Player Moderator's evidence is the public lines"
        );
        assert_eq!(Vec::<LogLine>::new(), seen.trades);
        assert_eq!(1, f.reads.reports(&pmod, None, 10).expect("the reports").rows.len());
    });
}

/// Below Admin a staff member's audit is their own rows; naming another issuer is refused. An Admin's is everyone's.
#[test]
fn the_audit_is_ones_own_below_admin() {
    test("staff reads test", |f| {
        let m = f.actor(3);
        let admin = f.actor(1);
        f.reads.reports(&m, None, 1).expect("the reports");
        f.reads.reports(&admin, None, 1).expect("the reports");
        let actions = |a: &StaffActor,
                       issuer: Option<&str>,
                       picked: Option<&[Option<String>]>,
                       routine: bool,
                       cursor: Option<&str>,
                       limit: i32| {
            f.reads.actions(a, issuer, None, picked, routine, None, None, None, None, cursor, limit)
        };
        let own = actions(&m, None, None, true, None, 100).expect("the audit").rows;
        assert!(!own.is_empty());
        assert!(own.iter().all(|s| s.issuer_user_id == Some(m.user_id())), "{own:?}");
        assert!(
            own.iter().any(|s| s.action.as_deref() == Some("map_session")),
            "a map session's rows are its staff member's"
        );
        assert_eq!(Refusal::Forbidden, kind_of(actions(&m, Some("Grp1"), None, true, None, 10)));
        let reads_only = [Some(ACTION.to_string())];
        let everyone = actions(&admin, None, Some(&reads_only), false, None, 100).expect("the audit").rows;
        assert!(everyone.iter().any(|s| s.issuer_user_id == Some(m.user_id())));
        assert!(everyone.iter().any(|s| s.issuer_user_id == Some(admin.user_id())));

        let first: Page<StaffRow> = actions(&admin, Some("Grp3"), None, true, None, 2).expect("the first");
        let second = actions(&admin, Some("Grp3"), None, true, first.next.as_deref(), 100).expect("the second");
        let mut ids: Vec<i64> = first.rows.iter().map(|r| r.id).collect();
        ids.extend(second.rows.iter().map(|r| r.id));
        let all: Vec<i64> =
            actions(&admin, Some("Grp3"), None, true, None, 100).expect("all").rows.iter().map(|r| r.id).collect();
        assert_eq!(all[..ids.len()].to_vec(), ids, "the cursor pages newest first");
    });
}

/// The audit by several actions: a row of any of them, newest first, paged by the cursor alike; more than the most
/// refused. The actions it holds, each once in order, everyone's for an Admin and a Moderator's own rows' below.
#[test]
fn the_audit_by_several_actions_and_the_actions_it_holds() {
    test("staff reads test", |f| {
        let m = f.actor(3);
        let admin = f.actor(1);
        f.reads.reports(&m, None, 1).expect("the reports");
        f.reads.reports(&admin, None, 1).expect("the reports");
        f.k.exec(&format!(
            "INSERT INTO staff_actions (world, issuer, issuer_user_id, action, detail) SELECT 1, 'Grp1', {}, a, '{{}}'::jsonb \
             FROM unnest(ARRAY['kick', 'mute', 'staff_log 3', 'kick', 'mute', 'kick']) a",
            admin.user_id()
        ));
        let picked = [Some("kick".to_string()), Some("staff_log 3".to_string())];
        let rows = f
            .k
            .connect()
            .query(
                "SELECT id, action FROM staff_actions WHERE action IN ('kick', 'staff_log 3') ORDER BY at DESC, id DESC",
                &[],
            )
            .expect("the rows");
        let mut want = Vec::new();
        let mut kicks = Vec::new();
        for r in &rows {
            let id = get::long(r, 1).expect("an id");
            want.push(id);
            if get::string(r, 2).expect("an action") == "kick" {
                kicks.push(id);
            }
        }
        assert_eq!(4, want.len());
        let mut got = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let page = f
                .reads
                .actions(&admin, None, None, Some(&picked), false, None, None, None, None, cursor.as_deref(), 3)
                .expect("a page");
            for r in &page.rows {
                assert!(picked.contains(&r.action), "{:?}", r.action);
                got.push(r.id);
            }
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(want, got, "the rows of either action, newest first, a page at a time");
        let kick = [Some("kick".to_string())];
        assert_eq!(
            kicks,
            f.reads
                .actions(&admin, None, None, Some(&kick), false, None, None, None, None, None, 10)
                .expect("the kicks")
                .rows
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            "one action alone"
        );
        assert_eq!(
            Vec::<StaffRow>::new(),
            f.reads.actions(&m, None, None, Some(&picked), false, None, None, None, None, None, 10).expect("own").rows,
            "a Moderator's own alone"
        );
        let many: Vec<Option<String>> = (0..=MAX_ACTIONS).map(|i| Some(format!("a{i}"))).collect();
        assert_eq!(
            Refusal::Rules,
            kind_of(f.reads.actions(&admin, None, None, Some(&many), false, None, None, None, None, None, 10))
        );

        let held = f.texts("SELECT DISTINCT action FROM staff_actions ORDER BY action");
        for a in ["kick", "mute", "staff_log 3", ACTION] {
            assert!(held.iter().any(|h| h == a), "{held:?}");
        }
        assert_eq!(
            held,
            f.reads.action_kinds(&admin).expect("the kinds"),
            "every action the audit holds, each once, in order"
        );
        let own = f.reads.action_kinds(&m).expect("the kinds");
        assert!(own.iter().any(|a| a == ACTION), "{own:?}");
        assert!(!own.iter().any(|a| a == "kick"), "a Moderator's own rows' actions alone: {own:?}");
    });
}

/// Only a live session's token makes an actor: not a token no session has, nor the session's id, which staff rows
/// name and staff can read; a banned account's session stays, and its actor is a player's, with no staff capability.
#[test]
fn only_a_live_sessions_token_is_an_actor() {
    test("staff reads test", |f| {
        let m = f.actor(3);
        let accounts = &f.accounts;
        assert_eq!(Refusal::Denied, kind_of(accounts.staff_actor(Some("nope"), Some(PEER), &everyone())));
        assert_eq!(Refusal::Denied, kind_of(accounts.staff_actor(Some(m.session()), Some(PEER), &everyone())));
        let token = f.token(m.session());
        assert_eq!(
            m.user_id(),
            accounts.staff_actor(token.as_deref(), Some(PEER), &everyone()).expect("the actor").user_id()
        );
        accounts.ban("Grp3", 60, Some("operator")).expect("the ban");
        assert_eq!(
            staff_rules::USER,
            accounts.staff_actor(token.as_deref(), Some(PEER), &everyone()).expect("the actor").group(),
            "banned: a player's actor"
        );
    });
}

/// Under the staff-only policy every group the staff rules give a capability logs in as staff and makes an actor: a
/// Moderator, and a Player Moderator too; a player does not log in.
#[test]
fn the_staff_only_map_policy_admits_every_staff_group() {
    test("staff reads test", |f| {
        let staff = MapPolicy::of(false);
        f.actor(3);
        f.actor(8);
        f.actor(10);
        for name in ["Grp3", "Grp8"] {
            let s = sign_in(&f.accounts, name, &staff).expect("the sign-in");
            assert!(s.staff, "{name}");
            let actor = f.accounts.staff_actor(s.token.as_deref(), Some(PEER), &staff).expect("the actor");
            assert_eq!(1, f.reads.reports(&actor, None, 10).expect("the reports").rows.len(), "{name}");
        }
        assert_eq!(Refusal::Denied, kind_of(sign_in(&f.accounts, "Grp10", &staff)));
    });
}

/// Addresses in a staff row's text are masked below the address capability: IPv4 and IPv6, at a sentence's end too.
#[test]
fn addresses_in_text_are_masked() {
    test("staff reads test", |f| {
        let (ma, aa) = (f.actor(3), f.actor(1));
        let m = StaffView::new(StaffRules::default(), &ma);
        let admin = StaffView::new(StaffRules::default(), &aa);
        let cases = [
            ("Grp1 muted IP 10.9.9.9 for 60 minutes", "Grp1 muted IP [ip] for 60 minutes"),
            ("alt of 10.9.9.9.", "alt of [ip]."),
            ("10.9.9.9...", "[ip]..."),
            ("from 2001:db8::1 and ::ffff:a09:909, x2001:db8:0:0:0:0:0:1", "from [ip] and [ip], x[ip]"),
            ("::1", "[ip]"),
            ("at 12:30:45 on 1.2.3 and v1.2.3.4.5", "at 12:30:45 on 1.2.3 and v1.2.3.4.5"),
        ];
        for (text, masked) in cases {
            assert_eq!(Some(masked.to_string()), m.text(Some(text.to_string())), "{text}");
            assert_eq!(Some(text.to_string()), admin.text(Some(text.to_string())));
        }
        let detail = Value::map().with("peer", "1.2.3.4").with(
            "nested",
            Value::map()
                .with("staff_ip", "1.2.3.4")
                .with("list", Value::List(vec![Value::from("by 1.2.3.4"), Value::map().with("ip", "x")])),
        );
        let seen = m.detail(Some(&detail)).expect("a detail");
        assert_eq!(vec!["nested"], seen.as_map().expect("a map").iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>());
        assert_eq!(
            &Value::map().with("list", Value::List(vec![Value::from("by [ip]"), Value::map()])),
            field(&seen, "nested")
        );
        assert_eq!(Some(detail.clone()), admin.detail(Some(&detail)));
    });
}

/// `users` users with an account each, Bulk1 to Bulk`users`, three made a second, each with a character in every realm
/// made with it, from 0.0.0.0 and last on 10.5.5.5.
fn bulk(f: &Fx, users: i32) {
    f.k.exec(&format!(
        "INSERT INTO users (label, created_ms) SELECT 'bulk' || g, 0 FROM generate_series(1, {users}) g"
    ));
    f.k.exec(
        "INSERT INTO accounts (username, username_hash, created_ws, creation_ip, user_id) SELECT 'Bulk' || substr(u.label, 5), \
         900000000 + u.id, 1800000000 + u.id / 3, '0.0.0.0', u.id FROM users u WHERE u.label LIKE 'bulk%'",
    );
    f.k.exec(
        "INSERT INTO characters (account_id, realm, last_login_ws, last_ip, hair_colour, \
         top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private, \
         block_trade, block_duel, camera_auto, one_mouse, sound_off, cache_key, cache_type, cache_value, quest_id, \
         quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, inv_item, inv_amount, inv_noted, \
         inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style, \
         fatigue, x, y) SELECT a.id, r.id, 0, '10.5.5.5', 2, 8, 14, 0, 1, 2, true, \
         0, 0, 0, 0, false, false, false, '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', '{}', \
         '{}', '{}', '{1,1,1,10,1,1,1}', '{1,1,1,10,1,1,1}', '{0,0,0,0,0,0,0}', 0, 0, 0, 0, 0, 0, 120, 648 \
         FROM accounts a, realms r WHERE a.username LIKE 'Bulk%'",
    );
    f.k.exec("ANALYZE");
}

fn realm_id(f: &Fx, realm: &str) -> i16 {
    f.k.one(&format!("SELECT id FROM realms WHERE name = '{realm}'")) as i16
}

fn explain(f: &Fx, sql: &str, params: &[P]) -> String {
    let rows = f.k.connect().query(sql, params).expect("the plan");
    let mut out = String::new();
    for r in &rows {
        out.push_str(&get::string(r, 1).expect("a line"));
        out.push('\n');
    }
    out
}

/// A realm's characters, newest made first, a page at a time to the end with none twice, those made in one second by
/// row; each page read from the end of `accounts_created` with no sort, however many there are.
#[test]
fn a_realms_characters_newest_first_from_the_index() {
    test("staff reads test", |f| {
        bulk(f, 3000);
        let m = f.actor(3);
        let want = f.texts(&format!(
            "SELECT a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id \
             JOIN realms r ON r.id = ch.realm WHERE r.name = '{RADIUM}' ORDER BY a.created_ws DESC, a.id DESC"
        ));
        let mut got = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let page =
                f.reads.characters(&m, Some(RADIUM), None, false, None, None, cursor.as_deref(), 500).expect("a page");
            got.extend(page.rows.into_iter().map(|r| r.account));
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(3_002, want.len());
        assert_eq!(want, got);
        assert_eq!(
            want.iter().filter(|n| n.starts_with("Bulk1")).take(3).cloned().collect::<Vec<_>>(),
            f.reads
                .characters(&m, Some(RADIUM), Some("bULK1"), false, None, None, None, 3)
                .expect("the page")
                .rows
                .into_iter()
                .map(|r| r.account)
                .collect::<Vec<_>>(),
            "the names starting so, newest first"
        );

        let order = staff_reads::character_columns(7).pick(None, None).expect("the order");
        let plan = explain(
            f,
            &format!("EXPLAIN {}", staff_reads::character_page(Match::All, false, false, &order, true)),
            &[P::Double(30.0), P::Short(realm_id(f, RADIUM)), P::Long(1_800_000_500), P::Long(i64::MAX), P::Int(101)],
        );
        assert!(plan.contains("Index Scan Backward using accounts_created"), "{plan}");
        assert!(!plan.contains("Sort"), "{plan}");
    });
}

fn names(page: &Page<ListedCharacter>) -> Vec<String> {
    page.rows.iter().map(|r| format!("{} {}", r.account, show(&r.former_name))).collect()
}

fn ips(page: &Page<ListedCharacter>) -> Vec<String> {
    page.rows.iter().map(|r| format!("{} {}", r.account, show(&r.last_ip))).collect()
}

/// `EXPLAIN ANALYZE` of a filtered first page of [`staff_reads::character_page`] found by `m`, the accounts' names
/// matching `pattern`.
fn plan(f: &Fx, m: Match, pattern: &str, realm: i16) -> String {
    let order = staff_reads::character_columns(7).pick(None, None).expect("the order");
    let mut params = vec![P::Str(Some(pattern.to_string())), P::Str(Some(pattern.to_string()))];
    if m == Match::Few {
        let ids =
            f.k.connect()
                .query("SELECT id FROM accounts WHERE lower(username) LIKE ?", &[P::Str(Some(pattern.to_string()))])
                .expect("the ids");
        params.push(P::Longs(ids.iter().map(|r| get::long(r, 1).expect("an id")).collect()));
    }
    params.push(P::Double(30.0));
    params.push(P::Short(realm));
    if m == Match::Many {
        params.push(P::Str(Some(pattern.to_string())));
        params.push(P::Str(Some(pattern.to_string())));
    }
    params.push(P::Int(101));
    let out = explain(
        f,
        &format!("EXPLAIN ANALYZE {}", staff_reads::character_page(m, false, false, &order, false)),
        &params,
    );
    println!("{out}");
    out
}

/// The characters' filter: an account's name or a former name by its start, the former name that matched beside the
/// account, newest first a page at a time; for those who see addresses, an address an account was made from or one of
/// its characters last logged in from, in any form; below them an address is only a name. Over 30,000 characters the
/// pages are served by the indexes: a few accounts matched are taken by `characters (account_id, realm)`, many by
/// walking `accounts_created`; the name never reads every character.
#[test]
fn the_characters_filter_by_former_name_and_address() {
    test("staff reads test", |f| {
        bulk(f, 15_000);
        f.k.exec(
            "INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason) \
             SELECT id, 0, 'Oldname' || substr(username, 5), 1, 1000, 'Grp1', '' FROM accounts WHERE username IN ('Bulk7', 'Bulk70') \
             UNION ALL SELECT id, 1, 'Bulkier', 1, 2000, 'Grp1', '' FROM accounts WHERE username = 'Bulk70'",
        );
        f.k.exec(&format!(
            "UPDATE characters SET last_ip = '10.4.4.4' WHERE account_id = (SELECT id FROM accounts WHERE username = 'Bulk9') \
             AND realm = (SELECT id FROM realms WHERE name = '{KIMCHI}')"
        ));
        f.k.exec("UPDATE accounts SET creation_ip = '10.3.3.3' WHERE username = 'Bulk11'");
        f.k.exec("ANALYZE");
        let m = f.actor(3);
        let admin = f.actor(1);
        let page = |a: &StaffActor, realm: &str, q: &str, cursor: Option<&str>, limit: i32| {
            f.reads.characters(a, Some(realm), Some(q), false, None, None, cursor, limit).expect("a page")
        };

        assert!(
            names(&page(&m, RADIUM, "bulk70", None, 500)).contains(&"Bulk70 null".to_string()),
            "matched by its own name, its former name Bulkier not shown"
        );
        assert_eq!(
            vec!["Bulk70 Oldname70", "Bulk7 Oldname7"],
            names(&page(&m, RADIUM, "OLDNAME", None, 10)),
            "by a former name, newest first, that name beside the account"
        );
        assert_eq!(vec!["Bulk70 Bulkier"], names(&page(&m, RADIUM, "bulki", None, 10)));
        let mut paged = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let p = page(&m, KIMCHI, "bulk12", cursor.as_deref(), 40);
            paged.extend(p.rows.into_iter().map(|r| r.account));
            cursor = p.next;
            if cursor.is_none() {
                break;
            }
        }
        let want: Vec<String> =
            (1..=15_000).rev().filter(|i: &i32| i.to_string().starts_with("12")).map(|i| format!("Bulk{i}")).collect();
        assert_eq!(want, paged, "a filter's pages, newest first, none twice");

        assert_eq!(vec!["Bulk9 10.4.4.4"], ips(&page(&admin, KIMCHI, "10.4.4.4", None, 10)), "by the last address");
        assert_eq!(
            vec!["Bulk9 10.5.5.5"],
            ips(&page(&admin, RADIUM, " 10.4.4.4:43594 ", None, 10)),
            "the account's character in each realm, any form of the address"
        );
        assert_eq!(
            vec!["Bulk11 10.5.5.5"],
            ips(&page(&admin, RADIUM, "10.3.3.3", None, 10)),
            "by the creation address"
        );
        assert_eq!(
            Vec::<ListedCharacter>::new(),
            page(&m, KIMCHI, "10.4.4.4", None, 10).rows,
            "no address below Admin"
        );
        let row = f.last_read();
        assert_eq!(
            Some("10.4.4.4".to_string()),
            string(field(field(&row, "detail"), "args"), "q"),
            "the read's row names the filter: {}",
            json::write(&row)
        );

        let radium = realm_id(f, RADIUM);
        let few = plan(f, Match::Few, "bulk1499%", radium);
        assert!(few.contains("characters_account_id_realm_key"), "{few}");
        assert!(!few.contains("Seq Scan on characters"), "{few}");
        let many = plan(f, Match::Many, "bulk1%", radium);
        assert!(many.contains("Index Scan Backward using accounts_created"), "{many}");
        assert!(!many.contains("Seq Scan on characters"), "{many}");
    });
}

/// Every page of Radium's online characters in an order, `q` narrowing them, read `limit` at a time.
fn pages(f: &Fx, a: &StaffActor, q: Option<&str>, sort: Option<&str>, desc: Option<bool>, limit: i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let page = f.reads.characters(a, Some(RADIUM), q, true, sort, desc, cursor.as_deref(), limit).expect("a page");
        assert!(page.rows.len() <= limit as usize);
        out.extend(page.rows.into_iter().map(|r| r.account));
        cursor = page.next;
        if cursor.is_none() {
            return out;
        }
    }
}

/// The characters online alone: those whose account's session a live world of the realm holds with the realm's
/// character, every 20th of 3,000 accounts here; not one held by a world that is down, nor one whose session holds
/// another realm's character. Each row says it is online; the pages run to the end, none twice, in every order, alone
/// and with a name's start, whether few accounts or many match it. The first page is found from the live worlds'
/// sessions by `game_sessions_held`, not by reading every character.
#[test]
fn the_characters_online_alone() {
    test("staff reads test", |f| {
        bulk(f, 3000);
        let radium = realm_id(f, RADIUM);
        f.k.exec("UPDATE worlds SET heartbeat = now() + interval '1 hour' WHERE number = 3");
        f.k.exec(&format!(
            "INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at) VALUES (4, {radium}, 'Four', 1, false, now(), now())"
        ));
        f.k.exec(&format!(
            "INSERT INTO game_sessions (account_id, realm, epoch) SELECT ch.account_id, ch.realm, 1 FROM characters ch \
             JOIN accounts a ON a.id = ch.account_id WHERE a.username LIKE 'Bulk%' AND ch.realm = {radium}"
        ));
        f.k.exec(
            "UPDATE game_sessions s SET world = 3, instance = w.instance FROM accounts a, worlds w WHERE a.id = s.account_id \
             AND w.number = 3 AND (substring(a.username FROM '^Bulk([0-9]+)$')::int % 20 = 0 OR a.username = 'Bulk11')",
        );
        f.k.exec(
            "UPDATE game_sessions s SET world = 4, instance = 1 FROM accounts a WHERE a.id = s.account_id AND a.username = 'Bulk7'",
        );
        f.k.exec(&format!(
            "UPDATE characters ch SET holder = 1 FROM accounts a WHERE a.id = ch.account_id AND ch.realm = {radium} \
             AND (substring(a.username FROM '^Bulk([0-9]+)$')::int % 20 = 0 OR a.username = 'Bulk7')"
        ));
        f.k.exec("ANALYZE");
        let m = f.actor(3);

        let all = f.texts(&format!(
            "SELECT a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id \
             WHERE ch.realm = {radium} ORDER BY a.created_ws DESC, a.id DESC"
        ));
        let bulk_number = |n: &str| -> Option<i32> {
            n.strip_prefix("Bulk")
                .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|d| d.parse().ok())
        };
        let online: Vec<String> = all.iter().filter(|n| bulk_number(n).is_some_and(|i| i % 20 == 0)).cloned().collect();
        assert_eq!(150, online.len());
        assert_eq!(online, pages(f, &m, None, None, None, 40), "newest first, a page at a time, none twice");
        let mut by_name = online.clone();
        by_name.sort_by_key(|n| n.to_lowercase());
        assert_eq!(by_name, pages(f, &m, None, Some("account"), None, 40), "by name");
        assert_eq!(by_name, pages(f, &m, None, Some("world"), None, 40), "by world, all on Three");
        assert_eq!(
            online.iter().filter(|n| n.starts_with("Bulk1")).cloned().collect::<Vec<_>>(),
            pages(f, &m, Some("bulk1"), None, None, 7),
            "with many names matched"
        );
        assert_eq!(
            online.iter().filter(|n| n.starts_with("Bulk29")).cloned().collect::<Vec<_>>(),
            pages(f, &m, Some("bulk29"), None, None, 2),
            "with a few matched"
        );
        for r in f.reads.characters(&m, Some(RADIUM), None, true, None, None, None, 500).expect("the page").rows {
            assert_eq!(Some(Online { world: 3, world_name: Some("Three".to_string()) }), r.online, "{}", r.account);
        }
        assert_eq!(
            Vec::<ListedCharacter>::new(),
            f.reads.characters(&m, Some(KIMCHI), None, true, None, None, None, 10).expect("the page").rows,
            "none online in Kimchi"
        );
        assert_eq!(
            Some(true),
            field(field(field(&f.last_read(), "detail"), "args"), "online").as_bool(),
            "the read's row names the filter"
        );

        let order = staff_reads::character_columns(7).pick(None, None).expect("the order");
        let plan = explain(
            f,
            &format!("EXPLAIN ANALYZE {}", staff_reads::character_page(Match::All, false, true, &order, false)),
            &[P::Double(30.0), P::Short(radium), P::Int(101)],
        );
        println!("{plan}");
        assert!(plan.contains("game_sessions_held"), "{plan}");
        assert!(!plan.contains("Seq Scan on characters"), "{plan}");
    });
}

/// The stored character; its experience whole, the stored quarter points over 4 (397 stored is 99).
#[test]
fn the_stored_character() {
    test("staff reads test", |f| {
        let m = f.actor(3);
        let c = f.reads.character(&m, Some("Victim"), Some(RADIUM)).expect("the character");
        assert_eq!("Victim", c.account);
        assert_eq!(vec![Slot { item: 10, amount: 5, noted: Some(false), worn: Some(false) }], c.inventory);
        assert_eq!(vec![Skill { current: 7, max: 8, experience: 99 }], c.skills);
        assert_eq!(
            vec![Skill { current: 7, max: 8, experience: 99 }],
            f.reads.character_page(&m, Some("Victim"), Some(RADIUM)).expect("the page").state.expect("a state").skills
        );
        assert_eq!(vec![Slot { item: 995, amount: 1234, noted: Some(true), worn: None }], c.bank);
        assert_eq!(120, c.x);
        assert_eq!(Refusal::NotFound, kind_of(f.reads.character(&m, Some("Other"), Some(KIMCHI))));
    });
}
