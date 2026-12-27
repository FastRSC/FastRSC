//! `fastrsc.backbone.admin.StaffReads`: what staff look up, for the staff pages (the website's `/api/staff/*`), with
//! no HTTP in it: each read takes the [`StaffActor`] its session resolved to, refuses ([`Refusal::Forbidden`]) below
//! the capability it needs under the deployment's rules ([`staff_rule_rows`], read at every call), and passes every
//! address and private message through [`StaffView`], the one place that decides what a group sees.
//!
//! Every call is audited: one `staff_actions` row ([`ACTION`]) a call, whatever its outcome, with the issuer's
//! account from the session, the account looked at where there is one, and in `detail` the read, its arguments, its
//! counts, the session and the request's address; a refusal and a failure are recorded too. A read's answer is given
//! only once its row is written. A log search, which streams, writes its row before its first line and completes it
//! with its counts at its end.
//!
//! Log searches run on a pool of their own (`logs`: a replica's where the deployment has one), each day's statement
//! bounded by `log_timeout`, and never retried, since a retry would give lines twice. No read holds a connection of
//! one pool while it takes another's, so `logs` may be the deployment's own pool.
//!
//! A log cursor is its line's second, chunk and place in the chunk. A day's chunks are packed again when it closes
//! (`Partitions`), which gives them new ids, so a search continued across its day's close may miss or repeat lines
//! of its cursor's second.

use crate::accounts::{self, Accounts, Clock, Error, Refusal, Refused};
use crate::filter_words;
use crate::ip_bans;
use crate::json::{self, Value};
use crate::log_query::{self, LogQuery};
use crate::login_history_reads::{self, Filter, Range};
use crate::order::{self, Columns, Sorted, Type};
use crate::staff_actor::StaffActor;
use crate::staff_edits;
use crate::staff_rule_rows;
use crate::staff_view::{self, StaffView};
use crate::users;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::sql::{Conn, Fetch, P, SqlError, get};
use fastrsc_backbone::store::{account_rows, ip_sanctions, word_lists};
use fastrsc_java::map::{HashMap as JavaHashMap, HashSet as JavaHashSet};
use fastrsc_server::fault::Fault;
use fastrsc_server::persist::character_row::Appearance;
use fastrsc_server::player::word_filter::Kind as WordKind;
use fastrsc_server::staff::staff_rules::{self, Capability, StaffRules};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Weak};
use std::time::Duration;
use tokio_postgres::Row;

/// The staff row's action of every read.
pub const ACTION: &str = "staff_read";
pub const DAY: i64 = 86_400;
const MAX_PAGE: i32 = 500;
/// The routine rows: staff looking (a read, a user lookup) and website sessions opened and ended. The audit leaves
/// them out unless they are asked for.
pub const ROUTINE: [&str; 4] = [ACTION, "user_lookup", accounts::MAP_SESSION, "operator_session"];
/// The most actions the audit is filtered by at once.
pub const MAX_ACTIONS: usize = 100;
/// How long either side of a report its two characters' lines are its evidence.
pub const EVIDENCE_WS: i64 = 300;
/// How far before a report its two characters' trades with each other are looked for.
pub const EVIDENCE_TRADES_WS: i64 = 7 * DAY;
const EVIDENCE_LINES: i32 = 2_000;
const FETCH: i32 = 256;
/// How long one day's log search runs at most, where the host names no other.
pub const LOG_TIMEOUT: Duration = Duration::from_secs(30);

pub struct StaffReads {
    deployment: Deployment,
    db: Database,
    logs: Database,
    accounts: Weak<Accounts>,
    log_timeout: Duration,
    /// Kept as the Java class keeps it (StaffReads.java:75); no read consults it.
    #[allow(dead_code)]
    clock: Clock,
}

// ---- what the reads give ----

/// The world a session is held by, while that world is up with a fresh heartbeat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Online {
    pub world: i32,
    pub world_name: Option<String>,
}

/// A user's provider login as staff see it: its subject id only for those who hold [`Capability::Users`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginView {
    pub provider: String,
    pub subject: Option<String>,
    pub username: String,
    pub display_name: String,
    pub linked_ms: i64,
    pub last_used_ms: i64,
}

/// A former name of an account: when it was changed (epoch ms), by whom and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Former {
    pub name: Option<String>,
    pub changed_ms: i64,
    pub changed_by: Option<String>,
    pub reason: Option<String>,
}

/// A character as the player page shows it: its levels, where it is online or when it was last seen and on which
/// world; its tile for those who hold [`Capability::Character`], its last address for those who see addresses (each
/// none otherwise).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerCharacter {
    pub realm: String,
    pub total_level: i32,
    pub combat_level: i32,
    pub quest_points: i32,
    pub online: Option<Online>,
    pub last_seen_ms: i64,
    pub last_world: Option<i32>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub last_ip: Option<String>,
}

/// An account of the player's: its names, creation (its address for those who see addresses) and characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerAccount {
    pub name: String,
    pub created_ms: i64,
    pub creation_ip: Option<String>,
    pub former_names: Vec<Former>,
    pub characters: Vec<PlayerCharacter>,
}

/// A user as the player page shows it: its handle, rank, ban and mute ends (0 none, -1 for good, else epoch ms),
/// creation, online limit, logins and accounts, and whether it is a test login.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub handle: String,
    pub label: String,
    pub rank: i32,
    pub group_name: String,
    pub banned_until: i64,
    pub mute_expires: i64,
    pub global_mute: i64,
    pub created_ms: i64,
    pub online_limit: users::OnlineLimit,
    pub logins: Vec<LoginView>,
    pub accounts: Vec<PlayerAccount>,
    pub test: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterView {
    pub realm: String,
    pub id: i64,
    pub last_login_ws: i64,
    pub last_ip: Option<String>,
}

/// An account's page: its rank, sanctions' ends (ms, -1 for good, 0 none), creation, the live worlds holding its
/// sessions (one a realm), names, imports, characters.
#[derive(Clone, Debug, PartialEq)]
pub struct AccountView {
    pub id: i64,
    pub name: String,
    pub group: i32,
    pub group_name: String,
    pub banned_until_ms: i64,
    pub mute_expires_ms: i64,
    pub global_mute_ms: i64,
    pub created_ws: i64,
    pub creation_ip: Option<String>,
    pub online: Vec<Online>,
    pub characters: Vec<CharacterView>,
    pub former_names: Vec<accounts::FormerName>,
    pub imports: Vec<accounts::Import>,
}

/// A container's slot; `noted` none where the record does not say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub item: i32,
    pub amount: i64,
    pub noted: Option<bool>,
    pub worn: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equipped {
    pub slot: i32,
    pub item: i32,
    pub amount: i64,
    pub noted: bool,
}

/// A skill's levels and its whole experience: the stored quarter points over 4.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub current: i32,
    pub max: i32,
    pub experience: i64,
}

impl Skill {
    fn stored(current: i32, max: i32, quarter_points: i64) -> Skill {
        Skill { current, max, experience: quarter_points / 4 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quest {
    pub id: i32,
    pub stage: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kills {
    pub npc: i32,
    pub count: i32,
}

/// A character as its last save stored it, its save's time `saved_at_ms` (0 never saved).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredCharacter {
    pub account: String,
    pub realm: String,
    pub x: i32,
    pub y: i32,
    pub fatigue: i32,
    pub quest_points: i32,
    pub combat_style: i32,
    pub inventory: Vec<Slot>,
    pub equipment: Vec<Equipped>,
    pub bank: Vec<Slot>,
    pub skills: Vec<Skill>,
    pub quests: Vec<Quest>,
    pub kills: Vec<Kills>,
    pub saved_at_ms: i64,
    pub last_login_ws: i64,
    pub last_ip: Option<String>,
}

/// Who a character is: its account, realm, user (handle, label, rank), iron man row (none where none is kept), when
/// made, last logged in and last logged out (epoch ms, 0 never), the world it is online on or none and the last it
/// was on, its levels, and its creation and last addresses for those who see addresses (none otherwise).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterIdentity {
    pub account: String,
    pub realm: String,
    pub user: Option<String>,
    pub label: Option<String>,
    pub rank: i32,
    pub group_name: String,
    pub iron_mode: Option<i32>,
    pub iron_restriction: Option<i32>,
    pub iron_hc_death: Option<i32>,
    pub created_ms: i64,
    pub last_login_ms: i64,
    pub last_logout_ms: i64,
    pub online: Option<Online>,
    pub last_world: Option<i32>,
    pub combat_level: i32,
    pub total_level: i32,
    pub creation_ip: Option<String>,
    pub last_ip: Option<String>,
}

/// A cache key, its value's type (`int`, `string`, `boolean`, `long`) and its value as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheEntry {
    pub key: String,
    pub r#type: String,
    pub value: Option<String>,
}

/// A bank preset: its inventory and its equipment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub preset: i32,
    pub inventory: Vec<Slot>,
    pub equipment: Vec<Equipped>,
}

/// The four privacy settings as the client sends them (0 off).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Privacy {
    pub block_chat: i32,
    pub block_private: i32,
    pub block_trade: i32,
    pub block_duel: i32,
}

/// What a character's last save stored, at `saved_at_ms` (0 never saved).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterState {
    pub x: i32,
    pub y: i32,
    pub fatigue: i32,
    pub quest_points: i32,
    pub combat_style: i32,
    pub inventory: Vec<Slot>,
    pub equipment: Vec<Equipped>,
    pub bank: Vec<Slot>,
    pub presets: Vec<Preset>,
    pub skills: Vec<Skill>,
    pub quests: Vec<Quest>,
    pub kills: Vec<Kills>,
    pub pk_kills: i32,
    pub pk_deaths: i32,
    pub npc_kills: i32,
    pub cache: Vec<CacheEntry>,
    pub privacy: Privacy,
    pub saved_at_ms: i64,
    pub appearance: Appearance,
}

/// A character's page: who it is, and what it holds for those who read characters (none otherwise).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterPage {
    pub identity: CharacterIdentity,
    pub state: Option<CharacterState>,
}

/// An item passed between two characters (`handovers`): when, on which world, whether this character gave it or
/// took it, the other character by its account's name, the item, and why (`trade`, `take` and so on).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handover {
    pub at_ms: i64,
    pub world: i32,
    pub gave: bool,
    pub other: Option<String>,
    pub item: i32,
    pub noted: bool,
    pub amount: i64,
    pub cause: Option<String>,
}

/// A staff row, the account it is about by its name now, its detail as the reader may see it, a user's id in it
/// given as the user's handle and a character's left out ([`named`]), and the handles of the user it is about and of
/// its issuer's user.
#[derive(Clone, Debug, PartialEq)]
pub struct StaffRow {
    pub id: i64,
    pub at_ms: i64,
    pub world: i32,
    pub account_id: Option<i64>,
    pub account: Option<String>,
    pub version: Option<i64>,
    pub issuer: Option<String>,
    pub issuer_id: Option<i64>,
    pub action: Option<String>,
    pub detail: Option<Value>,
    pub cursor: String,
    pub user_id: Option<i64>,
    pub issuer_user_id: Option<i64>,
    pub user: Option<String>,
    pub issuer_user: Option<String>,
}

/// A page of rows, newest first, and the cursor of the next, none after the last.
#[derive(Clone, Debug, PartialEq)]
pub struct Page<T> {
    pub rows: Vec<T>,
    pub next: Option<String>,
}

/// A character of a realm's list: its account, its user by handle and label and the user's rank, its combat level,
/// when it was made and last logged in (epoch ms; 0 never), the world it is online on, or none, the world of its last
/// session (none for none), its last address for those who see addresses (none otherwise), and the former name the
/// filter matched where its name did not (none otherwise).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedCharacter {
    pub account: String,
    pub user: Option<String>,
    pub label: Option<String>,
    pub rank: i32,
    pub group_name: String,
    pub combat_level: i32,
    pub created_ms: i64,
    pub last_login_ms: i64,
    pub online: Option<Online>,
    pub last_world: Option<i32>,
    pub last_ip: Option<String>,
    pub former_name: Option<String>,
}

/// A row of the logins' list: a provider login, its provider and names, its user by handle and label, when linked
/// and last used; or a test login, which has none of those, its provider and names empty, made for linked and never
/// used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedLogin {
    pub provider: Option<String>,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub user: Option<String>,
    pub label: Option<String>,
    pub linked_ms: i64,
    pub last_used_ms: i64,
    pub test: bool,
}

/// Upstream's report row, with the two characters' accounts' names now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub id: i64,
    pub at_ws: i64,
    pub world: i32,
    pub reporter: Option<i64>,
    pub reporter_name: Option<String>,
    pub reporter_account: Option<String>,
    pub reported: Option<i64>,
    pub reported_name: Option<String>,
    pub reported_account: Option<String>,
    pub reason: i32,
    pub chatlog: Option<String>,
    pub reporter_x: Option<i32>,
    pub reporter_y: Option<i32>,
    pub reported_x: Option<i32>,
    pub reported_y: Option<i32>,
    pub suggests_or_mutes: Option<bool>,
    pub tried_apply_action: Option<bool>,
}

/// A report with its evidence: both characters' lines [`EVIDENCE_WS`] either side of it, their trades with each
/// other in the [`EVIDENCE_TRADES_WS`] before it, and the reported account's staff rows.
#[derive(Clone, Debug, PartialEq)]
pub struct ReportView {
    pub report: Report,
    pub lines: Vec<LogLine>,
    pub trades: Vec<LogLine>,
    pub sanctions: Vec<StaffRow>,
}

/// A trade's item as the log has it: the log keeps no noted flag, so `noted` is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeItem {
    pub id: i32,
    pub amount: i64,
    pub noted: Option<bool>,
}

/// A game log line: its kind (`global` for global chat), its characters with their accounts' names now, its detail
/// as the reader may see it (a trade's items taken out into the two lists), and the cursor that continues a search
/// after it.
#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub at_ws: i64,
    pub world: i32,
    pub kind: String,
    pub actor: Option<i64>,
    pub actor_name: Option<String>,
    pub target: Option<i64>,
    pub target_name: Option<String>,
    pub message: Option<String>,
    pub detail: Option<Value>,
    pub actor_items: Option<Vec<TradeItem>>,
    pub target_items: Option<Vec<TradeItem>>,
    pub cursor: String,
}

/// Where a log search's lines go, newest first; [`LogSink::line`] false stops the search.
pub trait LogSink {
    /// The search reached the UTC day starting at `day_ws`.
    fn day(&mut self, _day_ws: i64) {}

    fn line(&mut self, line: LogLine) -> bool;
}

impl<F: FnMut(LogLine) -> bool> LogSink for F {
    fn line(&mut self, line: LogLine) -> bool {
        self(line)
    }
}

/// How a log search ended: its lines and days, and the cursor that continues it (none when it reached its start);
/// `cancelled` when the sink stopped it, `timed_out` when a day's statement ran past the timeout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogResult {
    pub lines: i32,
    pub days: i32,
    pub cursor: Option<String>,
    pub cancelled: bool,
    pub timed_out: bool,
}

// ---- the audit ----

/// What a read's staff row records, filled in as the read goes.
pub(crate) struct Audit {
    detail: Value,
    account: Option<i64>,
    user: Option<i64>,
}

impl Audit {
    fn new(op: &str, args: Value) -> Audit {
        Audit { detail: Value::map().with("op", op).with("args", args), account: None, user: None }
    }

    fn account(&mut self, id: i64) -> &mut Audit {
        if self.account.is_none() {
            self.account = Some(id);
        }
        self
    }

    fn user(&mut self, id: i64) -> &mut Audit {
        if self.user.is_none() {
            self.user = Some(id);
        }
        self
    }

    fn rows(&mut self, n: usize) -> &mut Audit {
        self.put("rows", n as i64)
    }

    fn put(&mut self, k: &str, value: impl Into<Value>) -> &mut Audit {
        self.detail.put(k, value.into());
        self
    }

    fn refused(&mut self, e: &Refused) {
        let k = if e.kind() == Refusal::Forbidden { "refused" } else { "error" };
        self.detail.put(k, Value::from(e.kind().name().to_lowercase()));
    }

    /// `audit.put("failed", e.getClass().getSimpleName())`.
    fn failed(&mut self, e: &Error) {
        self.put("failed", simple_name(e));
    }
}

/// The simple name of the class `e` is in the Java class's.
fn simple_name(e: &Error) -> String {
    let class = match e {
        Error::Refused(_) => "fastrsc.backbone.admin.Accounts$Refused",
        Error::Sql(_) => "fastrsc.backbone.Database$DatabaseException",
        Error::Store(s) => s.exception(),
        Error::Thrown(f) => f.exception,
        Error::Hosted(_) => "fastrsc.backbone.admin.HostedRefused",
    };
    class.rsplit(['.', '$']).next().unwrap_or(class).to_string()
}

/// A read's arguments as its staff row records them, before they are checked: a long text cut at 200 characters.
fn args(kv: Vec<(&str, Value)>) -> Value {
    let mut m = Value::map();
    for (k, v) in kv {
        match v {
            Value::Null => {}
            Value::Str(s) => {
                let units: Vec<u16> = s.encode_utf16().collect();
                m.put(k, if units.len() > 200 { Value::Str(cut(&units[..200])) } else { Value::Str(s) });
            }
            other => m.put(k, other),
        }
    }
    m
}

/// `s.substring(0, 200)` as the row's text reaches Postgres: a surrogate pair cut in two leaves its high half alone,
/// which the driver's UTF-8 encoding writes as `?`.
fn cut(units: &[u16]) -> String {
    match units.last() {
        Some(u) if (0xd800..0xdc00).contains(u) => format!("{}?", String::from_utf16_lossy(&units[..units.len() - 1])),
        _ => String::from_utf16_lossy(units),
    }
}

// ---- the orders ----

/// The handovers' orders, over each side's rows (`x`): when (its first), which way, the other character's account,
/// the item (by id), the amount, the cause and the world; then the row's time and its pairing, item and giver.
pub static HANDOVERS: LazyLock<Columns> = LazyLock::new(|| {
    Columns::of(
        "when",
        vec![
            order::key("x.at", Type::Time),
            order::key("x.pairing", Type::Long),
            order::key("x.item_id", Type::Long),
            order::key("x.giver", Type::Long),
        ],
        vec![
            order::column("when", true, vec![order::key("x.at", Type::Time)]),
            order::column("gave", true, vec![order::key("x.gave", Type::Bool)]),
            order::column("with", false, vec![order::or_empty("lower(x.other)", Type::Text)]),
            order::column("item", false, vec![order::key("x.item_id", Type::Long)]),
            order::column("amount", true, vec![order::key("x.amount", Type::Long)]),
            order::column("cause", false, vec![order::key("x.cause", Type::Text)]),
            order::column("world", false, vec![order::key("x.world", Type::Long)]),
        ],
    )
});

/// The orders of the logins' list: by when each was linked, newest first, until another is asked for; by its name as
/// the page shows it, the display name or else the username.
pub static LOGINS: LazyLock<Columns> = LazyLock::new(|| {
    Columns::of(
        "created",
        vec![order::key("l.id", Type::Long)],
        vec![
            order::column("provider", false, vec![order::key("l.provider", Type::Text)]),
            order::column(
                "login",
                false,
                vec![order::or_empty(
                    "nullif(lower(coalesce(nullif(l.display_name, ''), l.username)), '')",
                    Type::Text,
                )],
            ),
            order::column("user", false, vec![order::key("lower(u.label)", Type::Text)]),
            order::column("created", true, vec![order::key("l.linked_ms", Type::Long)]),
            order::column("used", true, vec![order::key("l.last_used_ms", Type::Long)]),
        ],
    )
});

/// A list of staff rows' orders: by when, newest first, until another is asked for.
pub static STAFF_ROWS: LazyLock<Columns> = LazyLock::new(|| {
    Columns::of(
        "when",
        vec![order::key("s.id", Type::Long)],
        vec![
            order::column("when", true, vec![order::key("s.at", Type::Time)]),
            order::column("action", false, vec![order::key("s.action", Type::Text)]),
            order::column("by", false, vec![order::or_empty("lower(s.issuer)", Type::Text)]),
            order::column("account", false, vec![order::or_empty("lower(a.username)", Type::Text)]),
            order::column("world", false, vec![order::or_empty("nullif(s.world, 0)", Type::Long)]),
        ],
    )
});

/// The orders of a realm's characters under its combat level `mask`: by when the account was made, newest first,
/// until another is asked for; by world, those online by the world they are on, then those offline by the world of
/// their last session, then those never online, each by name; by address (for those who see addresses alone) as
/// `inet` orders them, one that is not an address empty. A character was made with its account, so the account's id
/// is the tiebreak.
pub fn character_columns(mask: i32) -> Columns {
    Columns::of(
        "created",
        vec![order::key("a.id", Type::Long)],
        vec![
            order::column("account", false, vec![order::key("lower(a.username)", Type::Text)]),
            order::column("user", false, vec![order::key("lower(u.label)", Type::Text)]),
            order::column("rank", false, vec![order::key("u.rank", Type::Long)]),
            order::column("combat", true, vec![order::key(&users::combat_level_sql("ch.skill_max", mask), Type::Long)]),
            order::column("created", true, vec![order::key("a.created_ws", Type::Long)]),
            order::column("login", true, vec![order::key("ch.last_login_ws", Type::Long)]),
            order::column(
                "world",
                false,
                vec![
                    order::key(
                        "CASE WHEN w.number IS NOT NULL THEN 0 WHEN lw.world IS NOT NULL THEN 1 ELSE 2 END",
                        Type::Long,
                    ),
                    order::key("coalesce(w.number, lw.world, 0)", Type::Long),
                    order::key("lower(a.username)", Type::Text),
                ],
            ),
            order::column(
                "ip",
                false,
                vec![order::or_empty(
                    "CASE WHEN pg_input_is_valid(ch.last_ip, 'inet') THEN ch.last_ip::inet END",
                    Type::Inet,
                )],
            ),
        ],
    )
}

/// Up to this many accounts matched, a page of their characters is taken by account; past it, by walking the realm's.
pub const FEW_ACCOUNTS: i32 = 1_000;

/// How a page of [`StaffReads::characters`] finds its rows: every character, those of a few accounts, or of many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    All,
    Few,
    Many,
}

/// The statement of a page of [`StaffReads::characters`] in `order`: its binds, in order, the name's pattern twice
/// unless [`Match::All`] (the former name shown), the accounts matched where [`Match::Few`], the session expiry's
/// seconds, the realm, the name's pattern twice and the address twice where `by_ip` where [`Match::Many`], the
/// cursor's values where `after`, and the rows wanted. A few accounts' characters are taken by `characters
/// (account_id, realm)` and sorted. Every character's, or many accounts', by when the account was made are walked
/// from the end of `accounts_created`, each account's character in the realm found by `characters (account_id,
/// realm)`, stopping at the page's last; in another order, all are read and sorted. The planner cannot tell how many
/// accounts a filter matches, so the count picks the statement. A character is online where its account's session is
/// held by a live world of its realm, as `Users` counts it; its last session's world is `character_last_world`'s.
/// Where `online`, the same joins are inner, so the rows are those the row's world says are online, found from the
/// realm's live worlds by `game_sessions_held` and sorted.
pub fn character_page(m: Match, by_ip: bool, online: bool, order: &Sorted, after: bool) -> String {
    let join = if online { " JOIN" } else { " LEFT JOIN" };
    format!(
        "SELECT a.id, a.created_ws, a.username, u.handle, u.label, u.rank, ch.skill_max, ch.last_login_ws, ch.last_ip, w.number, w.name, {}, lw.world{}{} JOIN accounts a ON a.id = ch.account_id JOIN users u ON u.id = a.user_id{join} game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm{}{join} worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance AND w.heartbeat > now() - make_interval(secs => ?) AND ch.holder <> 0 LEFT JOIN character_last_world lw ON lw.character_id = ch.id WHERE ch.realm = ?{}{}{} LIMIT ?",
        if m == Match::All {
            "NULL"
        } else {
            "CASE WHEN lower(a.username) LIKE ? ESCAPE '\\' THEN NULL ELSE (SELECT f.former_name FROM account_former_names f WHERE f.account_id = a.id AND lower(f.former_name) LIKE ? ESCAPE '\\' ORDER BY f.ord DESC LIMIT 1) END"
        },
        order.select(),
        if m == Match::Few {
            " FROM unnest(?::bigint[]) m(id) JOIN characters ch ON ch.account_id = m.id"
        } else {
            " FROM characters ch"
        },
        if online { " AND s.world IS NOT NULL" } else { "" },
        if m == Match::Many {
            format!(
                " AND (lower(a.username) LIKE ? ESCAPE '\\' OR a.id IN (SELECT account_id FROM account_former_names WHERE lower(former_name) LIKE ? ESCAPE '\\'){})",
                if by_ip {
                    " OR a.creation_ip = ? OR a.id IN (SELECT account_id FROM characters WHERE last_ip = ?)"
                } else {
                    ""
                }
            )
        } else {
            String::new()
        },
        if after { format!(" AND {}", order.after()) } else { String::new() },
        order.order_by(),
    )
}

/// A cache value's type by its stored number (`characters.cache_type`).
const CACHE_TYPES: [&str; 4] = ["int", "string", "boolean", "long"];

/// How a staff row names a user deleted since it was written.
pub const DELETED: &str = "deleted";

/// A staff row's detail keys that hold a user's id, or a list of them: a number, or its digits as text.
const USER_KEYS: [&str; 4] = ["user", "from_user", "to_user", "found"];
/// A staff row's detail keys that hold an account's id as a number; as text they hold its name.
const ACCOUNT_KEYS: [&str; 1] = ["account"];
/// A staff row's detail keys that hold a character's or another row's id, a read's cursor, which holds a row's id,
/// an edit's or an auction op's request id, a website session's id, or a provider's id of a person (a Discord user
/// id): the row names the account and the issuer already, and a login by its username ([`login_names`]).
const ROW_KEYS: [&str; 8] =
    ["staff_character", "affected_character", "character", "id", "cursor", "request", "session", "subject"];
/// A read's cursor as some reads' rows hold it: left out where it holds no object, an edit's `before` being one.
const OLD_CURSOR: &str = "before";

/// Which keys [`ids_in`] reads: `keys == USER_KEYS` or `ACCOUNT_KEYS`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keys {
    User,
    Account,
}

impl Keys {
    fn contains(self, k: &str) -> bool {
        match self {
            Keys::User => USER_KEYS.contains(&k),
            Keys::Account => ACCOUNT_KEYS.contains(&k),
        }
    }
}

/// A log search resolved to characters and worlds: none for no bound, an empty list for one nothing matches.
#[derive(Clone, Debug)]
struct Search {
    from_ws: i64,
    to_ws: i64,
    actors: Option<Vec<i64>>,
    targets: Option<Vec<i64>>,
    party: Option<Vec<i64>>,
    kinds: Vec<String>,
    worlds: Option<Vec<i32>>,
    text: Option<String>,
    cursor: Option<String>,
}

impl Search {
    /// The log kinds searched, those asked (all when none are) that the reader may see.
    fn kinds(&self, v: &StaffView) -> Vec<String> {
        let asked: Vec<String> = if self.kinds.is_empty() {
            log_query::KINDS.iter().map(|k| k.to_string()).collect()
        } else {
            self.kinds.clone()
        };
        let global = Value::map().with("receiver", staff_view::GLOBAL);
        let mut out: Vec<String> = Vec::new();
        for k in asked {
            let may = match k.as_str() {
                "global" => v.line("private", Some(&global)),
                "private" => v.line("private", None),
                other => v.line(other, None),
            };
            if may && !out.contains(&k) {
                out.push(k);
            }
        }
        out
    }
}

/// One day's statement and its binds.
struct Day {
    sql: String,
    binds: Vec<P>,
}

/// How far a log search has gone: what a timed-out day answers with.
#[derive(Default)]
struct Ran {
    lines: i32,
    days: i32,
    last: Option<String>,
}

impl StaffReads {
    /// `logs`: the log searches' pool, a replica's or a pool of their own on the deployment's database
    /// (`Database::reader`); `log_timeout`: how long one day's search may run; `clock`: epoch milliseconds.
    pub fn new(
        deployment: Deployment,
        accounts: Weak<Accounts>,
        logs: Database,
        log_timeout: Duration,
        clock: Clock,
    ) -> StaffReads {
        let db = deployment.db().clone();
        StaffReads { deployment, db, logs, accounts, log_timeout, clock }
    }

    fn accounts(&self) -> Arc<Accounts> {
        self.accounts.upgrade().expect("the accounts outlive their staff reads")
    }

    fn expiry_secs(&self) -> f64 {
        self.deployment.expiry().as_millis() as i64 as f64 / 1000.0
    }

    // ---- the reads ----

    /// A player: the user whose handle is `user`, or the user of the account named `account`, with its logins and
    /// its accounts and their characters.
    pub fn player(&self, a: &StaffActor, account: Option<&str>, user: Option<&str>) -> Result<Player, Error> {
        let accounts = self.accounts();
        self.read(a, "player", Capability::Account, args(vec![("account", account.into()), ("by_handle", user.into())]), |c, v, audit| {
            let id = match user {
                Some(_) => user_by_handle(c, user)?,
                None => {
                    let acc = account_id(c, &arg("account", account)?)?;
                    audit.account(acc);
                    let found = c.query("SELECT user_id FROM accounts WHERE id = ?", &[P::Long(acc)])?;
                    get::long(first(&found)?, 1)?
                }
            };
            let u = accounts.users().user_in(c, id)?;
            audit.user(id);
            let mut creation_ip: HashMap<i64, Option<String>> = HashMap::new();
            let mut former: HashMap<i64, Vec<Former>> = HashMap::new();
            let mut place: HashMap<i64, (i32, i32, Option<String>)> = HashMap::new();
            for rs in c.query(
                "SELECT a.id, a.creation_ip, ch.id, ch.x, ch.y, ch.last_ip FROM accounts a LEFT JOIN characters ch ON ch.account_id = a.id WHERE a.user_id = ?",
                &[P::Long(id)],
            )? {
                creation_ip.insert(get::long(&rs, 1)?, get::opt_string(&rs, 2)?);
                if !get::is_null(&rs, 3)? {
                    place.insert(get::long(&rs, 3)?, (get::int(&rs, 4)?, get::int(&rs, 5)?, get::opt_string(&rs, 6)?));
                }
            }
            for rs in c.query(
                "SELECT f.account_id, f.former_name, f.changed_ws, f.changed_by, f.reason FROM account_former_names f JOIN accounts a ON a.id = f.account_id WHERE a.user_id = ? ORDER BY f.account_id, f.ord",
                &[P::Long(id)],
            )? {
                former.entry(get::long(&rs, 1)?).or_default().push(Former {
                    name: get::opt_string(&rs, 2)?,
                    changed_ms: get::long(&rs, 3)? * 1000,
                    changed_by: get::opt_string(&rs, 4)?,
                    reason: get::opt_string(&rs, 5)?,
                });
            }
            let tiles = v.allows(Capability::Character);
            let mut owned = Vec::new();
            for o in &u.accounts {
                let mut characters = Vec::new();
                for ch in &o.characters {
                    let w = place.get(&ch.id);
                    characters.push(PlayerCharacter {
                        realm: ch.realm.clone(),
                        total_level: ch.total_level,
                        combat_level: ch.combat_level,
                        quest_points: ch.quest_points,
                        online: ch.online.as_ref().map(|o| Online { world: o.world, world_name: Some(o.world_name.clone()) }),
                        last_seen_ms: ch.last_seen_ms,
                        last_world: ch.last_world,
                        x: w.filter(|_| tiles).map(|w| w.0),
                        y: w.filter(|_| tiles).map(|w| w.1),
                        last_ip: w.and_then(|w| v.ip(w.2.clone())),
                    });
                }
                owned.push(PlayerAccount {
                    name: o.name.clone(),
                    created_ms: o.created_ms,
                    creation_ip: v.ip(creation_ip.get(&o.id).cloned().flatten()),
                    former_names: former.get(&o.id).cloned().unwrap_or_default(),
                    characters,
                });
            }
            audit.rows(1).put("accounts", owned.len() as i64);
            Ok(Player {
                handle: u.handle.clone(),
                label: u.label.clone(),
                rank: u.rank,
                group_name: u.group_name.clone(),
                banned_until: u.banned_until,
                mute_expires: u.mute_expires,
                global_mute: u.global_mute,
                created_ms: u.created_ms,
                online_limit: u.online_limit.clone(),
                logins: logins(c, v, id)?,
                accounts: owned,
                test: u.test,
            })
        })
    }

    /// The staff rows about the user or any of its accounts, newest first: its sanctions, account changes and staff
    /// commands; staff lookups ([`ACTION`], `user_lookup`) left out.
    pub fn activity(
        &self,
        a: &StaffActor,
        handle: Option<&str>,
        sort: Option<&str>,
        desc: Option<bool>,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<Page<StaffRow>, Error> {
        let n = limit.clamp(1, MAX_PAGE);
        let args = args(vec![
            ("by_handle", handle.into()),
            ("sort", sort.into()),
            ("desc", desc.into()),
            ("cursor", cursor.into()),
            ("limit", Value::Long(i64::from(n))),
        ]);
        self.read(a, "player_activity", Capability::History, args, |c, v, audit| {
            let order = STAFF_ROWS.pick(sort, desc)?;
            let user = user_by_handle(c, handle)?;
            audit.user(user);
            // The accounts bound as values, so each side of the OR is an index's and the planner sees how few rows
            // match.
            let mut owned = Vec::new();
            for rs in c.query("SELECT id FROM accounts WHERE user_id = ?", &[P::Long(user)])? {
                owned.push(get::long(&rs, 1)?);
            }
            let page = staff_rows(
                c,
                v,
                &format!("(s.user_id = ? OR s.account_id = ANY (?)) AND s.action NOT IN ('{ACTION}', 'user_lookup')"),
                vec![P::Long(user), P::Longs(owned)],
                &order,
                cursor,
                n,
            )?;
            audit.rows(page.rows.len());
            Ok(page)
        })
    }

    /// The user's game sessions, every account's, newest first until another order is asked for
    /// ([`login_history_reads::USER_SESSIONS`]; by address for those who see addresses alone): the player page's tab.
    pub fn user_sessions(
        &self,
        a: &StaffActor,
        handle: Option<&str>,
        sort: Option<&str>,
        desc: Option<bool>,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<login_history_reads::Page, Error> {
        let args = args(vec![
            ("by_handle", handle.into()),
            ("sort", sort.into()),
            ("desc", desc.into()),
            ("cursor", cursor.into()),
            ("limit", Value::Long(i64::from(limit))),
        ]);
        let accounts = self.accounts();
        self.call(
            a,
            "player_sessions",
            args,
            |v, audit| {
                let order = login_history_reads::USER_SESSIONS.pick_shown(sort, desc, |c| v.ips() || c != "ip")?;
                let user = accounts::snapshot(&self.db, |c| user_by_handle(c, handle))?;
                audit.user(user);
                page(audit, v, accounts.login_history().user_sessions(user, &order, cursor, limit, v.ips())?)
            },
            &[Capability::Sessions],
        )
    }

    /// An account's page.
    pub fn account(&self, a: &StaffActor, name: Option<&str>) -> Result<AccountView, Error> {
        let accounts = self.accounts();
        self.read(a, "account", Capability::Account, args(vec![("name", name.into())]), |c, v, audit| {
            let x = accounts.lookup_in(c, &arg("name", name)?)?;
            audit.account(x.id);
            let characters = x
                .characters
                .iter()
                .map(|ch| CharacterView {
                    realm: ch.realm.clone(),
                    id: ch.id,
                    last_login_ws: ch.last_login,
                    last_ip: v.ip(Some(ch.last_ip.clone())),
                })
                .collect();
            let online = x
                .sessions
                .iter()
                .filter(|o| o.live)
                .map(|o| Online { world: o.world, world_name: Some(o.world_name.clone()) })
                .collect();
            audit.rows(1);
            Ok(AccountView {
                id: x.id,
                name: x.username.clone(),
                group: x.group,
                group_name: x.group_name.clone(),
                banned_until_ms: x.banned_until,
                mute_expires_ms: x.mute_expires,
                global_mute_ms: x.global_mute,
                created_ws: x.created_at,
                creation_ip: v.ip(Some(x.creation_ip.clone())),
                online,
                characters,
                former_names: x.former_names.clone(),
                imports: x.imports.clone(),
            })
        })
    }

    /// The account's character in `realm` as its last save stored it.
    pub fn character(&self, a: &StaffActor, name: Option<&str>, realm: Option<&str>) -> Result<StoredCharacter, Error> {
        self.read(a, "character", Capability::Character, args(vec![("name", name.into()), ("realm", realm.into())]), |c, v, audit| {
            let found = c.query(
                "SELECT a.id, a.username, r.name, ch.id, ch.x, ch.y, ch.fatigue, ch.quest_points, ch.combat_style, ch.inv_item, ch.inv_amount, ch.inv_noted, ch.inv_worn, ch.eq_slot, ch.eq_item, ch.eq_amount, ch.eq_noted, ch.skill_cur, ch.skill_max, ch.skill_xp, ch.quest_id, ch.quest_stage, ch.kill_npc, ch.kill_count, coalesce((extract(epoch FROM ch.saved_at) * 1000)::bigint, 0), ch.last_login_ws, ch.last_ip, b.item, b.amount, b.noted FROM accounts a JOIN characters ch ON ch.account_id = a.id JOIN realms r ON r.id = ch.realm LEFT JOIN character_banks b ON b.character_id = ch.id WHERE lower(a.username) = lower(?) AND r.name = ?",
                &[P::str(&arg("name", name)?), P::str(&arg("realm", realm)?)],
            )?;
            let Some(rs) = found.first() else {
                return Err(not_found_character(name, realm));
            };
            audit.account(get::long(rs, 1)?);
            let inventory = slots(rs, 10, 11, Some(12), Some(13))?;
            let equipment = equipped(rs, 14, 15, 16, 17)?;
            let skills = skills(rs, 18, 19, &get::longs(rs, 20)?)?;
            let quests = zip2(&get::ints(rs, 21)?, &get::ints(rs, 22)?, |id, stage| Quest { id, stage })?;
            let kills = zip2(&get::ints(rs, 23)?, &get::ints(rs, 24)?, |npc, count| Kills { npc, count })?;
            let bank = slots(rs, 28, 29, Some(30), None)?;
            audit.rows(1);
            Ok(StoredCharacter {
                account: get::string(rs, 2)?,
                realm: get::string(rs, 3)?,
                x: get::int(rs, 5)?,
                y: get::int(rs, 6)?,
                fatigue: get::int(rs, 7)?,
                quest_points: get::int(rs, 8)?,
                combat_style: get::int(rs, 9)?,
                inventory,
                equipment,
                bank,
                skills,
                quests,
                kills,
                saved_at_ms: get::long(rs, 25)?,
                last_login_ws: get::long(rs, 26)?,
                last_ip: v.ip(get::opt_string(rs, 27)?),
            })
        })
    }

    /// A character's page, by its account's name and its realm: who it is ([`CharacterIdentity`], for those who
    /// hold [`Capability::Account`]), and for those who hold [`Capability::Character`] what its last save stored
    /// ([`CharacterState`]), else none.
    pub fn character_page(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        realm: Option<&str>,
    ) -> Result<CharacterPage, Error> {
        let accounts = self.accounts();
        let expiry = self.expiry_secs();
        self.read(a, "character_page", Capability::Account, args(vec![("name", name.into()), ("realm", realm.into())]), |c, v, audit| {
            let found = c.query(
                "SELECT a.id, a.username, r.name, ch.id, u.id, u.handle, u.label, u.rank, ch.iron_mode, ch.iron_restriction, ch.iron_hc_death, a.created_ws, a.creation_ip, ch.last_login_ws, ch.last_ip, w.number, w.name, l.logout_ms, l.world, ch.skill_max FROM accounts a JOIN characters ch ON ch.account_id = a.id JOIN realms r ON r.id = ch.realm LEFT JOIN users u ON u.id = a.user_id LEFT JOIN game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm LEFT JOIN worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance AND w.heartbeat > now() - make_interval(secs => ?) AND ch.holder <> 0 LEFT JOIN LATERAL (SELECT h.logout_ms, h.world FROM game_session_log h WHERE h.character_id = ch.id ORDER BY h.login_ms DESC LIMIT 1) l ON true WHERE lower(a.username) = lower(?) AND r.name = ?",
                &[P::Double(expiry), P::str(&arg("name", name)?), P::str(&arg("realm", realm)?)],
            )?;
            let Some(rs) = found.first() else {
                return Err(not_found_character(name, realm));
            };
            audit.account(get::long(rs, 1)?);
            if let Some(user) = get::opt_long(rs, 5)? {
                audit.user(user);
            }
            let character = get::long(rs, 4)?;
            let online = get::opt_int(rs, 16)?.map(|world| Online { world, world_name: None });
            let online = match online {
                Some(o) => Some(Online { world: o.world, world_name: get::opt_string(rs, 17)? }),
                None => None,
            };
            let logout = get::opt_long(rs, 18)?;
            let last = get::opt_int(rs, 19)?;
            let last_world = match &online {
                Some(o) => Some(o.world),
                None => last,
            };
            let max = get::ints(rs, 20)?;
            let total: i32 = max.iter().fold(0i32, |t, m| t.wrapping_add(*m));
            let rank = get::opt_int(rs, 8)?.unwrap_or(staff_rules::USER);
            let realm_name = get::string(rs, 3)?;
            let identity = CharacterIdentity {
                account: get::string(rs, 2)?,
                realm: realm_name.clone(),
                user: get::opt_string(rs, 6)?,
                label: get::opt_string(rs, 7)?,
                rank,
                group_name: group(rank),
                iron_mode: get::opt_int(rs, 9)?,
                iron_restriction: get::opt_int(rs, 10)?,
                iron_hc_death: get::opt_int(rs, 11)?,
                created_ms: get::long(rs, 12)? * 1000,
                last_login_ms: get::long(rs, 14)? * 1000,
                last_logout_ms: logout.unwrap_or(0),
                online,
                last_world,
                combat_level: accounts.users().combat_level(&realm_name, &max),
                total_level: total,
                creation_ip: v.ip(get::opt_string(rs, 13)?),
                last_ip: v.ip(get::opt_string(rs, 15)?),
            };
            let state = if v.allows(Capability::Character) { Some(state(c, character)?) } else { None };
            audit.rows(1);
            Ok(CharacterPage { identity, state })
        })
    }

    /// The items the character handed to or took from another character (`handovers`), newest first until another
    /// order is asked for: what, how many, which way, the other character by its account's name, why, where and when.
    #[allow(clippy::too_many_arguments)]
    pub fn handovers(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        realm: Option<&str>,
        sort: Option<&str>,
        desc: Option<bool>,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<Page<Handover>, Error> {
        let n = limit.clamp(1, MAX_PAGE);
        let args = args(vec![
            ("name", name.into()),
            ("realm", realm.into()),
            ("sort", sort.into()),
            ("desc", desc.into()),
            ("cursor", cursor.into()),
            ("limit", Value::Long(i64::from(n))),
        ]);
        self.read(a, "handovers", Capability::LogsPlay, args, |c, _v, audit| {
            let order = HANDOVERS.pick(sort, desc)?;
            let ids = character_of(c, name, realm)?;
            audit.account(ids[0]);
            let character = ids[1];
            let after = match cursor {
                Some(cursor) => Some(order.open(cursor)?),
                None => None,
            };
            let bound = format!(
                "{}{} LIMIT ?",
                if after.is_none() { String::new() } else { format!(" WHERE {}", order.after()) },
                order.order_by()
            );
            // Each side its own page in the order, the other character's name with it, so that its index serves it;
            // the two then merged into the page.
            let side = |gave: &str, other: &str, this: &str| {
                format!(
                    "SELECT * FROM (SELECT h.at, h.world, h.pairing, h.giver, h.taker, h.item_id, h.noted, h.amount, h.cause, {gave} AS gave, oa.username AS other FROM handovers h LEFT JOIN characters oc ON oc.id = h.{other} LEFT JOIN accounts oa ON oa.id = oc.account_id WHERE h.{this} = ?) x{bound}"
                )
            };
            let sql = format!(
                "SELECT x.at, x.world, x.item_id, x.noted, x.amount, x.cause, x.gave, x.other{} FROM (({}) UNION ALL ({})) x{bound}",
                order.select(),
                side("true", "taker", "giver"),
                side("false", "giver", "taker"),
            );
            let mut p = Vec::new();
            for s in 0..3 {
                if s < 2 {
                    p.push(P::Long(character));
                }
                if let Some(after) = &after {
                    order.bind(&mut p, after);
                }
                p.push(P::Int(n + 1));
            }
            let mut out = Vec::new();
            let mut next = None;
            let mut last: Option<Vec<Value>> = None;
            for rs in c.query(&sql, &p)? {
                if out.len() == n as usize {
                    next = Some(order.cursor(last.as_deref().unwrap_or(&[])));
                    break;
                }
                last = Some(order.read(&rs, 9)?);
                out.push(Handover {
                    at_ms: timestamp_ms(&rs, 1)?,
                    world: get::int(&rs, 2)?,
                    gave: get::bool(&rs, 7)?,
                    other: get::opt_string(&rs, 8)?,
                    item: get::int(&rs, 3)?,
                    noted: get::bool(&rs, 4)?,
                    amount: get::long(&rs, 5)?,
                    cause: get::opt_string(&rs, 6)?,
                });
            }
            audit.rows(out.len());
            Ok(Page { rows: out, next })
        })
    }

    /// The character's game sessions, newest first: when, where and how long, how they ended and with what client;
    /// the address for those who see addresses.
    #[allow(clippy::too_many_arguments)]
    pub fn character_sessions(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        realm: Option<&str>,
        sort: Option<&str>,
        desc: Option<bool>,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<login_history_reads::Page, Error> {
        let n = limit.clamp(1, login_history_reads::MAX_LIMIT);
        let args = args(vec![
            ("name", name.into()),
            ("realm", realm.into()),
            ("sort", sort.into()),
            ("desc", desc.into()),
            ("cursor", cursor.into()),
            ("limit", Value::Long(i64::from(n))),
        ]);
        let accounts = self.accounts();
        self.call(
            a,
            "character_sessions",
            args,
            |v, audit| {
                let order = login_history_reads::USER_SESSIONS.pick_shown(sort, desc, |c| v.ips() || c != "ip")?;
                let ids = accounts::snapshot(&self.db, |c| character_of(c, name, realm))?;
                audit.account(ids[0]);
                page(audit, v, accounts.login_history().character_sessions(ids[1], &order, cursor, n, v.ips())?)
            },
            &[Capability::Sessions],
        )
    }

    /// The game log's lines the character is party to, newest first, of the kinds asked (all the reader may see when
    /// none are), from its making or the oldest day a search may reach, a page at a time.
    #[allow(clippy::too_many_arguments)]
    pub fn character_log(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        realm: Option<&str>,
        kinds: &BTreeSet<String>,
        cursor: Option<&str>,
        limit: i32,
        now_ws: i64,
    ) -> Result<Page<LogLine>, Error> {
        let made = accounts::snapshot(&self.db, |c| {
            let found = c.query(
                "SELECT a.created_ws FROM accounts a JOIN characters ch ON ch.account_id = a.id JOIN realms r ON r.id = ch.realm WHERE lower(a.username) = lower(?) AND r.name = ?",
                &[P::str(&arg("name", name)?), P::str(&arg("realm", realm)?)],
            )?;
            match found.first() {
                Some(rs) => Ok(Some(get::long(rs, 1)?)),
                None => Ok(None),
            }
        })?;
        let Some(made) = made else {
            // As a search for no such account answers: refused, with its staff row.
            let q = LogQuery::new(
                now_ws - DAY,
                now_ws + 1,
                None,
                None,
                name.map(str::to_string),
                kinds.clone(),
                BTreeSet::new(),
                realm.map(str::to_string),
                None,
                None,
                1,
            )?;
            self.logs(a, &q, &mut |_: LogLine| false)?;
            return Err(not_found_character(name, realm));
        };
        let from = (made - DAY).max(now_ws + 1 - log_query::MAX_DAYS * DAY);
        let mut lines = Vec::new();
        let n = limit.clamp(1, MAX_PAGE);
        let q = LogQuery::new(
            from.min(now_ws),
            now_ws + 1,
            None,
            None,
            name.map(str::to_string),
            kinds.clone(),
            BTreeSet::new(),
            realm.map(str::to_string),
            None,
            cursor.map(str::to_string),
            n,
        )?;
        let r = self.logs(a, &q, &mut |l: LogLine| {
            lines.push(l);
            true
        })?;
        let next = if (lines.len() as i32) < n { if r.timed_out { r.cursor } else { None } } else { r.cursor };
        Ok(Page { rows: lines, next })
    }

    /// The world the character is online on, for a page that follows it there as it plays (the world's feed then
    /// shows what it holds); none while it is online nowhere.
    pub fn character_online(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        realm: Option<&str>,
    ) -> Result<Option<Online>, Error> {
        let expiry = self.expiry_secs();
        self.read(a, "character_live", Capability::Character, args(vec![("name", name.into()), ("realm", realm.into())]), |c, _v, audit| {
            let ids = character_of(c, name, realm)?;
            audit.account(ids[0]);
            let found = c.query(
                "SELECT w.number, w.name FROM characters ch JOIN game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm JOIN worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance AND w.heartbeat > now() - make_interval(secs => ?) WHERE ch.id = ? AND ch.holder <> 0",
                &[P::Double(expiry), P::Long(ids[1])],
            )?;
            let online = match found.first() {
                Some(rs) => Some(Online { world: get::int(rs, 1)?, world_name: get::opt_string(rs, 2)? }),
                None => None,
            };
            audit.rows(usize::from(online.is_some()));
            Ok(online)
        })
    }

    /// The account's staff rows but staff reads, newest first until another order is asked for: its sanctions and
    /// account changes.
    pub fn history(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        sort: Option<&str>,
        desc: Option<bool>,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<Page<StaffRow>, Error> {
        let n = limit.clamp(1, MAX_PAGE);
        let args = args(vec![
            ("name", name.into()),
            ("sort", sort.into()),
            ("desc", desc.into()),
            ("cursor", cursor.into()),
            ("limit", Value::Long(i64::from(n))),
        ]);
        self.read(a, "history", Capability::History, args, |c, v, audit| {
            let order = STAFF_ROWS.pick(sort, desc)?;
            let account = account_id(c, &arg("name", name)?)?;
            audit.account(account);
            let page = staff_rows(
                c,
                v,
                &format!("s.account_id = ? AND s.action <> '{ACTION}'"),
                vec![P::Long(account)],
                &order,
                cursor,
                n,
            )?;
            audit.rows(page.rows.len());
            Ok(page)
        })
    }

    /// The staff audit: staff rows, newest first, by issuer, account, actions (a row of any of them; when none, every
    /// action but the [`ROUTINE`] ones, which `routine` adds) and time (epoch ms, `to_ms` not included), each
    /// optional. Below [`Capability::AuditAll`] a staff member sees their own rows alone, and naming another issuer is
    /// refused.
    #[allow(clippy::too_many_arguments)]
    pub fn actions(
        &self,
        a: &StaffActor,
        issuer: Option<&str>,
        account: Option<&str>,
        actions: Option<&[Option<String>]>,
        routine: bool,
        from_ms: Option<i64>,
        to_ms: Option<i64>,
        sort: Option<&str>,
        desc: Option<bool>,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<Page<StaffRow>, Error> {
        let n = limit.clamp(1, MAX_PAGE);
        let mut named: Vec<String> = Vec::new();
        for x in actions.unwrap_or(&[]).iter().flatten() {
            if !fastrsc_java::string::is_blank(x) {
                let s = fastrsc_java::string::strip(x).to_string();
                if !named.contains(&s) {
                    named.push(s);
                }
            }
        }
        if named.len() > MAX_ACTIONS {
            return accounts::refuse(Refusal::Rules, format!("at most {MAX_ACTIONS} actions"));
        }
        let args = args(vec![
            ("issuer", issuer.into()),
            ("account", account.into()),
            ("action", if named.is_empty() { Value::Null } else { Value::from(named.clone()) }),
            ("routine", if routine { Value::Bool(true) } else { Value::Null }),
            ("from_ms", from_ms.into()),
            ("to_ms", to_ms.into()),
            ("sort", sort.into()),
            ("desc", desc.into()),
            ("cursor", cursor.into()),
            ("limit", Value::Long(i64::from(n))),
        ]);
        self.read(a, "actions", Capability::AuditOwn, args, |c, v, audit| {
            let mut wheres: Vec<&str> = Vec::new();
            let mut binds: Vec<P> = Vec::new();
            let issuer_user = if v.allows(Capability::AuditAll) {
                match issuer {
                    None => None,
                    Some(i) => {
                        let id = account_id(c, i)?;
                        Some(user_of(c, id)?)
                    }
                }
            } else {
                if let Some(i) = issuer
                    && !fastrsc_java::string::equals_ignore_case(fastrsc_java::string::strip(i), a.name())
                {
                    v.require(Capability::AuditAll)?;
                }
                wheres.push("s.issuer_user_id = ?");
                binds.push(P::Long(a.user_id()));
                None
            };
            if let Some(u) = issuer_user {
                wheres.push("s.issuer_user_id = ?");
                binds.push(P::Long(u));
            }
            if let Some(account) = account {
                let id = account_id(c, account)?;
                audit.account(id);
                wheres.push("s.account_id = ?");
                binds.push(P::Long(id));
            }
            if !named.is_empty() {
                wheres.push("s.action = ANY (?)");
                binds.push(P::Texts(named.clone()));
            } else if !routine {
                wheres.push("s.action <> ALL (?)");
                binds.push(P::Texts(ROUTINE.iter().map(|r| r.to_string()).collect()));
            }
            if let Some(from) = from_ms {
                wheres.push("s.at >= to_timestamp(?::bigint / 1000.0)");
                binds.push(P::Long(from));
            }
            if let Some(to) = to_ms {
                wheres.push("s.at < to_timestamp(?::bigint / 1000.0)");
                binds.push(P::Long(to));
            }
            let w = if wheres.is_empty() { "true".to_string() } else { wheres.join(" AND ") };
            let page = staff_rows(c, v, &w, binds, &STAFF_ROWS.pick(sort, desc)?, cursor, n)?;
            audit.rows(page.rows.len());
            Ok(page)
        })
    }

    /// The actions the audit holds, each once, in order: what its action filter offers. Below
    /// [`Capability::AuditAll`] those of the caller's own rows alone.
    pub fn action_kinds(&self, a: &StaffActor) -> Result<Vec<String>, Error> {
        self.read(a, "action_kinds", Capability::AuditOwn, args(vec![]), |c, v, audit| {
            let all = v.allows(Capability::AuditAll);
            // Every action once from staff_actions_action (action, id): each step the next action past the last.
            let rows = if all {
                c.query(
                    "WITH RECURSIVE k(action) AS ((SELECT action FROM staff_actions ORDER BY action LIMIT 1) UNION ALL SELECT (SELECT s.action FROM staff_actions s WHERE s.action > k.action ORDER BY s.action LIMIT 1) FROM k WHERE k.action IS NOT NULL) SELECT action FROM k WHERE action IS NOT NULL",
                    &[],
                )?
            } else {
                c.query(
                    "SELECT DISTINCT action FROM staff_actions WHERE issuer_user_id = ? ORDER BY action",
                    &[P::Long(a.user_id())],
                )?
            };
            let mut out = Vec::new();
            for rs in rows {
                out.push(get::string(&rs, 1)?);
            }
            audit.rows(out.len());
            Ok(out)
        })
    }

    /// Every character of `realm`, newest made first; where `name` is given, those of the accounts whose name or a
    /// former name starts with it, and for those who see addresses, of those made from it or with a character last
    /// logged in from it, where it is an address; where `online_now`, those online now alone. Addresses for those who
    /// see addresses alone.
    #[allow(clippy::too_many_arguments)]
    pub fn characters(
        &self,
        a: &StaffActor,
        realm: Option<&str>,
        name: Option<&str>,
        online_now: bool,
        sort: Option<&str>,
        desc: Option<bool>,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<Page<ListedCharacter>, Error> {
        let n = limit.clamp(1, MAX_PAGE);
        let args = args(vec![
            ("realm", realm.into()),
            ("q", name.into()),
            ("online", if online_now { Value::Bool(true) } else { Value::Null }),
            ("sort", sort.into()),
            ("desc", desc.into()),
            ("cursor", cursor.into()),
            ("limit", Value::Long(i64::from(n))),
        ]);
        let accounts = self.accounts();
        let expiry = self.expiry_secs();
        self.read(a, "characters", Capability::Search, args, |c, v, audit| {
            let r = arg("realm", realm)?;
            let found = c.query("SELECT id FROM realms WHERE name = ?", &[P::str(&r)])?;
            let Some(rs) = found.first() else {
                return accounts::refuse(Refusal::NotFound, format!("no realm is named {r}"));
            };
            let id = get::short(rs, 1)?;
            let starts = starts(name)?;
            // The address as the worlds write it, so any form of it finds the rows that hold it.
            let ip = match (&starts, name) {
                (Some(_), Some(name)) if v.ips() => {
                    fastrsc_addresses::client_addresses::canonical(fastrsc_java::string::strip(name))
                }
                _ => None,
            };
            let matched = match &starts {
                None => None,
                Some(s) => Some(matched_accounts(c, s, ip.as_deref())?),
            };
            let m = match &matched {
                None => Match::All,
                Some(l) if l.len() <= FEW_ACCOUNTS as usize => Match::Few,
                Some(_) => Match::Many,
            };
            let order = character_columns(accounts.rules(&r).combat_mask)
                .pick_shown(sort, desc, |col| v.ips() || col != "ip")?;
            let after = match cursor {
                Some(cursor) => Some(order.open(cursor)?),
                None => None,
            };
            let mut p: Vec<P> = Vec::new();
            if m != Match::All {
                p.push(P::Str(starts.clone()));
                p.push(P::Str(starts.clone()));
            }
            if m == Match::Few {
                p.push(P::Longs(matched.clone().unwrap_or_default()));
            }
            p.push(P::Double(expiry));
            p.push(P::Short(id));
            if m == Match::Many {
                p.push(P::Str(starts.clone()));
                p.push(P::Str(starts.clone()));
                if let Some(ip) = &ip {
                    p.push(P::str(ip));
                    p.push(P::str(ip));
                }
            }
            if let Some(after) = &after {
                order.bind(&mut p, after);
            }
            p.push(P::Int(n + 1));
            let mut rows = Vec::new();
            let mut last: Option<Vec<Value>> = None;
            let mut more = false;
            for rs in c.query(&character_page(m, ip.is_some(), online_now, &order, after.is_some()), &p)? {
                if rows.len() == n as usize {
                    more = true;
                    break;
                }
                last = Some(order.read(&rs, 14)?);
                let online = match get::opt_int(&rs, 10)? {
                    Some(world) => Some(Online { world, world_name: get::opt_string(&rs, 11)? }),
                    None => None,
                };
                let rank = get::int(&rs, 6)?;
                rows.push(ListedCharacter {
                    account: get::string(&rs, 3)?,
                    user: get::opt_string(&rs, 4)?,
                    label: get::opt_string(&rs, 5)?,
                    rank,
                    group_name: group(rank),
                    combat_level: accounts.users().combat_level(&r, &get::ints(&rs, 7)?),
                    created_ms: get::long(&rs, 2)? * 1000,
                    last_login_ms: get::long(&rs, 8)? * 1000,
                    online,
                    // `rs.wasNull()` after the row's `getLong(8)`, never null: a character never online lists world 0.
                    last_world: Some(get::opt_int(&rs, 13)?.unwrap_or(0)),
                    last_ip: v.ip(get::opt_string(&rs, 9)?),
                    former_name: get::opt_string(&rs, 12)?,
                });
            }
            audit.rows(rows.len());
            let next = if more { Some(order.cursor(last.as_deref().unwrap_or(&[]))) } else { None };
            Ok(Page { rows, next })
        })
    }

    /// Every provider login of every user and every test login, newest linked (a test login: made) first, those whose
    /// username or display name, or whose user's label, starts with `name` where one is given; no provider's subject.
    /// A test login's row is keyed by its user's id negated, so the logins' keys stay its order's tiebreak.
    pub fn user_logins(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        sort: Option<&str>,
        desc: Option<bool>,
        cursor: Option<&str>,
        limit: i32,
    ) -> Result<Page<ListedLogin>, Error> {
        let n = limit.clamp(1, MAX_PAGE);
        let args = args(vec![
            ("q", name.into()),
            ("sort", sort.into()),
            ("desc", desc.into()),
            ("cursor", cursor.into()),
            ("limit", Value::Long(i64::from(n))),
        ]);
        self.read(a, "user_logins", Capability::Search, args, |c, _v, audit| {
            let starts = starts(name)?;
            let order = LOGINS.pick(sort, desc)?;
            let after = match cursor {
                Some(cursor) => Some(order.open(cursor)?),
                None => None,
            };
            let sql = format!(
                "SELECT l.id, l.linked_ms, l.provider, l.username, l.display_name, l.last_used_ms, u.handle, u.label, u.test{} FROM (SELECT id, user_id, provider, username, display_name, linked_ms, last_used_ms FROM user_logins UNION ALL SELECT -id, id, '', '', '', created_ms, 0 FROM users WHERE test) l JOIN users u ON u.id = l.user_id WHERE true{}{}{} LIMIT ?",
                order.select(),
                if starts.is_none() {
                    ""
                } else {
                    " AND (lower(l.username) LIKE ? ESCAPE '\\' OR lower(l.display_name) LIKE ? ESCAPE '\\' OR lower(u.label) LIKE ? ESCAPE '\\')"
                },
                if after.is_none() { String::new() } else { format!(" AND {}", order.after()) },
                order.order_by()
            );
            let mut p = Vec::new();
            if starts.is_some() {
                for _ in 0..3 {
                    p.push(P::Str(starts.clone()));
                }
            }
            if let Some(after) = &after {
                order.bind(&mut p, after);
            }
            p.push(P::Int(n + 1));
            let mut rows = Vec::new();
            let mut last: Option<Vec<Value>> = None;
            let mut more = false;
            for rs in c.query(&sql, &p)? {
                if rows.len() == n as usize {
                    more = true;
                    break;
                }
                last = Some(order.read(&rs, 10)?);
                rows.push(ListedLogin {
                    provider: get::opt_string(&rs, 3)?,
                    username: get::opt_string(&rs, 4)?,
                    display_name: get::opt_string(&rs, 5)?,
                    user: get::opt_string(&rs, 7)?,
                    label: get::opt_string(&rs, 8)?,
                    linked_ms: get::long(&rs, 2)?,
                    last_used_ms: get::long(&rs, 6)?,
                    test: get::bool(&rs, 9)?,
                });
            }
            audit.rows(rows.len());
            let next = if more { Some(order.cursor(last.as_deref().unwrap_or(&[]))) } else { None };
            Ok(Page { rows, next })
        })
    }

    /// The abuse reports, newest first. Every report is open: claiming and closing them is not built.
    pub fn reports(&self, a: &StaffActor, cursor: Option<&str>, limit: i32) -> Result<Page<Report>, Error> {
        let n = limit.clamp(1, MAX_PAGE);
        self.read(
            a,
            "reports",
            Capability::Reports,
            args(vec![("cursor", cursor.into()), ("limit", Value::Long(i64::from(n)))]),
            |c, _v, audit| {
                let after = match cursor {
                    Some(cursor) => Some(self::cursor(cursor, 2)?),
                    None => None,
                };
                let mut rows = report_rows(
                    c,
                    if after.is_none() { "true" } else { "(r.at_ws, r.id) < (?, ?)" },
                    after.as_deref(),
                    n + 1,
                )?;
                let mut next = None;
                if rows.len() > n as usize {
                    rows.truncate(n as usize);
                    let last = rows.last().expect("a page of at least one report");
                    next = Some(format!("{}:{}", last.at_ws, last.id));
                }
                audit.rows(rows.len());
                Ok(Page { rows, next })
            },
        )
    }

    /// One report with its evidence, each line of it as the reader may see it.
    pub fn report(&self, a: &StaffActor, id: i64) -> Result<ReportView, Error> {
        self.call(
            a,
            "report",
            args(vec![("id", Value::Long(id))]),
            |v, audit| {
                let found = accounts::snapshot(&self.db, |c| report_rows(c, "r.id = ?", Some(&[id]), 1))?;
                let Some(r) = found.into_iter().next() else {
                    return accounts::refuse(Refusal::NotFound, format!("no report {id}"));
                };
                let mut both = Vec::new();
                if let Some(x) = r.reporter {
                    both.push(x);
                }
                if let Some(x) = r.reported {
                    both.push(x);
                }
                let mut lines = Vec::new();
                let mut trades: Vec<LogLine> = Vec::new();
                if !both.is_empty() {
                    let s = Search {
                        from_ws: r.at_ws - EVIDENCE_WS,
                        to_ws: r.at_ws + EVIDENCE_WS + 1,
                        actors: None,
                        targets: None,
                        party: Some(both.clone()),
                        kinds: Vec::new(),
                        worlds: Some(Vec::new()),
                        text: None,
                        cursor: None,
                    };
                    self.run(&s, v, EVIDENCE_LINES, &mut |line: LogLine| {
                        lines.push(line);
                        true
                    })?;
                    if both.len() == 2 && v.line("trade", None) {
                        let (reporter, reported) = (both[0], both[1]);
                        let t = Search {
                            from_ws: r.at_ws - EVIDENCE_TRADES_WS,
                            to_ws: r.at_ws + EVIDENCE_WS + 1,
                            actors: Some(vec![reporter]),
                            targets: Some(vec![reported]),
                            party: None,
                            kinds: vec!["trade".to_string()],
                            worlds: Some(Vec::new()),
                            text: None,
                            cursor: None,
                        };
                        let u = Search { actors: Some(vec![reported]), targets: Some(vec![reporter]), ..t.clone() };
                        self.run(&t, v, EVIDENCE_LINES, &mut |line: LogLine| {
                            trades.push(line);
                            true
                        })?;
                        self.run(&u, v, EVIDENCE_LINES, &mut |line: LogLine| {
                            trades.push(line);
                            true
                        })?;
                        // `List.sort` is stable, as `sort_by_key` is.
                        trades.sort_by_key(|x| std::cmp::Reverse(x.at_ws));
                    }
                }
                let sanctions = match r.reported {
                    None => Vec::new(),
                    Some(reported) => accounts::snapshot(&self.db, |c| {
                        let Some(account) = character_account(c, reported)? else {
                            return Ok(Vec::new());
                        };
                        audit.account(account);
                        if v.allows(Capability::History) {
                            Ok(staff_rows(
                                c,
                                v,
                                &format!("s.account_id = ? AND s.action <> '{ACTION}'"),
                                vec![P::Long(account)],
                                &STAFF_ROWS.pick(None, None)?,
                                None,
                                MAX_PAGE,
                            )?
                            .rows)
                        } else {
                            Ok(Vec::new())
                        }
                    })?,
                };
                audit.rows(1).put("lines", lines.len() as i64).put("trades", trades.len() as i64);
                Ok(ReportView { report: r, lines, trades, sanctions })
            },
            &[Capability::Reports],
        )
    }

    /// The chat filter's lists (V10__filter_words.sql, `FilterWords`), each in its order.
    pub fn filter_words(&self, a: &StaffActor) -> Result<filter_words::Lists, Error> {
        self.read(a, "filter_words", Capability::ManageFilter, args(vec![]), |c, _v, audit| {
            let l = filter_words::Lists {
                bad: word_lists::words(c, WordKind::Bad)?,
                good: word_lists::words(c, WordKind::Good)?,
                alert: word_lists::words(c, WordKind::Alert)?,
            };
            audit.rows(l.bad.len() + l.good.len() + l.alert.len());
            Ok(l)
        })
    }

    /// The IP bans and IP mutes held at wall time `now` (`IpBans`).
    pub fn ip_sanctions(&self, a: &StaffActor, now: i64) -> Result<ip_bans::Lists, Error> {
        self.read(a, "ip_sanctions", Capability::IpSanctions, args(vec![]), |c, v, audit| {
            // Hosts are addresses: to those who may not see them, each held with its end alone, as a host found by an
            // account's name is hidden from them in the answer that set it (IpBans.set).
            let held = |(h, u): (String, i64)| ip_bans::Held { host: if v.ips() { Some(h) } else { None }, until: u };
            let bans: Vec<ip_bans::Held> = ip_sanctions::holding(c, false, now)?.into_iter().map(held).collect();
            let mutes: Vec<ip_bans::Held> = ip_sanctions::holding(c, true, now)?.into_iter().map(held).collect();
            audit.rows(bans.len() + mutes.len());
            Ok(ip_bans::Lists { bans, mutes })
        })
    }

    // ---- the login history (V6__login_history.sql, LoginHistoryReads) ----

    /// An account's game sessions, newest first: the player page's tab.
    pub fn sessions(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        before: Option<&str>,
        limit: i32,
    ) -> Result<login_history_reads::Page, Error> {
        let f = Filter { account: Some(arg("name", name)?), ..Filter::default() };
        self.logins(a, &f, before, limit)
    }

    /// Game sessions by character, account or address, and by world and time (wall ms, `to` not included), newest
    /// first; by address for those who see addresses alone.
    pub fn logins(
        &self,
        a: &StaffActor,
        f: &Filter,
        before: Option<&str>,
        limit: i32,
    ) -> Result<login_history_reads::Page, Error> {
        let args = args(vec![
            ("character", f.character.into()),
            ("account", f.account.clone().into()),
            ("ip", range(f.ip.as_ref()).into()),
            ("world", f.world.map(i64::from).into()),
            ("from_ms", f.from.into()),
            ("to_ms", f.to.into()),
            ("cursor", before.into()),
            ("limit", Value::Long(i64::from(limit))),
        ]);
        let needs: &[Capability] =
            if f.ip.is_none() { &[Capability::Sessions] } else { &[Capability::Sessions, Capability::SeePrivate] };
        let accounts = self.accounts();
        self.call(
            a,
            "logins",
            args,
            |v, audit| {
                self.account_of(audit, f.account.as_deref())?;
                self.character_account_of(audit, f.character)?;
                page(audit, v, accounts.login_history().sessions(f, before, limit, v.ips())?)
            },
            needs,
        )
    }

    /// Who was online at `at_ms`, on one world or every world.
    pub fn online(
        &self,
        a: &StaffActor,
        at_ms: i64,
        world: Option<i32>,
        before: Option<&str>,
        limit: i32,
    ) -> Result<login_history_reads::Page, Error> {
        let args = args(vec![
            ("at_ms", Value::Long(at_ms)),
            ("world", world.map(i64::from).into()),
            ("cursor", before.into()),
            ("limit", Value::Long(i64::from(limit))),
        ]);
        let accounts = self.accounts();
        self.call(
            a,
            "logins_online",
            args,
            |v, audit| page(audit, v, accounts.login_history().online(at_ms, world, before, limit, v.ips())?),
            &[Capability::Sessions],
        )
    }

    /// The refused logins, by the name typed or the address, newest first; by address for those who see addresses
    /// alone.
    #[allow(clippy::too_many_arguments)]
    pub fn login_refusals(
        &self,
        a: &StaffActor,
        name: Option<&str>,
        ip: Option<&Range>,
        from_ms: Option<i64>,
        to_ms: Option<i64>,
        before: Option<&str>,
        limit: i32,
    ) -> Result<login_history_reads::Page, Error> {
        let args = args(vec![
            ("name", name.into()),
            ("ip", range(ip).into()),
            ("from_ms", from_ms.into()),
            ("to_ms", to_ms.into()),
            ("cursor", before.into()),
            ("limit", Value::Long(i64::from(limit))),
        ]);
        let needs: &[Capability] =
            if ip.is_none() { &[Capability::Sessions] } else { &[Capability::Sessions, Capability::SeePrivate] };
        let accounts = self.accounts();
        self.call(
            a,
            "login_refusals",
            args,
            |v, audit| {
                page(audit, v, accounts.login_history().refusals(name, ip, from_ms, to_ms, before, limit, v.ips())?)
            },
            needs,
        )
    }

    /// The addresses an account logged in from, for those who see addresses alone.
    pub fn addresses_of(
        &self,
        a: &StaffActor,
        account: &str,
        from_ms: Option<i64>,
        to_ms: Option<i64>,
        limit: i32,
    ) -> Result<Vec<Value>, Error> {
        let args = args(vec![
            ("account", Value::from(account)),
            ("from_ms", from_ms.into()),
            ("to_ms", to_ms.into()),
            ("limit", Value::Long(i64::from(limit))),
        ]);
        let accounts = self.accounts();
        self.call(
            a,
            "login_addresses",
            args,
            |v, audit| {
                self.account_of(audit, Some(account))?;
                Ok(items(audit, v, accounts.login_history().addresses_of(account, from_ms, to_ms, limit)?))
            },
            &[Capability::Sessions, Capability::SeePrivate],
        )
    }

    /// The accounts that logged in from an address or a range, for those who see addresses alone.
    pub fn accounts_on(
        &self,
        a: &StaffActor,
        ip: &Range,
        from_ms: Option<i64>,
        to_ms: Option<i64>,
        limit: i32,
    ) -> Result<Vec<Value>, Error> {
        let args = args(vec![
            ("ip", range(Some(ip)).into()),
            ("from_ms", from_ms.into()),
            ("to_ms", to_ms.into()),
            ("limit", Value::Long(i64::from(limit))),
        ]);
        let accounts = self.accounts();
        self.call(
            a,
            "login_accounts",
            args,
            |v, audit| Ok(items(audit, v, accounts.login_history().accounts_on(ip, from_ms, to_ms, limit)?)),
            &[Capability::Sessions, Capability::SeePrivate],
        )
    }

    /// Refuses ([`Refusal::Forbidden`]) unless `a` holds `c`, recorded as a read: for a route that must refuse a
    /// request before it reads it.
    pub fn require(&self, a: &StaffActor, c: Capability) -> Result<(), Error> {
        self.call(a, "check", args(vec![("capability", Value::from(c.key()))]), |_v, _audit| Ok(()), &[c])
    }

    fn account_of(&self, audit: &mut Audit, name: Option<&str>) -> Result<(), Error> {
        if let Some(name) = name {
            let id = accounts::snapshot(&self.db, |c| account_id_or_null(c, name))?;
            if let Some(id) = id {
                audit.account(id);
            }
        }
        Ok(())
    }

    fn character_account_of(&self, audit: &mut Audit, character: Option<i64>) -> Result<(), Error> {
        if let Some(character) = character {
            let id = accounts::snapshot(&self.db, |c| character_account(c, character))?;
            if let Some(id) = id {
                audit.account(id);
            }
        }
        Ok(())
    }

    /// The game log's lines `q` asks for, into `sink`, newest first, a UTC day at a time from the newest, the sink
    /// told of each day before its lines; it ends at the query's limit, at its start, when the sink stops it, or when a
    /// day runs past the timeout. Each line is one of the kinds the reader may see; naming only kinds they may not is
    /// refused.
    pub fn logs(&self, a: &StaffActor, q: &LogQuery, sink: &mut dyn LogSink) -> Result<LogResult, Error> {
        let mut audit = Audit::new("logs", q.args());
        let resolved = (|| -> Result<(StaffView<'_>, Search), Error> {
            let v = self.view(a)?;
            if !v.allows(Capability::LogsChat) && !v.allows(Capability::LogsPlay) && !v.allows(Capability::SeePrivate) {
                v.require(Capability::LogsChat)?;
            }
            let s = accounts::snapshot(&self.db, |c| {
                let x = Search {
                    from_ws: q.from_ws,
                    to_ws: q.to_ws,
                    actors: characters(c, q.actor.as_deref(), q.realm.as_deref())?,
                    targets: characters(c, q.target.as_deref(), q.realm.as_deref())?,
                    party: characters(c, q.party.as_deref(), q.realm.as_deref())?,
                    kinds: q.kinds.iter().cloned().collect(),
                    worlds: worlds(c, &q.worlds.iter().copied().collect::<Vec<_>>(), q.realm.as_deref())?,
                    text: q.text.clone(),
                    cursor: q.cursor.clone(),
                };
                for name in [&q.actor, &q.target, &q.party].into_iter().flatten() {
                    if let Some(id) = account_id_or_null(c, name)? {
                        audit.account(id);
                    }
                }
                Ok(x)
            })?;
            if !q.kinds.is_empty() && s.kinds(&v).is_empty() {
                v.require(if q.kinds.contains("private") {
                    Capability::SeePrivate
                } else if q.kinds.contains("trade") || q.kinds.contains("generic") || q.kinds.contains("drop") {
                    Capability::LogsPlay
                } else {
                    Capability::LogsChat
                })?;
            }
            Ok((v, s))
        })();
        let (v, s) = match resolved {
            Ok(r) => r,
            Err(e) => return Err(self.failed(a, &mut audit, e)),
        };
        let row = self.write(a, &mut audit)?;
        let r = self.run(&s, &v, q.limit, sink);
        match &r {
            Ok(r) => {
                audit
                    .rows(r.lines as usize)
                    .put("days", i64::from(r.days))
                    .put("cancelled", r.cancelled)
                    .put("timed_out", r.timed_out);
            }
            Err(_) => {
                audit.put("failed", true);
            }
        }
        self.complete(row, &audit);
        r
    }

    // ---- the audit ----

    /// `read` under the reader's rules, refused below `needs`, its staff row written before its answer is given; a
    /// refusal or a failure is recorded and thrown.
    fn read<T>(
        &self,
        a: &StaffActor,
        op: &str,
        needs: Capability,
        args: Value,
        mut read: impl FnMut(&mut Conn, &StaffView<'_>, &mut Audit) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut audit = Audit::new(op, args);
        let t = accounts::snapshot(&self.db, |c| {
            let v = StaffView::new(staff_rule_rows::read_in(c)?, a);
            v.require(needs)?;
            read(c, &v, &mut audit)
        });
        match t {
            Ok(t) => {
                self.write(a, &mut audit)?;
                Ok(t)
            }
            Err(e) => Err(self.failed(a, &mut audit, e)),
        }
    }

    /// `call` under the reader's rules, refused below any of `needs`, with no connection held around it, its staff
    /// row written before its answer is given; a refusal or a failure is recorded and thrown.
    fn call<T>(
        &self,
        a: &StaffActor,
        op: &str,
        args: Value,
        call: impl FnOnce(&StaffView<'_>, &mut Audit) -> Result<T, Error>,
        needs: &[Capability],
    ) -> Result<T, Error> {
        let mut audit = Audit::new(op, args);
        let t = (|| {
            let v = self.view(a)?;
            for c in needs {
                v.require(*c)?;
            }
            call(&v, &mut audit)
        })();
        match t {
            Ok(t) => {
                self.write(a, &mut audit)?;
                Ok(t)
            }
            Err(e) => Err(self.failed(a, &mut audit, e)),
        }
    }

    /// A read that ended in `e`: a refusal or a failure recorded, its row written, and `e` thrown on; a programming
    /// bug's `Error`, which no `catch (RuntimeException e)` takes, thrown on unrecorded.
    fn failed(&self, a: &StaffActor, audit: &mut Audit, e: Error) -> Error {
        match &e {
            Error::Refused(r) => audit.refused(r),
            e if staff_edits::runtime(e) => audit.failed(e),
            _ => return e,
        }
        match self.write(a, audit) {
            Ok(_) => e,
            Err(written) => written,
        }
    }

    fn view<'a>(&self, a: &'a StaffActor) -> Result<StaffView<'a>, Error> {
        Ok(StaffView::new(staff_rule_rows::read(&self.db)?, a))
    }

    /// The read's staff row, written now; its id and its time in microseconds, for [`StaffReads::complete`].
    fn write(&self, a: &StaffActor, audit: &mut Audit) -> Result<[i64; 2], Error> {
        audit.detail.put("session", Value::from(a.session()));
        audit.detail.put("peer", Value::from(a.peer()));
        let detail = json::write(&audit.detail);
        let (account, user) = (audit.account, audit.user);
        accounts::tx(&self.db, |c| {
            Ok(account_rows::staff_row_of_user(
                c,
                0,
                account,
                Some(a.name()),
                None,
                Some(a.user_id()),
                user,
                Some(ACTION),
                &detail,
            )?)
        })
    }

    /// The staff row [`StaffReads::write`] wrote, its detail completed with what the read found. A completion that
    /// fails leaves the row as it was written, the read and its arguments recorded, and does not hide how the read
    /// itself ended.
    fn complete(&self, row: [i64; 2], audit: &Audit) {
        // The row stands with the read's arguments; only its counts are missing.
        let _ = self.complete_row(row, audit);
    }

    fn complete_row(&self, row: [i64; 2], audit: &Audit) -> Result<(), Error> {
        let detail = json::write(&audit.detail);
        accounts::tx(&self.db, |c| {
            c.update(
                "UPDATE staff_actions SET account_id = coalesce(account_id, ?), detail = ?::jsonb WHERE id = ? AND at = timestamptz 'epoch' + ? * interval '1 microsecond'",
                &[audit.account.map_or(P::NullLong, P::Long), P::str(&detail), P::Long(row[0]), P::Long(row[1])],
            )?;
            Ok(())
        })
    }

    // ---- the log search ----

    /// `s`'s lines, newest first, a day at a time, each passed through [`StaffView::line`] again whatever the
    /// statement chose, at most `limit`.
    fn run(&self, s: &Search, v: &StaffView<'_>, limit: i32, sink: &mut dyn LogSink) -> Result<LogResult, Error> {
        let kinds = s.kinds(v);
        if kinds.is_empty()
            || s.actors.as_ref().is_some_and(Vec::is_empty)
            || s.targets.as_ref().is_some_and(Vec::is_empty)
            || s.party.as_ref().is_some_and(Vec::is_empty)
            || s.worlds.is_none()
        {
            return Ok(LogResult { lines: 0, days: 0, cursor: None, cancelled: false, timed_out: false });
        }
        let after = match &s.cursor {
            Some(cursor) => Some(self::cursor(cursor, 3)?),
            None => None,
        };
        let to = match &after {
            None => s.to_ws,
            Some(after) => s.to_ws.min(after[0] + 1),
        };
        let mut ran = Ran::default();
        let mut names: JavaHashMap<i64, Option<String>> = JavaHashMap::new();
        let mut c = self.logs.connection()?;
        let out = (|| -> Result<LogResult, Error> {
            c.set_read_only(true)?;
            let days = self.days(&mut c, s, v, &kinds, after, to, limit, sink, &mut ran, &mut names);
            match days {
                Ok(r) => Ok(r),
                Err(e) => {
                    c.rollback()?;
                    match &e {
                        Error::Sql(x) if x.state.as_deref() == Some("57014") => Ok(LogResult {
                            lines: ran.lines,
                            days: ran.days,
                            cursor: ran.last.clone().or_else(|| s.cursor.clone()),
                            cancelled: false,
                            timed_out: true,
                        }),
                        _ => Err(e),
                    }
                }
            }
        })();
        let reset = c.set_read_only(false);
        match (out, reset) {
            (_, Err(e)) => Err(Error::Sql(e)),
            (out, Ok(())) => out,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn days(
        &self,
        c: &mut Conn,
        s: &Search,
        v: &StaffView<'_>,
        kinds: &[String],
        mut after: Option<Vec<i64>>,
        to: i64,
        limit: i32,
        sink: &mut dyn LogSink,
        ran: &mut Ran,
        names: &mut JavaHashMap<i64, Option<String>>,
    ) -> Result<LogResult, Error> {
        let mut d = (to - 1).div_euclid(DAY);
        while d >= s.from_ws.div_euclid(DAY) {
            let from = s.from_ws.max(d * DAY);
            let until = to.min((d + 1) * DAY);
            ran.days += 1;
            sink.day(d * DAY);
            let mut batch: Vec<LogLine> = Vec::with_capacity(FETCH as usize);
            c.update(&format!("SET LOCAL statement_timeout = {}", self.log_timeout.as_millis()), &[])?;
            let q = day(s, kinds, d, from, until, after.as_deref(), limit - ran.lines);
            let (mut fetch, first): (Fetch, Vec<Row>) = c.query_fetch(&q.sql, &q.binds, FETCH)?;
            let mut buffered: VecDeque<Row> = first.into();
            loop {
                let row = match buffered.pop_front() {
                    Some(r) => Some(r),
                    None if !fetch.done() => {
                        buffered = c.fetch(&mut fetch, FETCH)?.into();
                        buffered.pop_front()
                    }
                    None => None,
                };
                let more = row.is_some();
                if let Some(rs) = &row
                    && let Some(line) = line(rs, v)?
                {
                    batch.push(line);
                }
                if batch.len() == FETCH as usize || !more && !batch.is_empty() {
                    for line in named_lines(c, std::mem::take(&mut batch), names)? {
                        ran.lines += 1;
                        ran.last = Some(line.cursor.clone());
                        if !sink.line(line) {
                            c.rollback()?;
                            return Ok(LogResult {
                                lines: ran.lines,
                                days: ran.days,
                                cursor: ran.last.clone(),
                                cancelled: true,
                                timed_out: false,
                            });
                        }
                        if ran.lines >= limit {
                            c.rollback()?;
                            return Ok(LogResult {
                                lines: ran.lines,
                                days: ran.days,
                                cursor: ran.last.clone(),
                                cancelled: false,
                                timed_out: false,
                            });
                        }
                    }
                }
                if !more {
                    break;
                }
            }
            c.commit()?;
            after = None;
            d -= 1;
        }
        Ok(LogResult { lines: ran.lines, days: ran.days, cursor: None, cancelled: false, timed_out: false })
    }

    /// The rules the reads hold to now, for a page that hides what its viewer cannot use.
    pub fn rules(&self) -> Result<StaffRules, Error> {
        staff_rule_rows::read(&self.db)
    }
}

/// `rs.next()` read without its answer: the row the statement's keys guarantee.
fn first(rows: &[Row]) -> Result<&Row, Error> {
    rows.first().ok_or_else(|| {
        Error::Sql(SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next."))
    })
}

fn not_found_character(name: Option<&str>, realm: Option<&str>) -> Error {
    Refused::new(
        Refusal::NotFound,
        format!("no character of {} in {}", name.unwrap_or("null"), realm.unwrap_or("null")),
    )
    .into()
}

/// The user's logins as `v`'s staff member may see them.
fn logins(c: &mut Conn, v: &StaffView<'_>, user: i64) -> Result<Vec<LoginView>, Error> {
    let subjects = v.allows(Capability::Users);
    Ok(users::Users::logins(c, user)?
        .into_iter()
        .map(|l| LoginView {
            provider: l.provider,
            subject: if subjects { Some(l.subject) } else { None },
            username: l.username,
            display_name: l.display_name,
            linked_ms: l.linked_ms,
            last_used_ms: l.last_used_ms,
        })
        .collect())
}

/// The user whose handle is `handle`: looked up only inside a read, after its capability is tested, so that a caller
/// below it is answered alike whether or not the handle names a user.
fn user_by_handle(c: &mut Conn, handle: Option<&str>) -> Result<i64, Error> {
    let found = c.query("SELECT id FROM users WHERE handle = ?", &[P::str(&arg("user", handle)?)])?;
    match found.first() {
        None => accounts::refuse(Refusal::NotFound, "no such user"),
        Some(rs) => Ok(get::long(rs, 1)?),
    }
}

/// A timestamp column as `getTimestamp(…).getTime()`: epoch milliseconds.
fn timestamp_ms(rs: &Row, column: usize) -> Result<i64, Error> {
    get::opt_timestamp_ms(rs, column)?.ok_or_else(|| Fault::null_pointer().into())
}

/// Each index's pair of `a` and `b` made into one by `f`: `b[i]` read as Java reads it, past its end thrown.
fn zip2<T>(a: &[i32], b: &[i32], f: impl Fn(i32, i32) -> T) -> Result<Vec<T>, Error> {
    let mut out = Vec::with_capacity(a.len());
    for (i, x) in a.iter().enumerate() {
        out.push(f(*x, *at(b, i)?));
    }
    Ok(out)
}

/// `array[i]`: an `ArrayIndexOutOfBoundsException` past its end.
fn at<T>(array: &[T], i: usize) -> Result<&T, Error> {
    array
        .get(i)
        .ok_or_else(|| Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", array.len())).into())
}

/// A container's slots from its item, amount, noted and worn arrays.
fn slots(rs: &Row, item: usize, amount: usize, noted: Option<usize>, worn: Option<usize>) -> Result<Vec<Slot>, Error> {
    let items = get::ints(rs, item)?;
    let amounts = get::ints(rs, amount)?;
    let noteds = match noted {
        Some(n) => Some(get::bools(rs, n)?),
        None => None,
    };
    let worns = match worn {
        Some(w) => Some(get::bools(rs, w)?),
        None => None,
    };
    let mut out = Vec::with_capacity(items.len());
    for (i, it) in items.iter().enumerate() {
        out.push(Slot {
            item: *it,
            amount: i64::from(*at(&amounts, i)?),
            noted: match &noteds {
                Some(n) => Some(*at(n, i)?),
                None => None,
            },
            worn: match &worns {
                Some(w) => Some(*at(w, i)?),
                None => None,
            },
        });
    }
    Ok(out)
}

fn equipped(rs: &Row, slot: usize, item: usize, amount: usize, noted: usize) -> Result<Vec<Equipped>, Error> {
    let slots = get::ints(rs, slot)?;
    let items = get::ints(rs, item)?;
    let amounts = get::ints(rs, amount)?;
    let noteds = get::bools(rs, noted)?;
    let mut out = Vec::with_capacity(slots.len());
    for (i, s) in slots.iter().enumerate() {
        out.push(Equipped {
            slot: *s,
            item: *at(&items, i)?,
            amount: i64::from(*at(&amounts, i)?),
            noted: *at(&noteds, i)?,
        });
    }
    Ok(out)
}

fn skills(rs: &Row, cur: usize, max: usize, xp: &[i64]) -> Result<Vec<Skill>, Error> {
    let cur = get::ints(rs, cur)?;
    let max = get::ints(rs, max)?;
    let mut out = Vec::with_capacity(cur.len());
    for (i, c) in cur.iter().enumerate() {
        out.push(Skill::stored(*c, *at(&max, i)?, *at(xp, i)?));
    }
    Ok(out)
}

/// What the character's last save stored.
fn state(c: &mut Conn, character: i64) -> Result<CharacterState, Error> {
    let mut key_names: JavaHashMap<i32, Option<String>> = JavaHashMap::new();
    let found = c.query(
        "SELECT ch.x, ch.y, ch.fatigue, ch.quest_points, ch.combat_style, ch.inv_item, ch.inv_amount, ch.inv_noted, ch.inv_worn, ch.eq_slot, ch.eq_item, ch.eq_amount, ch.eq_noted, ch.skill_cur, ch.skill_max, ch.skill_xp, ch.quest_id, ch.quest_stage, ch.kill_npc, ch.kill_count, ch.pk_kills, ch.pk_deaths, ch.npc_kills, ch.cache_key, ch.cache_type, ch.cache_value, coalesce((extract(epoch FROM ch.saved_at) * 1000)::bigint, 0), a.block_chat, a.block_private, a.block_trade, a.block_duel, b.item, b.amount, b.noted, ch.hair_colour, ch.top_colour, ch.trouser_colour, ch.skin_colour, ch.head_sprite, ch.body_sprite, ch.male FROM characters ch JOIN accounts a ON a.id = ch.account_id LEFT JOIN character_banks b ON b.character_id = ch.id WHERE ch.id = ?",
        &[P::Long(character)],
    )?;
    let rs = first(&found)?;
    let inventory = slots(rs, 6, 7, Some(8), Some(9))?;
    let equipment = equipped(rs, 10, 11, 12, 13)?;
    // `(Number[]) getArray()`: a null array is thrown on.
    let xp = get::longs_or_null(rs, 16)?.ok_or_else(Fault::null_pointer)?;
    let skills = skills(rs, 14, 15, &xp)?;
    let quests = zip2(&get::ints(rs, 17)?, &get::ints(rs, 18)?, |id, stage| Quest { id, stage })?;
    let kills = zip2(&get::ints(rs, 19)?, &get::ints(rs, 20)?, |npc, count| Kills { npc, count })?;
    let keys = get::longs(rs, 24)?;
    let types = get::longs(rs, 25)?;
    let values = get::strings(rs, 26)?;
    let mut cache = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let key = *k as i32;
        key_names.put(key, None);
        let ty = (*at(&types, i)? as i32).clamp(0, 3);
        cache.push(CacheEntry {
            key: key.to_string(),
            r#type: CACHE_TYPES[ty as usize].to_string(),
            value: at(&values, i)?.clone(),
        });
    }
    let bank = slots(rs, 32, 33, Some(34), None)?;
    let out = CharacterState {
        x: get::int(rs, 1)?,
        y: get::int(rs, 2)?,
        fatigue: get::int(rs, 3)?,
        quest_points: get::int(rs, 4)?,
        combat_style: get::int(rs, 5)?,
        inventory,
        equipment,
        bank,
        presets: Vec::new(),
        skills,
        quests,
        kills,
        pk_kills: get::int(rs, 21)?,
        pk_deaths: get::int(rs, 22)?,
        npc_kills: get::int(rs, 23)?,
        cache,
        privacy: Privacy {
            block_chat: get::int(rs, 28)?,
            block_private: get::int(rs, 29)?,
            block_trade: get::int(rs, 30)?,
            block_duel: get::int(rs, 31)?,
        },
        saved_at_ms: get::long(rs, 27)?,
        appearance: Appearance {
            hair_colour: get::int(rs, 35)?,
            top_colour: get::int(rs, 36)?,
            trouser_colour: get::int(rs, 37)?,
            skin_colour: get::int(rs, 38)?,
            head_sprite: get::int(rs, 39)?,
            body_sprite: get::int(rs, 40)?,
            male: get::bool(rs, 41)?,
        },
    };
    if !key_names.is_empty() {
        let ids: Vec<i16> = key_names.keys().map(|k| *k as i16).collect();
        for rs in c.query("SELECT id, name FROM cache_keys WHERE id = ANY (?)", &[P::Shorts(ids)])? {
            key_names.put(get::int(&rs, 1)?, get::opt_string(&rs, 2)?);
        }
    }
    let mut cache: Vec<CacheEntry> = Vec::new();
    for e in out.cache {
        let id = fastrsc_java::number::parse_int(&e.key, 10).expect("a key written from an int");
        let key = key_names.get(&id).cloned().flatten();
        cache.push(CacheEntry { key: key.unwrap_or_else(|| format!("#{}", e.key)), r#type: e.r#type, value: e.value });
    }
    cache.sort_by(|a, b| fastrsc_java::string::compare_to(&a.key, &b.key).cmp(&0));
    let mut presets = Vec::new();
    for rs in c.query(
        "SELECT preset, inv_item, inv_amount, inv_noted, eq_slot, eq_item, eq_amount, eq_noted FROM character_presets WHERE character_id = ? ORDER BY preset",
        &[P::Long(character)],
    )? {
        let inv = slots(&rs, 2, 3, Some(4), None)?;
        let eq = equipped(&rs, 5, 6, 7, 8)?;
        presets.push(Preset { preset: get::int(&rs, 1)?, inventory: inv, equipment: eq });
    }
    Ok(CharacterState { presets, cache, ..out })
}

/// The account's id and its character's in `realm`; refused when there is none.
fn character_of(c: &mut Conn, name: Option<&str>, realm: Option<&str>) -> Result<[i64; 2], Error> {
    let found = c.query(
        "SELECT a.id, ch.id FROM accounts a JOIN characters ch ON ch.account_id = a.id JOIN realms r ON r.id = ch.realm WHERE lower(a.username) = lower(?) AND r.name = ?",
        &[P::str(&arg("name", name)?), P::str(&arg("realm", realm)?)],
    )?;
    match found.first() {
        None => Err(not_found_character(name, realm)),
        Some(rs) => Ok([get::long(rs, 1)?, get::long(rs, 2)?]),
    }
}

/// The accounts a filter matches, by the name's pattern `starts` and, where given, the address `ip`; at most
/// [`FEW_ACCOUNTS`] and one more, the one more saying there are many.
fn matched_accounts(c: &mut Conn, starts: &str, ip: Option<&str>) -> Result<Vec<i64>, Error> {
    let mut p = vec![P::str(starts), P::str(starts)];
    if let Some(ip) = ip {
        p.push(P::str(ip));
        p.push(P::str(ip));
    }
    p.push(P::Int(FEW_ACCOUNTS + 1));
    let mut out = Vec::new();
    for rs in c.query(
        &format!(
            "SELECT id FROM accounts WHERE lower(username) LIKE ? ESCAPE '\\' UNION SELECT account_id FROM account_former_names WHERE lower(former_name) LIKE ? ESCAPE '\\'{} LIMIT ?",
            if ip.is_none() {
                ""
            } else {
                " UNION SELECT id FROM accounts WHERE creation_ip = ? UNION SELECT account_id FROM characters WHERE last_ip = ?"
            }
        ),
        &p,
    )? {
        out.push(get::long(&rs, 1)?);
    }
    Ok(out)
}

fn range(r: Option<&Range>) -> Option<String> {
    r.map(|r| if r.lo == r.hi { r.lo.clone() } else { format!("{}-{}", r.lo, r.hi) })
}

/// A login history page as the reader may see it: every item through [`StaffView::detail`] again.
fn page(
    audit: &mut Audit,
    v: &StaffView<'_>,
    p: login_history_reads::Page,
) -> Result<login_history_reads::Page, Error> {
    Ok(login_history_reads::Page { items: items(audit, v, p.items), next: p.next })
}

fn items(audit: &mut Audit, v: &StaffView<'_>, items: Vec<Value>) -> Vec<Value> {
    let out: Vec<Value> = items.iter().map(|i| v.detail(Some(i)).unwrap_or(Value::Null)).collect();
    audit.rows(out.len());
    out
}

// ---- staff rows ----

fn staff_rows(
    c: &mut Conn,
    v: &StaffView<'_>,
    wheres: &str,
    binds: Vec<P>,
    sort: &Sorted,
    cursor: Option<&str>,
    n: i32,
) -> Result<Page<StaffRow>, Error> {
    let after = match cursor {
        Some(cursor) => Some(sort.open(cursor)?),
        None => None,
    };
    let sql = format!(
        "SELECT s.id, (extract(epoch FROM s.at) * 1000000)::bigint, s.world, s.account_id, a.username, s.version, s.issuer, s.issuer_id, s.action, s.detail::text, s.user_id, s.issuer_user_id, u.handle, iu.handle{} FROM staff_actions s LEFT JOIN accounts a ON a.id = s.account_id LEFT JOIN users u ON u.id = s.user_id LEFT JOIN users iu ON iu.id = s.issuer_user_id WHERE {wheres}{}{} LIMIT ?",
        sort.select(),
        if after.is_none() { String::new() } else { format!(" AND {}", sort.after()) },
        sort.order_by()
    );
    let mut p = binds;
    if let Some(after) = &after {
        sort.bind(&mut p, after);
    }
    p.push(P::Int(n + 1));
    let mut rows = Vec::new();
    let mut details: Vec<Option<Value>> = Vec::new();
    for rs in c.query(&sql, &p)? {
        let micros = get::long(&rs, 2)?;
        details.push(v.detail(map(get::opt_string(&rs, 10)?.as_deref())?.as_ref()));
        let user = get::opt_long(&rs, 11)?;
        let issuer_user = get::opt_long(&rs, 12)?;
        rows.push(StaffRow {
            id: get::long(&rs, 1)?,
            at_ms: micros.div_euclid(1000),
            world: get::int(&rs, 3)?,
            account_id: get::opt_long(&rs, 4)?,
            account: get::opt_string(&rs, 5)?,
            version: get::opt_long(&rs, 6)?,
            issuer: get::opt_string(&rs, 7)?,
            issuer_id: get::opt_long(&rs, 8)?,
            action: get::opt_string(&rs, 9)?,
            detail: None,
            cursor: sort.cursor(&sort.read(&rs, 15)?),
            user_id: user,
            issuer_user_id: issuer_user,
            user: handle(user, get::opt_string(&rs, 13)?),
            issuer_user: handle(issuer_user, get::opt_string(&rs, 14)?),
        });
    }
    let mut users: JavaHashSet<i64> = JavaHashSet::new();
    let mut accounts: JavaHashSet<i64> = JavaHashSet::new();
    for d in &details {
        ids_in(d.as_ref(), Keys::User, &mut users);
        ids_in(d.as_ref(), Keys::Account, &mut accounts);
    }
    let handles = by_id(c, "SELECT id, handle FROM users WHERE id = ANY (?)", &users)?;
    let names = by_id(c, "SELECT id, username FROM accounts WHERE id = ANY (?)", &accounts)?;
    let logins = login_names(c, &details)?;
    for (r, d) in rows.iter_mut().zip(&details) {
        r.detail = named(d.as_ref(), &handles, &names, &logins);
    }
    let mut next = None;
    if rows.len() > n as usize {
        rows.truncate(n as usize);
        next = rows.last().map(|r| r.cursor.clone());
    }
    Ok(Page { rows, next })
}

/// A user a staff row names: by handle, [`DELETED`] for one deleted since (`Users.delete`), a handle being eight
/// characters.
fn handle(user: Option<i64>, handle: Option<String>) -> Option<String> {
    user.map(|_| handle.unwrap_or_else(|| DELETED.to_string()))
}

/// The `login` a detail is given: its provider login's username, by provider and subject.
fn login_key(provider: Option<&Value>, subject: Option<&Value>) -> String {
    format!("{}\n{}", java_text(provider), java_text(subject))
}

/// A value as `String.valueOf` writes it.
fn java_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "null".to_string(),
        Some(Value::Str(s)) => s.clone(),
        Some(Value::Long(l)) => l.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Double(d)) => fastrsc_java::decimal::double_to_string(*d),
        // `AbstractMap.toString` and `AbstractCollection.toString`.
        Some(Value::Map(entries)) => format!(
            "{{{}}}",
            entries.iter().map(|(k, v)| format!("{k}={}", java_text(Some(v)))).collect::<Vec<_>>().join(", ")
        ),
        Some(Value::List(items)) => {
            format!("[{}]", items.iter().map(|v| java_text(Some(v))).collect::<Vec<_>>().join(", "))
        }
    }
}

/// The usernames of the provider logins the details name by provider and subject at their top level, where a detail
/// holds none as `login` itself, by [`login_key`]; a login unlinked since is not found.
fn login_names(c: &mut Conn, details: &[Option<Value>]) -> Result<HashMap<String, String>, Error> {
    let mut providers = Vec::new();
    let mut subjects = Vec::new();
    for d in details.iter().flatten() {
        if let (Some(Value::Str(pr)), Some(Value::Str(sub))) = (d.get("provider"), d.get("subject"))
            && !matches!(d.get("login"), Some(Value::Str(_)))
        {
            providers.push(pr.clone());
            subjects.push(sub.clone());
        }
    }
    let mut out = HashMap::new();
    if providers.is_empty() {
        return Ok(out);
    }
    for rs in c.query(
        "SELECT l.provider, l.subject, l.username FROM user_logins l JOIN unnest(?::text[], ?::text[]) AS w(provider, subject) ON l.provider = w.provider AND l.subject = w.subject WHERE l.username <> ''",
        &[P::Texts(providers), P::Texts(subjects)],
    )? {
        let provider = get::opt_string(&rs, 1)?.map(Value::Str);
        let subject = get::opt_string(&rs, 2)?.map(Value::Str);
        out.insert(login_key(provider.as_ref(), subject.as_ref()), get::opt_string(&rs, 3)?.unwrap_or_default());
    }
    Ok(out)
}

/// Whether `key` is a user lookup's query by a user's id: `q` in a detail with `by` `id`.
fn by_id_key(detail: &Value, key: &str) -> bool {
    key == "q" && detail.get("by").and_then(Value::as_str) == Some("id")
}

/// The id `v` holds: a whole number, or one's digits; none for anything else.
fn id(v: &Value) -> Option<i64> {
    match v {
        Value::Long(l) => Some(*l),
        // `Number.longValue` of a double: toward zero, NaN 0, saturating.
        Value::Double(d) => Some(*d as i64),
        Value::Str(t) if !t.is_empty() && t.len() < 19 && t.bytes().all(|ch| ch.is_ascii_digit()) => t.parse().ok(),
        _ => None,
    }
}

/// The ids `detail` holds under `keys`, at any depth, one or a list, added to `out`.
fn ids_in(detail: Option<&Value>, keys: Keys, out: &mut JavaHashSet<i64>) {
    let Some(d) = detail else {
        return;
    };
    let Some(entries) = d.as_map() else {
        return;
    };
    for (k, v) in entries {
        if v.as_map().is_some() {
            ids_in(Some(v), keys, out);
        } else if keys == Keys::User && by_id_key(d, k) && id(v).is_some() {
            out.add(id(v).expect("an id just read"));
        } else if keys.contains(k) {
            let each: Vec<&Value> = match v {
                Value::List(l) => l.iter().collect(),
                one => vec![one],
            };
            for x in each {
                let found =
                    if keys == Keys::Account && !matches!(x, Value::Long(_) | Value::Double(_)) { None } else { id(x) };
                if let Some(found) = found {
                    out.add(found);
                }
            }
        }
    }
}

/// `detail` with each user's id under [`USER_KEYS`] given as that user's handle ([`DELETED`] for one deleted since)
/// and each account's under [`ACCOUNT_KEYS`] as its name now (`handles`, `names`; one gone since, null), a provider
/// login named by its subject given its username as `login` (`logins`), and the keys of [`ROW_KEYS`] left out, with
/// an old read's cursor ([`OLD_CURSOR`]) and a lookup's query by a provider's id.
fn named(
    detail: Option<&Value>,
    handles: &HashMap<i64, Option<String>>,
    names: &HashMap<i64, Option<String>>,
    logins: &HashMap<String, String>,
) -> Option<Value> {
    let d = detail?;
    let entries = d.as_map()?;
    let mut out = Value::map();
    let user_handle = |id: i64| Value::from(handle(Some(id), handles.get(&id).cloned().flatten()));
    for (k, v) in entries {
        let k = k.as_str();
        if ROW_KEYS.contains(&k)
            || k == OLD_CURSOR && v.as_map().is_none()
            || k == "q" && d.get("by").and_then(Value::as_str) == Some("subject")
        {
            continue;
        }
        if v.as_map().is_some() {
            out.put(k, named(Some(v), handles, names, &HashMap::new()).unwrap_or(Value::Null));
        } else if let (true, Value::List(l)) = (USER_KEYS.contains(&k), v) {
            let h: Vec<Value> = l.iter().map(|x| id(x).map_or_else(|| x.clone(), user_handle)).collect();
            out.put(k, Value::List(h));
        } else if (USER_KEYS.contains(&k) || by_id_key(d, k)) && id(v).is_some() {
            out.put(k, user_handle(id(v).expect("an id just read")));
        } else if k == "by" && v.as_str() == Some("id") {
            out.put(k, Value::from("handle"));
        } else if let (true, Some(n)) = (ACCOUNT_KEYS.contains(&k), number(v)) {
            out.put(k, Value::from(names.get(&n).cloned().flatten()));
        } else {
            out.put(k, v.clone());
        }
    }
    if let Some(login) = logins.get(&login_key(d.get("provider"), d.get("subject"))) {
        out.put("login", Value::from(login.as_str()));
    }
    Some(out)
}

/// `v instanceof Number n ? n.longValue()`.
fn number(v: &Value) -> Option<i64> {
    match v {
        Value::Long(l) => Some(*l),
        Value::Double(d) => Some(*d as i64),
        _ => None,
    }
}

/// `sql`'s second column by its first, for the ids `ids`, bound as its one array.
fn by_id(c: &mut Conn, sql: &str, ids: &JavaHashSet<i64>) -> Result<HashMap<i64, Option<String>>, Error> {
    let mut out = HashMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    for rs in c.query(sql, &[P::Longs(ids.iter().copied().collect())])? {
        out.insert(get::long(&rs, 1)?, get::opt_string(&rs, 2)?);
    }
    Ok(out)
}

// ---- reports ----

fn report_rows(c: &mut Conn, wheres: &str, binds: Option<&[i64]>, n: i32) -> Result<Vec<Report>, Error> {
    let mut p: Vec<P> = binds.unwrap_or(&[]).iter().map(|b| P::Long(*b)).collect();
    p.push(P::Int(n));
    let mut out = Vec::new();
    for rs in c.query(
        &format!(
            "SELECT r.id, r.at_ws, r.world, r.reporter, r.reporter_name, ar.username, r.reported, r.reported_name, ad.username, r.reason, r.chatlog, r.reporter_x, r.reporter_y, r.reported_x, r.reported_y, r.suggests_or_mutes, r.tried_apply_action FROM abuse_reports r LEFT JOIN characters cr ON cr.id = r.reporter LEFT JOIN accounts ar ON ar.id = cr.account_id LEFT JOIN characters cd ON cd.id = r.reported LEFT JOIN accounts ad ON ad.id = cd.account_id WHERE {wheres} ORDER BY r.at_ws DESC, r.id DESC LIMIT ?"
        ),
        &p,
    )? {
        out.push(Report {
            id: get::long(&rs, 1)?,
            at_ws: get::long(&rs, 2)?,
            world: get::int(&rs, 3)?,
            reporter: get::opt_long(&rs, 4)?,
            reporter_name: get::opt_string(&rs, 5)?,
            reporter_account: get::opt_string(&rs, 6)?,
            reported: get::opt_long(&rs, 7)?,
            reported_name: get::opt_string(&rs, 8)?,
            reported_account: get::opt_string(&rs, 9)?,
            reason: get::int(&rs, 10)?,
            chatlog: get::opt_string(&rs, 11)?,
            reporter_x: get::opt_int(&rs, 12)?,
            reporter_y: get::opt_int(&rs, 13)?,
            reported_x: get::opt_int(&rs, 14)?,
            reported_y: get::opt_int(&rs, 15)?,
            suggests_or_mutes: get::opt_bool(&rs, 16)?,
            tried_apply_action: get::opt_bool(&rs, 17)?,
        });
    }
    Ok(out)
}

// ---- the log search ----

/// Day `d`'s statement: the day's partition alone by its chunks' first seconds, the chunks by the day's GINs on
/// their actors and targets where a character is named, their lines unpacked and filtered, newest first.
fn day(s: &Search, kinds: &[String], d: i64, from: i64, until: i64, after: Option<&[i64]>, limit: i32) -> Day {
    let mut w = String::from(
        "c.from_ws >= ? AND c.from_ws < ? AND c.to_ws >= ? AND c.from_ws < ? AND l.at_ws >= ? AND l.at_ws < ?",
    );
    let mut b =
        vec![P::Long(d * DAY), P::Long((d + 1) * DAY), P::Long(from), P::Long(until), P::Long(from), P::Long(until)];
    if let Some(actors) = &s.actors {
        w.push_str(" AND c.actor && ?::bigint[] AND l.actor = ANY (?::bigint[])");
        b.push(P::Longs(actors.clone()));
        b.push(P::Longs(actors.clone()));
    }
    if let Some(targets) = &s.targets {
        w.push_str(" AND c.target && ?::bigint[] AND l.target = ANY (?::bigint[])");
        b.push(P::Longs(targets.clone()));
        b.push(P::Longs(targets.clone()));
    }
    if let Some(party) = &s.party {
        w.push_str(
            " AND (c.actor && ?::bigint[] OR c.target && ?::bigint[]) AND (l.actor = ANY (?::bigint[]) OR l.target = ANY (?::bigint[]))",
        );
        for _ in 0..4 {
            b.push(P::Longs(party.clone()));
        }
    }
    let mut log_kinds: Vec<String> = Vec::new();
    for k in kinds {
        let k = if k == "global" { "private".to_string() } else { k.clone() };
        if !log_kinds.contains(&k) {
            log_kinds.push(k);
        }
    }
    w.push_str(" AND c.kind = ANY (?::log_kind[])");
    let has = |x: &str| kinds.iter().any(|k| k == x);
    let private = log_kinds.iter().any(|k| k == "private");
    b.push(P::Texts(log_kinds));
    if private && has("global") != has("private") {
        w.push_str(if has("global") {
            " AND (c.kind <> 'private' OR l.detail ->> 'receiver' = ?)"
        } else {
            " AND (c.kind <> 'private' OR l.detail ->> 'receiver' IS DISTINCT FROM ?)"
        });
        b.push(P::str(staff_view::GLOBAL));
    }
    if let Some(worlds) = &s.worlds
        && !worlds.is_empty()
    {
        w.push_str(" AND c.world = ANY (?::integer[])");
        b.push(P::Ints(worlds.clone()));
    }
    if let Some(text) = &s.text {
        w.push_str(" AND strpos(lower(l.message), ?) > 0");
        b.push(P::str(&fastrsc_java::string::to_lower_case(text)));
    }
    if let Some(after) = after {
        w.push_str(" AND c.from_ws <= ? AND (l.at_ws, c.id, l.line) < (?, ?, ?)");
        b.push(P::Long(after[0]));
        b.push(P::Long(after[0]));
        b.push(P::Long(after[1]));
        b.push(P::Long(after[2]));
    }
    b.push(P::Int(limit));
    Day {
        sql: format!(
            "SELECT l.at_ws, c.world, c.kind::text, l.actor, l.target, l.message, l.detail::text, c.id, l.line FROM game_log_chunks c CROSS JOIN LATERAL unnest(c.at_ws, c.actor, c.target, c.message, c.detail) WITH ORDINALITY AS l (at_ws, actor, target, message, detail, line) WHERE {w} ORDER BY l.at_ws DESC, c.id DESC, l.line DESC LIMIT ?"
        ),
        binds: b,
    }
}

/// The statement's row as the reader may see it, its names not yet filled; none for a line not theirs to see.
fn line(rs: &Row, v: &StaffView<'_>) -> Result<Option<LogLine>, Error> {
    let kind = get::string(rs, 3)?;
    let mut detail = map(get::opt_string(rs, 7)?.as_deref())?;
    if !v.line(&kind, detail.as_ref()) {
        return Ok(None);
    }
    let mut actor_items = None;
    let mut target_items = None;
    if kind == "trade"
        && let Some(d) = &mut detail
    {
        actor_items = Some(items_of(remove(d, "player1_items").as_ref()));
        target_items = Some(items_of(remove(d, "player2_items").as_ref()));
    }
    let at = get::long(rs, 1)?;
    Ok(Some(LogLine {
        at_ws: at,
        world: get::int(rs, 2)?,
        kind: if kind == "private" && staff_view::global(detail.as_ref()) { "global".to_string() } else { kind },
        actor: get::opt_long(rs, 4)?,
        actor_name: None,
        target: get::opt_long(rs, 5)?,
        target_name: None,
        message: get::opt_string(rs, 6)?,
        detail: v.detail(detail.as_ref()),
        actor_items,
        target_items,
        cursor: format!("{at}:{}:{}", get::long(rs, 8)?, get::long(rs, 9)?),
    }))
}

/// `Map.remove`: the value `key` held, none for none.
fn remove(map: &mut Value, key: &str) -> Option<Value> {
    let Value::Map(entries) = map else {
        return None;
    };
    let at = entries.iter().position(|(k, _)| k == key)?;
    Some(entries.remove(at).1)
}

/// `batch` with its characters' accounts' names, those not in `names` read on `c`.
fn named_lines(
    c: &mut Conn,
    batch: Vec<LogLine>,
    names: &mut JavaHashMap<i64, Option<String>>,
) -> Result<Vec<LogLine>, Error> {
    let mut missing: JavaHashSet<i64> = JavaHashSet::new();
    for l in &batch {
        for id in [l.actor, l.target].into_iter().flatten() {
            if !names.contains_key(&id) {
                missing.add(id);
            }
        }
    }
    if !missing.is_empty() {
        for rs in c.query(
            "SELECT ch.id, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE ch.id = ANY (?)",
            &[P::Longs(missing.iter().copied().collect())],
        )? {
            names.put(get::long(&rs, 1)?, get::opt_string(&rs, 2)?);
        }
        for id in missing.iter() {
            names.put_if_absent(*id, None);
        }
    }
    Ok(batch
        .into_iter()
        .map(|l| LogLine {
            actor_name: l.actor.and_then(|a| names.get(&a).cloned().flatten()),
            target_name: l.target.and_then(|t| names.get(&t).cloned().flatten()),
            ..l
        })
        .collect())
}

/// A trade's side as its log line writes it (`Trades.offer`: `id:amount,` an item).
pub fn items_of(side: Option<&Value>) -> Vec<TradeItem> {
    let mut out = Vec::new();
    let Some(Value::Str(s)) = side else {
        return out;
    };
    for item in fastrsc_java::regex::split_char(s, ',', 0) {
        let Some(colon) = item.find(':').filter(|c| *c > 0) else {
            continue;
        };
        let id = fastrsc_java::number::parse_int(fastrsc_java::string::strip(&item[..colon]), 10);
        let amount = fastrsc_java::number::parse_long(fastrsc_java::string::strip(&item[colon + 1..]), 10);
        // A side the log holds otherwise than Trades.offer writes it keeps no items.
        if let (Ok(id), Ok(amount)) = (id, amount) {
            out.push(TradeItem { id, amount, noted: None });
        }
    }
    out
}

// ---- names ----

/// The characters of the account now named `name`, in `realm` or every realm; none for no name.
fn characters(c: &mut Conn, name: Option<&str>, realm: Option<&str>) -> Result<Option<Vec<i64>>, Error> {
    let Some(name) = name else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for rs in c.query(
        "SELECT ch.id FROM accounts a JOIN characters ch ON ch.account_id = a.id JOIN realms r ON r.id = ch.realm WHERE lower(a.username) = lower(?) AND (?::text IS NULL OR r.name = ?) ORDER BY ch.id",
        &[P::str(name), P::Str(realm.map(str::to_string)), P::Str(realm.map(str::to_string))],
    )? {
        out.push(get::long(&rs, 1)?);
    }
    if out.is_empty() && account_id_or_null(c, name)?.is_none() {
        return accounts::refuse(Refusal::NotFound, format!("no account is named {name}"));
    }
    Ok(Some(out))
}

/// The worlds asked, of `realm` where one is named: empty for every world, none for none.
fn worlds(c: &mut Conn, asked: &[i32], realm: Option<&str>) -> Result<Option<Vec<i32>>, Error> {
    let Some(realm) = realm else {
        return Ok(Some(asked.to_vec()));
    };
    let mut of: JavaHashSet<i32> = JavaHashSet::new();
    for rs in
        c.query("SELECT w.number FROM worlds w JOIN realms r ON r.id = w.realm WHERE r.name = ?", &[P::str(realm)])?
    {
        of.add(get::int(&rs, 1)?);
    }
    if !asked.is_empty() {
        of.retain(|w| asked.contains(w));
    }
    Ok(if of.is_empty() { None } else { Some(of.iter().copied().collect()) })
}

fn account_id(c: &mut Conn, name: &str) -> Result<i64, Error> {
    match account_id_or_null(c, name)? {
        Some(id) => Ok(id),
        None => accounts::refuse(Refusal::NotFound, format!("no account is named {name}")),
    }
}

fn account_id_or_null(c: &mut Conn, name: &str) -> Result<Option<i64>, Error> {
    let found = c.query("SELECT id FROM accounts WHERE lower(username) = lower(?)", &[P::str(name)])?;
    match found.first() {
        Some(rs) => Ok(Some(get::long(rs, 1)?)),
        None => Ok(None),
    }
}

/// The user of the account `account`: a staff row's issuer is by user, whichever way their session signed in.
fn user_of(c: &mut Conn, account: i64) -> Result<i64, Error> {
    let found = c.query("SELECT user_id FROM accounts WHERE id = ?", &[P::Long(account)])?;
    Ok(get::long(first(&found)?, 1)?)
}

fn character_account(c: &mut Conn, character: i64) -> Result<Option<i64>, Error> {
    let found = c.query("SELECT account_id FROM characters WHERE id = ?", &[P::Long(character)])?;
    match found.first() {
        Some(rs) => Ok(Some(get::long(rs, 1)?)),
        None => Ok(None),
    }
}

// ---- small things ----

fn group(rank: i32) -> String {
    accounts::group_name(rank)
}

fn arg(key: &str, value: Option<&str>) -> Result<String, Error> {
    match value {
        Some(v) if !fastrsc_java::string::is_blank(v) && fastrsc_java::string::length(v) <= 64 => {
            Ok(fastrsc_java::string::strip(v).to_string())
        }
        _ => accounts::refuse(Refusal::Rules, format!("{key} is 1 to 64 characters")),
    }
}

fn like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// A list's name filter as a pattern of the names it starts, lower case; none for none given.
fn starts(name: Option<&str>) -> Result<Option<String>, Error> {
    match name {
        Some(n) if !fastrsc_java::string::is_blank(n) => {
            Ok(Some(format!("{}%", like(&fastrsc_java::string::to_lower_case(&arg("q", Some(n))?)))))
        }
        _ => Ok(None),
    }
}

/// A cursor's `parts` numbers, colon-separated; anything else is refused.
pub fn cursor(cursor: &str, parts: usize) -> Result<Vec<i64>, Error> {
    let f = fastrsc_java::regex::split_char(cursor, ':', -1);
    if f.len() != parts {
        return accounts::refuse(Refusal::Rules, "not a cursor");
    }
    let mut out = Vec::with_capacity(parts);
    for x in f {
        match fastrsc_java::number::parse_long(x, 10) {
            Ok(v) => out.push(v),
            Err(_) => return accounts::refuse(Refusal::Rules, "not a cursor"),
        }
    }
    Ok(out)
}

/// A detail's text as a map, none for none or for JSON that is no map; malformed JSON thrown as `Json.Malformed`.
fn map(text: Option<&str>) -> Result<Option<Value>, Error> {
    let Some(text) = text else {
        return Ok(None);
    };
    match json::read(text) {
        Ok(v @ Value::Map(_)) => Ok(Some(v)),
        Ok(_) => Ok(None),
        Err(e) => Err(Fault::new(fastrsc_server::fault::Kind::Runtime, staff_edits::MALFORMED, Some(e.message)).into()),
    }
}
