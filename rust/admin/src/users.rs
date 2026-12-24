//! `fastrsc.backbone.admin.Users`: the users who own accounts (docs/2026-11-27-users-and-accounts.md): a person, who
//! signs in to the website with a provider's login (Discord), owns accounts, may have up to their online limit's
//! characters logged in in each realm, and holds the rank, the ban and the mutes (`AccountRows.change`), and upstream's
//! game password, which the world's own login, registration and password change keep and check and no page of the
//! website sets or shows.
//!
//! Three callers: the website's own pages for the user signed in ([`Users::sign_in`], [`Users::user`],
//! [`Users::create_account`], [`Users::history`]); staff with the `USERS` capability ([`Users::find`],
//! [`Users::look`], [`Users::link`], [`Users::unlink`], [`Users::set_online_limit`]), every call of theirs a staff
//! row; and the operator's tools (`UsersCli`), as the Owner. A change of what a game login reads (the rank, the ban)
//! is an account change of each of the user's accounts, so every world learns of it as it commits; a login and the
//! policy are the website's alone, and the online limit each world's claim reads as it counts (`online_admits`,
//! V31__online_limit_per_realm.sql).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Weak};

use fastrsc_backbone::bus::{EVERY_WORLD, Message};
use fastrsc_backbone::database::Database;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_backbone::store::account_rows::{self, Sanction, UserState};
use fastrsc_backbone::store::{pg_character_store, session_token_rows};
use fastrsc_importer::import_policy;
use fastrsc_importer::importer;
use fastrsc_server::fault::{Fault, Kind as FaultKind};
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::StoreError;
use fastrsc_server::persist::character_store::{Flag, FlagChange, FlagMode};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::staff::sanction_reach::{self, Kind as Reach};
use fastrsc_server::staff::staff_rules::{self, Capability};
use fastrsc_server::view::combat_level_masked;
use tokio_postgres::Row;
use tokio_postgres::types::Type;

use crate::accounts::{self, Accounts, Clock, Error, Refusal, Refused, VIEW_AS_VIA, refuse};
use crate::json::{self, Value};
use crate::staff_actor::StaffActor;
use crate::staff_rule_rows;

/// Upstream's Transfer iron man mode, which no hiscores list (IronmanMode.java:8, HiscoresController.php:156).
const IRON_TRANSFER: i32 = 4;

/// How far back a session may have begun for [`Users::realm_stats`] to count it: 30 days.
const RECENT_LOOKBACK_MS: i64 = 30 * 86_400_000;

/// `Users.Stack`: a stack of items: the item, how many, whether a bank note, and whether worn (wielded) where it lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub id: i32,
    pub amount: i32,
    pub noted: bool,
    pub worn: bool,
}

/// `Users.CharacterDetail`: a character as its last save left it ([`Users::character`]): its skills' current and
/// maximum levels and whole experience in the world's skill order, its combat level (the game's, [`combat_level`]),
/// quest points and fatigue (the client's percent), its inventory and bank in slot order, what it wears (the equipment
/// tab's items, then the inventory's worn ones), and its tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterDetail {
    pub account: String,
    pub realm: String,
    pub skill_cur: Vec<i32>,
    pub skill_max: Vec<i32>,
    pub skill_xp: Vec<i64>,
    pub combat_level: i32,
    pub quest_points: i32,
    pub fatigue: i32,
    pub inventory: Vec<Stack>,
    pub bank: Vec<Stack>,
    pub worn: Vec<Stack>,
    pub x: i32,
    pub y: i32,
}

/// `Users.Login`: a provider's login of a user's, as the provider last named it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Login {
    pub id: i64,
    pub provider: String,
    pub subject: String,
    pub username: String,
    pub display_name: String,
    pub avatar: String,
    pub linked_ms: i64,
    pub last_used_ms: i64,
}

/// `Users.Online`: where a character is online: its world's number and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Online {
    pub world: i32,
    pub world_name: String,
}

/// `Users.Character`: a character of an account, in one realm: its total level (the sum of its skills' maxima), its
/// combat level (the game's, of its max levels under its realm's conf; 0 where the conf's is not modelled), its quest
/// points, where it is online now (none for nowhere), when it was last seen: now while online, else its last
/// session's end, else its last login (epoch ms; 0 for never), and the world it is on, else the one its last session
/// was on (none for none in the login history).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Character {
    pub realm: String,
    pub id: i64,
    pub total_level: i32,
    pub combat_level: i32,
    pub quest_points: i32,
    pub online: Option<Online>,
    pub last_seen_ms: i64,
    pub last_world: Option<i32>,
}

/// `Users.OwnedAccount`: an account a user owns, with its character in each realm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedAccount {
    pub id: i64,
    pub name: String,
    pub created_ms: i64,
    pub characters: Vec<Character>,
}

/// `Users.OnlineLimit`: how many of the user's characters are logged in in each realm they have one in, by the
/// realm's name, and how many may be in each realm: its admin's `override`, else the policy's default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineLimit {
    pub online: BTreeMap<String, i32>,
    pub limit: i32,
    pub r#override: Option<i32>,
}

/// `Users.User`: a user as its page and staff see it: its handle, label, rank, ban and mute ends (0 none, -1 for
/// good, else epoch ms), its online limit, when it may make its next account on the website (epoch ms, 0 now), its
/// logins and its accounts; the reason the ban in force was given on the website, none for none; and whether it is a
/// test login ([`Users::create_test`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub id: i64,
    pub handle: String,
    pub label: String,
    pub rank: i32,
    pub group_name: String,
    pub banned_until: i64,
    pub mute_expires: i64,
    pub global_mute: i64,
    pub created_ms: i64,
    pub online_limit: OnlineLimit,
    pub next_create_ms: i64,
    pub logins: Vec<Login>,
    pub accounts: Vec<OwnedAccount>,
    pub ban_reason: Option<String>,
    pub test: bool,
}

/// `Users.Found`: a user found by staff: enough to tell them apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub id: i64,
    pub handle: String,
    pub label: String,
    pub rank: i32,
    pub group_name: String,
    pub logins: Vec<Login>,
    pub accounts: Vec<String>,
    pub test: bool,
}

/// `Users.Policy`: the sign-up rules (`signup_policy`): the online limit of a user with none set, whether making an
/// account on the website needs a linked login, and its pace: at most `create_burst` accounts at once, then one more
/// each `create_refill_seconds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub default_online_limit: i32,
    pub accounts_need_login: bool,
    pub create_burst: i32,
    pub create_refill_seconds: i32,
}

impl Policy {
    /// When a user whose creation bucket is full again at `bucket_full_ms` may make their next account: now or
    /// before when one is free.
    fn next_create(&self, bucket_full_ms: i64) -> i64 {
        bucket_full_ms.wrapping_sub(
            (i64::from(self.create_burst) - 1).wrapping_mul(i64::from(self.create_refill_seconds)).wrapping_mul(1000),
        )
    }
}

/// `Users.Proved`: what a provider's grant proved of a person: the provider, its subject id, and the names and avatar
/// it gave; each none where the caller gave none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proved {
    pub provider: Option<String>,
    pub subject: Option<String>,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar: Option<String>,
}

impl Proved {
    pub fn of(provider: &str, subject: &str, username: &str, display_name: &str, avatar: &str) -> Proved {
        Proved {
            provider: Some(provider.to_string()),
            subject: Some(subject.to_string()),
            username: Some(username.to_string()),
            display_name: Some(display_name.to_string()),
            avatar: Some(avatar.to_string()),
        }
    }
}

/// `Users.SignedIn`: a sign-in: the user, its login, and whether this sign-in made the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedIn {
    pub user: i64,
    pub login: i64,
    pub made: bool,
}

/// `Users.GameSession`: a game session of one of the user's accounts, from the login history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameSession {
    pub login_ms: i64,
    pub logout_ms: i64,
    pub ended: String,
    pub account: String,
    pub realm: String,
    pub world: i32,
    pub ip: String,
    pub client: String,
}

const MAX_LABEL: usize = 64;
const MAX_FIELD: usize = 128;
const MAX_FOUND: i32 = 50;

/// What a step of a sign-in or of a related ban or mute ends in other than its answer: an error, a sign-in that lost
/// the race to make its subject's user (its transaction rolled back, the sign-in reading again), or a related user
/// passed over, and why.
enum Flow {
    Failed(Error),
    Raced,
    Passed(Passed, String),
}

impl Flow {
    /// The error this is; a race or a pass that escapes the step that handles it is a programming bug.
    fn error(self) -> Error {
        match self {
            Flow::Failed(e) => e,
            Flow::Raced => Error::Thrown(Fault::illegal_state("a sign-in's race escaped its retry")),
            Flow::Passed(_, label) => {
                Error::Thrown(Fault::illegal_state(format!("{label} passed over outside a related sanction")))
            }
        }
    }
}

impl<E: Into<Error>> From<E> for Flow {
    fn from(e: E) -> Flow {
        Flow::Failed(e.into())
    }
}

/// The store error a [`Flow`] kept beside a store callback or a transaction stands in as.
const KEPT: &str = "a users step, kept beside the transaction";

/// `f` as a store callback's failure: a `SQLException` and a store's error as they are, any other kept in `kept`.
fn keep(f: Flow, kept: &mut Option<Flow>) -> Failure {
    match f {
        Flow::Failed(Error::Sql(e)) => Failure::Sql(e),
        Flow::Failed(Error::Store(e)) => Failure::Thrown(e),
        other => {
            *kept = Some(other);
            Failure::Thrown(StoreError::IllegalState(KEPT.to_string()))
        }
    }
}

/// The flow a store call failed with: the one `kept` holds where it stands in for it ([`keep`]).
fn taken_back(f: Failure, kept: &mut Option<Flow>) -> Flow {
    match (f, kept.take()) {
        (Failure::Thrown(StoreError::IllegalState(m)), Some(k)) if m == KEPT => k,
        (f, _) => Flow::Failed(f.into()),
    }
}

/// [`accounts::tx`] of a step that may end in a [`Flow`].
fn flow_tx<T>(db: &Database, mut work: impl FnMut(&mut Conn) -> Result<T, Flow>) -> Result<T, Flow> {
    let mut kept = None;
    let out = db.tx(|c| {
        kept = None;
        work(c).map_err(|f| keep(f, &mut kept))
    });
    out.map_err(|e| match kept.take() {
        Some(k) if e == StoreError::IllegalState(KEPT.to_string()) => k,
        _ => Flow::Failed(Error::Store(e)),
    })
}

/// `rs.next()` read past: pgjdbc's refusal of a getter on no row.
fn first(rows: &[Row]) -> Result<&Row, SqlError> {
    rows.first().ok_or_else(|| {
        SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next.")
    })
}

fn illegal_state(message: impl Into<String>) -> Error {
    Error::Thrown(Fault::illegal_state(message))
}

fn null_pointer() -> Error {
    Error::Thrown(Fault::null_pointer())
}

fn no_such_element() -> Error {
    Error::Thrown(Fault::new(
        FaultKind::Runtime,
        "java.util.NoSuchElementException",
        Some("No value present".to_string()),
    ))
}

/// `a[i]` of a Java array: an `ArrayIndexOutOfBoundsException` past its end.
fn at<T: Copy>(a: &[T], i: usize) -> Result<T, Error> {
    a.get(i).copied().ok_or_else(|| {
        Error::Thrown(Fault::new(
            FaultKind::Runtime,
            "java.lang.ArrayIndexOutOfBoundsException",
            Some(format!("Index {i} out of bounds for length {}", a.len())),
        ))
    })
}

/// `(Boolean[]) rs.getArray(column).getArray()`: none for a null array; an element may be null.
fn booleans(row: &Row, column: usize) -> Result<Option<Vec<Option<bool>>>, Error> {
    row.try_get::<_, Option<Vec<Option<bool>>>>(column - 1)
        .map_err(|e| SqlError::new(None, format!("column {column}: {e}")).into())
}

/// `longs(Array)`: each element's `longValue`; a null array or element a `NullPointerException`.
fn longs(row: &Row, column: usize) -> Result<Vec<i64>, Error> {
    let ty = row.columns()[column - 1].type_().clone();
    let read: Option<Vec<Option<i64>>> = match ty {
        Type::INT2_ARRAY => row
            .try_get::<_, Option<Vec<Option<i16>>>>(column - 1)
            .map(|v| v.map(|v| v.into_iter().map(|x| x.map(i64::from)).collect())),
        Type::INT4_ARRAY => row
            .try_get::<_, Option<Vec<Option<i32>>>>(column - 1)
            .map(|v| v.map(|v| v.into_iter().map(|x| x.map(i64::from)).collect())),
        _ => row.try_get::<_, Option<Vec<Option<i64>>>>(column - 1),
    }
    .map_err(|e| SqlError::new(None, format!("column {column}: {e}")))?;
    read.ok_or_else(null_pointer)?.into_iter().map(|v| v.ok_or_else(null_pointer)).collect()
}

/// `Users`: the users over the deployment's store, for the accounts that hold them.
pub struct Users {
    accounts: Weak<Accounts>,
    db: Database,
    clock: Clock,
}

impl Users {
    pub(crate) fn new(accounts: Weak<Accounts>, db: Database, clock: Clock) -> Users {
        Users { accounts, db, clock }
    }

    fn accounts(&self) -> Arc<Accounts> {
        self.accounts.upgrade().expect("the accounts outlive their users")
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    // ---- signing in ----

    /// The user whose login `p` names, its names and avatar brought up to date and its last use now; a user made with
    /// that login when none has it, its label the login's display name. Two first sign-ins of one subject at once make
    /// one user: the second finds the first's login.
    pub fn sign_in(&self, p: &Proved) -> Result<SignedIn, Error> {
        self.sign_in_making(p, true)?.ok_or_else(null_pointer)
    }

    /// `signIn(p, make)`: as [`Users::sign_in`], but with `make` false a login no user has makes none: none, and
    /// nothing written.
    pub fn sign_in_making(&self, p: &Proved, make: bool) -> Result<Option<SignedIn>, Error> {
        let provider = field("provider", p.provider.as_deref(), 32)?;
        let subject = field("subject", p.subject.as_deref(), MAX_FIELD)?;
        let username = clip(p.username.as_deref());
        let display = clip(p.display_name.as_deref());
        let avatar = clip(p.avatar.as_deref());
        let now = self.now();
        let mut attempt = 0;
        loop {
            let tried = flow_tx(&self.db, |c| {
                let found = c.query(
                    "UPDATE user_logins SET username = ?, display_name = ?, avatar = ?, last_used_ms = ? WHERE provider = ? AND subject = ? RETURNING id, user_id",
                    &[
                        P::str(&username),
                        P::str(&display),
                        P::str(&avatar),
                        P::Long(now),
                        P::str(&provider),
                        P::str(&subject),
                    ],
                )?;
                if let Some(rs) = found.first() {
                    return Ok(Some(SignedIn { user: get::long(rs, 2)?, login: get::long(rs, 1)?, made: false }));
                }
                if !make {
                    return Ok(None);
                }
                let chosen = if display.is_empty() {
                    if username.is_empty() { format!("{provider} {subject}") } else { username.clone() }
                } else {
                    display.clone()
                };
                let made = c.query(
                    "INSERT INTO users (label, created_ms) VALUES (?, ?) RETURNING id",
                    &[P::str(&label(&chosen)), P::Long(now)],
                )?;
                let user = get::long(first(&made)?, 1)?;
                let linked = c.query(
                    "INSERT INTO user_logins (user_id, provider, subject, username, display_name, avatar, linked_ms, last_used_ms) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (provider, subject) DO NOTHING RETURNING id",
                    &[
                        P::Long(user),
                        P::str(&provider),
                        P::str(&subject),
                        P::str(&username),
                        P::str(&display),
                        P::str(&avatar),
                        P::Long(now),
                        P::Long(now),
                    ],
                )?;
                let Some(rs) = linked.first() else {
                    // Another sign-in of the subject made its user first: this one's is rolled back, and theirs found.
                    return Err(Flow::Raced);
                };
                account_rows::user_row(
                    c,
                    None,
                    user,
                    Some(&label(&display)),
                    Some(user),
                    "user_made",
                    &format!(
                        "{{\"provider\": {}, \"subject\": {}}}",
                        json::write(&Value::from(provider.as_str())),
                        json::write(&Value::from(subject.as_str()))
                    ),
                )?;
                Ok(Some(SignedIn { user, login: get::long(rs, 1)?, made: true }))
            });
            match tried {
                Err(Flow::Raced) => {}
                other => return other.map_err(Flow::error),
            }
            if attempt > 3 {
                return Err(illegal_state(format!("the sign-in of {provider} {subject} raced too often")));
            }
            attempt += 1;
        }
    }

    // ---- reads ----

    /// The user `id` as its page shows it.
    pub fn user(&self, id: i64) -> Result<User, Error> {
        accounts::snapshot(&self.db, |c| self.user_in(c, id))
    }

    /// `userOf`: the user whose handle is `handle`, for a staff route (`op`) that needs `capability`: refused
    /// ([`Refusal::Forbidden`]) below it before the handle is looked up, so that a caller below it is answered alike
    /// whether or not the handle names a user. A handle that names none is a staff row (`user_lookup`) and refused
    /// ([`Refusal::NotFound`]).
    pub fn user_of(
        &self,
        staff: &StaffActor,
        capability: Capability,
        op: &str,
        handle: Option<&str>,
    ) -> Result<i64, Error> {
        let id = accounts::tx(&self.db, |c| {
            if !staff_rule_rows::read_in(c)?.allows(staff.group(), capability) {
                return refuse(
                    Refusal::Forbidden,
                    format!("{}'s group ({}) may not {}", staff.name(), staff.group(), capability.key()),
                );
            }
            let found = match handle {
                None => None,
                Some(h) => one(c, "SELECT id FROM users WHERE handle = ?", P::str(h))?,
            };
            if found.is_none() {
                let d = Value::map()
                    .with("read", op)
                    .with("by_handle", handle)
                    .with("error", "not_found")
                    .with("session", staff.session())
                    .with("peer", staff.peer());
                account_rows::staff_row_of_user(
                    c,
                    0,
                    None,
                    Some(staff.name()),
                    None,
                    Some(staff.user_id()),
                    None,
                    Some("user_lookup"),
                    &json::write(&d),
                )?;
            }
            Ok(found)
        })?;
        id.ok_or_else(|| Refused::new(Refusal::NotFound, "no such user").into())
    }

    /// `handleOf`: user `id`'s handle.
    pub(crate) fn handle_of(c: &mut Conn, id: i64) -> Result<String, Error> {
        let rows = c.query("SELECT handle FROM users WHERE id = ?", &[P::Long(id)])?;
        let Some(rs) = rows.first() else {
            return refuse(Refusal::NotFound, "no such user");
        };
        Ok(get::string(rs, 1)?)
    }

    /// `user(Connection, long)`: [`Users::user`] inside `c`'s transaction.
    pub fn user_in(&self, c: &mut Conn, id: i64) -> Result<User, Error> {
        let rows = c.query(
            "SELECT label, rank, banned_until_ms, created_ms, online_limit, mute_until_ms, global_mute_until_ms, create_bucket_full_ms, handle, test FROM users WHERE id = ?",
            &[P::Long(id)],
        )?;
        let Some(rs) = rows.first() else {
            return refuse(Refusal::NotFound, "no such user");
        };
        let handle = get::string(rs, 9)?;
        let test = get::bool(rs, 10)?;
        let label = get::string(rs, 1)?;
        let rank = get::int(rs, 2)?;
        let banned = get::long(rs, 3)?;
        let created = get::long(rs, 4)?;
        let r#override = get::opt_int(rs, 5)?;
        let mute_expires = get::long(rs, 6)?;
        let global_mute = get::long(rs, 7)?;
        let bucket_full = get::long(rs, 8)?;
        let owned = self.owned(c, id)?;
        let policy = policy_in(c)?;
        let mut online: BTreeMap<String, i32> = BTreeMap::new();
        for a in &owned {
            for ch in &a.characters {
                *online.entry(ch.realm.clone()).or_insert(0) += i32::from(ch.online.is_some());
            }
        }
        let next = policy.next_create(bucket_full);
        let limit = OnlineLimit { online, limit: r#override.unwrap_or(policy.default_online_limit), r#override };
        let next_create_ms = if next > self.now() { next } else { 0 };
        let logins = Users::logins(c, id)?;
        let ban_reason = if banned == -1 || banned > self.now() { ban_reason(c, id, banned)? } else { None };
        Ok(User {
            id,
            handle,
            label,
            rank,
            group_name: accounts::group_name(rank),
            banned_until: banned,
            mute_expires,
            global_mute,
            created_ms: created,
            online_limit: limit,
            next_create_ms,
            logins,
            accounts: owned,
            ban_reason,
            test,
        })
    }

    /// The user's provider logins, by provider.
    pub fn logins(c: &mut Conn, user: i64) -> Result<Vec<Login>, Error> {
        let mut out = Vec::new();
        for rs in c.query(
            "SELECT id, provider, subject, username, display_name, avatar, linked_ms, last_used_ms FROM user_logins WHERE user_id = ? ORDER BY provider",
            &[P::Long(user)],
        )? {
            out.push(Login {
                id: get::long(&rs, 1)?,
                provider: get::string(&rs, 2)?,
                subject: get::string(&rs, 3)?,
                username: get::string(&rs, 4)?,
                display_name: get::string(&rs, 5)?,
                avatar: get::string(&rs, 6)?,
                linked_ms: get::long(&rs, 7)?,
                last_used_ms: get::long(&rs, 8)?,
            });
        }
        Ok(out)
    }

    /// The user's accounts by name, each with its characters by realm.
    fn owned(&self, c: &mut Conn, user: i64) -> Result<Vec<OwnedAccount>, Error> {
        let mut out: Vec<OwnedAccount> = Vec::new();
        let mut index: HashMap<i64, usize> = HashMap::new();
        for rs in c.query(
            "SELECT id, username, created_ws FROM accounts WHERE user_id = ? ORDER BY lower(username)",
            &[P::Long(user)],
        )? {
            let id = get::long(&rs, 1)?;
            let a = OwnedAccount {
                id,
                name: get::string(&rs, 2)?,
                created_ms: get::long(&rs, 3)?.wrapping_mul(1000),
                characters: Vec::new(),
            };
            match index.get(&id) {
                Some(&i) => out[i] = a,
                None => {
                    index.insert(id, out.len());
                    out.push(a);
                }
            }
        }
        if out.is_empty() {
            return Ok(Vec::new());
        }
        let now = self.now();
        let accounts = self.accounts();
        let ids: Vec<i64> = out.iter().map(|a| a.id).collect();
        // A character is online where the account's session is held by a live world of its realm.
        for rs in c.query(
            "SELECT ch.account_id, r.name, ch.id, (SELECT coalesce(sum(m), 0) FROM unnest(ch.skill_max) m), ch.quest_points, ch.last_login_ws, w.number, w.name, ch.skill_max, l.seen, l.world FROM characters ch JOIN realms r ON r.id = ch.realm LEFT JOIN game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm LEFT JOIN worlds w ON w.number = s.world AND w.realm = ch.realm AND w.up AND w.instance = s.instance AND w.heartbeat > now() - make_interval(secs => ?) AND ch.holder <> 0 LEFT JOIN LATERAL (SELECT coalesce(h.logout_ms, h.login_ms) seen, h.world FROM game_session_log h WHERE h.character_id = ch.id ORDER BY h.login_ms DESC LIMIT 1) l ON true WHERE ch.account_id = ANY (?) ORDER BY ch.account_id, r.name",
            &[P::Double(accounts.expiry().as_millis() as f64 / 1000.0), P::Longs(ids)],
        )? {
            let online = match get::opt_int(&rs, 7)? {
                Some(world) => Some(Online { world, world_name: get::string(&rs, 8)? }),
                None => None,
            };
            let seen = if online.is_some() {
                now
            } else {
                match get::opt_long(&rs, 10)? {
                    Some(seen) => seen,
                    None => get::long(&rs, 6)?.wrapping_mul(1000),
                }
            };
            let realm = get::string(&rs, 2)?;
            let last_world = match &online {
                Some(o) => Some(o.world),
                None => get::opt_int(&rs, 11)?,
            };
            let character = Character {
                id: get::long(&rs, 3)?,
                total_level: get::int(&rs, 4)?,
                combat_level: self.combat_level(&realm, &Users::ints(&rs, 9)?),
                quest_points: get::int(&rs, 5)?,
                realm,
                online,
                last_seen_ms: seen,
                last_world,
            };
            let i = *index.get(&get::long(&rs, 1)?).ok_or_else(null_pointer)?;
            out[i].characters.push(character);
        }
        Ok(out)
    }

    /// The newest `limit` game sessions of the user's accounts, those that began before `before_ms` (0: any).
    pub fn history(&self, user: i64, before_ms: i64, limit: i32) -> Result<Vec<GameSession>, Error> {
        let n = limit.clamp(1, 200);
        accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for rs in c.query(
                "SELECT l.login_ms, coalesce(l.logout_ms, 0), coalesce(l.logout_reason::text, ''), l.username, coalesce(r.name, ''), l.world, l.ip, coalesce(l.client_family, '') || CASE WHEN l.client_version IS NULL THEN '' ELSE ' ' || l.client_version END FROM game_session_log l LEFT JOIN realms r ON r.id = l.realm WHERE l.user_id = ? AND (? = 0 OR l.login_ms < ?) ORDER BY l.login_ms DESC LIMIT ?",
                &[P::Long(user), P::Long(before_ms), P::Long(before_ms), P::Int(n)],
            )? {
                out.push(GameSession {
                    login_ms: get::long(&rs, 1)?,
                    logout_ms: get::long(&rs, 2)?,
                    ended: get::string(&rs, 3)?,
                    account: get::string(&rs, 4)?,
                    realm: get::string(&rs, 5)?,
                    world: get::int(&rs, 6)?,
                    ip: get::string(&rs, 7)?,
                    client: fastrsc_java::string::strip(&get::string(&rs, 8)?).to_string(),
                });
            }
            Ok(out)
        })
    }

    /// One of the user's characters in full, as its last save left it: each skill's current and maximum level and its
    /// experience, in the world's skill order; the items it wears (the equipment's worn ones, then the inventory's);
    /// and where it stood. The character is account `account`'s (its name in any case) in realm `realm`. None for none
    /// of the user's.
    pub fn character(&self, user: i64, realm: &str, account: &str) -> Result<Option<CharacterDetail>, Error> {
        accounts::snapshot(&self.db, |c| {
            let rows = c.query(
                "SELECT a.username, r.name, ch.skill_cur, ch.skill_max, ch.skill_xp, ch.eq_item, ch.eq_amount, ch.eq_noted, ch.eq_worn, ch.inv_item, ch.inv_amount, ch.inv_noted, ch.inv_worn, ch.x, ch.y, ch.quest_points, ch.fatigue, b.item, b.amount, b.noted FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm LEFT JOIN character_banks b ON b.character_id = ch.id WHERE lower(a.username) = lower(?) AND r.name = ? AND a.user_id = ?",
                &[P::str(account), P::str(realm), P::Long(user)],
            )?;
            let Some(rs) = rows.first() else {
                return Ok(None);
            };
            let max = Users::ints(rs, 4)?;
            let xp: Vec<i64> = longs(rs, 5)?.into_iter().map(|v| v / 4).collect();
            let eq_item = Users::ints(rs, 6)?;
            let eq_amount = Users::ints(rs, 7)?;
            let eq_noted = booleans(rs, 8)?.ok_or_else(null_pointer)?;
            let eq_worn = booleans(rs, 9)?;
            let inv_item = Users::ints(rs, 10)?;
            let inv_amount = Users::ints(rs, 11)?;
            let inv_noted = booleans(rs, 12)?.ok_or_else(null_pointer)?;
            let inv_worn = booleans(rs, 13)?.ok_or_else(null_pointer)?;
            let mut worn = Vec::new();
            for (i, &id) in eq_item.iter().enumerate() {
                let is_worn = match &eq_worn {
                    None => true,
                    Some(w) => at(w, i)? == Some(true),
                };
                if is_worn {
                    worn.push(Stack {
                        id,
                        amount: at(&eq_amount, i)?,
                        noted: at(&eq_noted, i)? == Some(true),
                        worn: true,
                    });
                }
            }
            let mut inventory = Vec::new();
            for (i, &id) in inv_item.iter().enumerate() {
                let st = Stack {
                    id,
                    amount: at(&inv_amount, i)?,
                    noted: at(&inv_noted, i)? == Some(true),
                    worn: at(&inv_worn, i)? == Some(true),
                };
                inventory.push(st);
                if st.worn {
                    worn.push(st);
                }
            }
            let mut bank = Vec::new();
            if !get::is_null(rs, 18)? {
                let b_item = Users::ints(rs, 18)?;
                let b_amount = Users::ints(rs, 19)?;
                let b_noted = booleans(rs, 20)?.ok_or_else(null_pointer)?;
                for (i, &id) in b_item.iter().enumerate() {
                    bank.push(Stack {
                        id,
                        amount: at(&b_amount, i)?,
                        noted: at(&b_noted, i)? == Some(true),
                        worn: false,
                    });
                }
            }
            Ok(Some(CharacterDetail {
                account: get::string(rs, 1)?,
                realm: realm.to_string(),
                skill_cur: Users::ints(rs, 3)?,
                combat_level: self.combat_level(realm, &max),
                skill_max: max,
                skill_xp: xp,
                quest_points: get::int(rs, 16)?,
                fatigue: fatigue_percent(get::int(rs, 17)?),
                inventory,
                bank,
                worn,
                x: get::int(rs, 14)?,
                y: get::int(rs, 15)?,
            }))
        })
    }
}

/// The reason the ban that set `banned` was given on the website ([`Users::ban`]); none for none or for a ban in game.
fn ban_reason(c: &mut Conn, user: i64, banned: i64) -> Result<Option<String>, Error> {
    let rows = c.query(
        "SELECT detail ->> 'reason' FROM staff_actions WHERE user_id = ? AND action = 'ban' AND detail ->> 'banned_until_ms' = ? ORDER BY at DESC, id DESC LIMIT 1",
        &[P::Long(user), P::str(&banned.to_string())],
    )?;
    match rows.first() {
        Some(rs) => Ok(get::opt_string(rs, 1)?),
        None => Ok(None),
    }
}

/// `Player.MAX_FATIGUE`, the whole of fatigue, which the client shows as 100% (Player.java:109).
const MAX_FATIGUE: i32 = 150000;

fn fatigue_percent(fatigue: i32) -> i32 {
    (i64::from(fatigue.clamp(0, MAX_FATIGUE)) * 100 / i64::from(MAX_FATIGUE)) as i32
}

/// `Users.HiscoreTable`: a hiscores table ([`Users::hiscores`]): a realm's characters ranked one way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiscoreTable {
    /// By total level, then total experience.
    Overall,
    /// By one skill (its index in the world's skill order): whoever reached the experience limit first, then by
    /// experience; level 30 and over only.
    Skill(i32),
    /// By the kills of one NPC (its id).
    Npc(i32),
    /// By every NPC's kills.
    NpcOverall,
}

/// `Users.HiscoreRow`: a row of a hiscores table: its rank, the account's name, its level (0 for a kills table), and
/// its experience or kills.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiscoreRow {
    pub rank: i32,
    pub account: String,
    pub level: i32,
    pub value: i64,
    pub iron_mode: i32,
}

/// `Users.HiscorePage`: a page of a hiscores table: its rows, how many rows the table has (those whose name holds the
/// search, with one), the page shown (1 up), how many there are and the rows a page, and the rank of the name searched
/// for when a row is it exactly (none otherwise).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiscorePage {
    pub rows: Vec<HiscoreRow>,
    pub total: i32,
    pub page: i32,
    pub pages: i32,
    pub per_page: i32,
    pub found: Option<i32>,
}

/// A hiscores page's rows at the fewest (rsc.vet's, HiscoresController.php:161, paginate(21)).
pub const HISCORE_PAGE: i32 = 21;

/// A hiscores page's rows at the most: a tall window's table filled.
pub const HISCORE_PAGE_MAX: i32 = 100;

/// `TableSql.Order`: how a hiscores table orders its rows ([`TableSql::order`]).
#[derive(Clone, Copy)]
enum TableOrder {
    /// By value, then level, the highest first.
    ValueLevel,
    /// By the cap, the earliest first and none last, then value, the highest first.
    Cap,
    /// By value, the highest first.
    Value,
}

/// A hiscores table's terms over the eligible characters `e`: its level, value and cap, who is in it, and how it
/// orders its rows ([`TableSql::order`]).
struct TableSql {
    level: String,
    value: String,
    cap: String,
    where_: String,
    by: TableOrder,
}

impl TableSql {
    /// The table's order as terms ascending over the columns named `level`, `value` and `cap`; ties are the caller's
    /// (by the character made first).
    fn order(&self, level: &str, value: &str, cap: &str) -> Vec<String> {
        match self.by {
            TableOrder::ValueLevel => vec![format!("-{value}"), format!("-{level}")],
            TableOrder::Cap => vec![format!("coalesce({cap}, 9223372036854775807)"), format!("-{value}")],
            TableOrder::Value => vec![format!("-{value}")],
        }
    }
}

fn table_sql(table: HiscoreTable) -> TableSql {
    match table {
        HiscoreTable::Overall => TableSql {
            level: "(SELECT coalesce(sum(m), 0) FROM unnest(e.skill_max) m)".to_string(),
            value: "(SELECT least(div(coalesce(sum(v), 0), 4), 9223372036854775807)::bigint FROM unnest(e.skill_xp) v)"
                .to_string(),
            cap: "NULL::bigint".to_string(),
            where_: "true".to_string(),
            by: TableOrder::ValueLevel,
        },
        HiscoreTable::Skill(index) => {
            let i = index.wrapping_add(1);
            TableSql {
                level: format!("coalesce(e.skill_max[{i}], 0)"),
                value: format!("coalesce(e.skill_xp[{i}], 0) / 4"),
                cap: format!("CASE WHEN coalesce(e.exp_capped[{i}], 0) > 0 THEN e.exp_capped[{i}] END"),
                where_: format!("(e.skill_xp[{i}] >= 53452 OR coalesce(e.exp_capped[{i}], 0) > 0)"),
                by: TableOrder::Cap,
            }
        }
        HiscoreTable::Npc(id) => {
            let value = format!("coalesce(e.kill_count[array_position(e.kill_npc, {id})], 0)");
            TableSql {
                level: "0".to_string(),
                where_: format!("{value} > 0"),
                value,
                cap: "NULL::bigint".to_string(),
                by: TableOrder::Value,
            }
        }
        HiscoreTable::NpcOverall => TableSql {
            level: "0".to_string(),
            value: "e.npc_kills".to_string(),
            cap: "NULL::bigint".to_string(),
            where_: "e.npc_kills > 0".to_string(),
            by: TableOrder::Value,
        },
    }
}

/// `ELIGIBLE`: the characters a realm's hiscores list, as `e` (bound: the realm, now, the mode twice): those that
/// have logged in, whose user's ban is not in force and who has not hidden their account from the map, of no Transfer
/// iron man mode, of iron man mode `?` unless it is 0 ([`Users::hiscores`]).
fn eligible() -> String {
    format!(
        "WITH e AS (SELECT ch.*, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN users u ON u.id = a.user_id JOIN realms r ON r.id = ch.realm WHERE r.name = ? AND ch.last_login_ws > 0 AND (u.banned_until_ms = 0 OR u.banned_until_ms BETWEEN 1 AND ?) AND coalesce(ch.iron_mode, 0) <> {IRON_TRANSFER} AND (? = 0 OR ch.iron_mode = ?) AND NOT u.map_hidden)"
    )
}

/// `bind`: the eligible characters' parameters, then the name searched for twice.
fn bind(realm: &str, now: i64, mode: i32, name: Option<&str>) -> Vec<P> {
    let mut p = bind_eligible(realm, now, mode);
    p.push(P::Str(name.map(str::to_string)));
    p.push(P::Str(name.map(str::to_string)));
    p
}

fn bind_eligible(realm: &str, now: i64, mode: i32) -> Vec<P> {
    vec![P::str(realm), P::Long(now), P::Int(mode), P::Int(mode)]
}

/// `Users.HiscoreStanding`: a character's place in one hiscores table: its rank (none while the table does not list
/// it), level and value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiscoreStanding {
    pub rank: Option<i32>,
    pub level: i32,
    pub value: i64,
}

/// `Users.HiscoreCharacter`: a character on the hiscores ([`Users::hiscore_character`]): its account's name, its iron
/// man mode, its place in Overall, in each skill's table in the world's skill order, in every NPC's kills' (level 0),
/// and in the table of each NPC it has killed, by NPC id, the lowest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiscoreCharacter {
    pub account: String,
    pub iron_mode: i32,
    pub overall: HiscoreStanding,
    pub skills: Vec<HiscoreStanding>,
    pub npcs: HiscoreStanding,
    pub kills: Vec<NpcStanding>,
}

/// `Users.NpcStanding`: a character's place in one NPC's table ([`HiscoreTable::Npc`]): the NPC's id, its rank and
/// its kills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NpcStanding {
    pub npc: i32,
    pub rank: i32,
    pub kills: i64,
}

/// `Users.RealmStats`: a realm in figures ([`Users::realm_stats`]): its characters that played in the window, its
/// characters, when its longest-running live world started (none while none is up), and its experience rates (its
/// conf's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RealmStats {
    pub recent: i32,
    pub characters: i32,
    pub up_since_ms: Option<i64>,
    pub combat_xp_rate: f64,
    pub skilling_xp_rate: f64,
}

impl Users {
    /// A page of the realm's hiscores `table`, for iron man `mode` (0 for every character), as rsc.vet's hiscores
    /// rank them (Website-Portal, app/Http/HiscoresController.php):
    /// - characters that have logged in, which a character made with its account has not;
    /// - every user's, staff too (rsc.vet's take players only, group id 8 and up, :157), whose ban is not in force,
    ///   and who has not hidden their account from the public map (`::mapoptout`, the user's `map_hidden`); no
    ///   character of upstream's Transfer iron man mode (4, :156);
    /// - Overall by total experience, then total level (rsc.vet's by total level first, :159-160);
    /// - a skill by whoever reached the experience limit first (`exp_capped`, upstream's `capped_experience`), then
    ///   experience, level 30 and over (53452 quarter points, :263-273);
    /// - an NPC by its kills (:648-651), every NPC by the character's NPC kills (:604-614), more than none;
    /// - ties by the character made first.
    ///
    /// Experience is whole points, the stored quarter points over 4. With `name`, only the rows whose name holds it
    /// (any case), each keeping its rank in the whole table. `per` rows a page, held to [`HISCORE_PAGE`] to
    /// [`HISCORE_PAGE_MAX`]: page `page` the rows after `(page - 1) * per`.
    pub fn hiscores(
        &self,
        realm: &str,
        table: HiscoreTable,
        mode: i32,
        page: i32,
        per: i32,
        name: Option<&str>,
    ) -> Result<HiscorePage, Error> {
        let t = table_sql(table);
        let size = per.clamp(HISCORE_PAGE, HISCORE_PAGE_MAX);
        let ranked = format!(
            "{}, s AS (SELECT e.id, e.username, coalesce(e.iron_mode, 0) iron, {} level, {} value, {} cap FROM e WHERE {}), ranked AS (SELECT s.*, row_number() OVER (ORDER BY {}, s.id) rank FROM s), shown AS (SELECT ranked.*, row_number() OVER (ORDER BY rank) at, count(*) OVER () total FROM ranked WHERE ?::text IS NULL OR strpos(lower(username), lower(?::text)) > 0) ",
            eligible(),
            t.level,
            t.value,
            t.cap,
            t.where_,
            t.order("level", "value", "cap").join(", ")
        );
        let held = match name {
            Some(n) if !fastrsc_java::string::is_blank(n) => Some(fastrsc_java::string::strip(n).to_string()),
            _ => None,
        };
        let now = self.now();
        accounts::snapshot(&self.db, |c| {
            let mut found = None;
            let at = page.max(1);
            let mut rows = Vec::new();
            let mut total = 0;
            let mut params = bind(realm, now, mode, held.as_deref());
            params.push(P::Long(i64::from(at - 1).wrapping_mul(i64::from(size))));
            params.push(P::Long(i64::from(at).wrapping_mul(i64::from(size))));
            for rs in c.query(
                &format!(
                    "{ranked}SELECT rank, username, level, value, iron, total FROM shown WHERE at > ? AND at <= ? ORDER BY at"
                ),
                &params,
            )? {
                let row = HiscoreRow {
                    rank: get::long(&rs, 1)? as i32,
                    account: get::string(&rs, 2)?,
                    level: get::long(&rs, 3)? as i32,
                    value: get::long(&rs, 4)?,
                    iron_mode: get::int(&rs, 5)?,
                };
                total = get::long(&rs, 6)? as i32;
                if held.as_deref().is_some_and(|h| fastrsc_java::string::equals_ignore_case(&row.account, h)) {
                    found = Some(row.rank);
                }
                rows.push(row);
            }
            if rows.is_empty() {
                let counted =
                    c.query(&format!("{ranked}SELECT count(*) FROM shown"), &bind(realm, now, mode, held.as_deref()))?;
                total = get::long(first(&counted)?, 1)? as i32;
            }
            let pages = 1.max((total.wrapping_add(size) - 1) / size);
            Ok(HiscorePage { rows, total, page: at, pages, per_page: size, found })
        })
    }

    /// The realm's character of account `name` (any case) as the hiscores of every mode list it
    /// ([`Users::hiscores`], mode 0): its rank, level and experience in Overall and in each skill's table, and its
    /// rank and NPC kills in every NPC's table and in each NPC's it has killed, the rank each table's row for it would
    /// have; none for a character the hiscores do not list, or none.
    pub fn hiscore_character(&self, realm: &str, name: &str) -> Result<Option<HiscoreCharacter>, Error> {
        let now = self.now();
        accounts::snapshot(&self.db, |c| {
            let mut params = bind_eligible(realm, now, 0);
            params.push(P::str(name));
            let rows = c.query(
                &format!(
                    "{} SELECT e.id, e.username, coalesce(e.iron_mode, 0), coalesce(cardinality(e.skill_xp), 0) FROM e WHERE lower(e.username) = lower(?)",
                    eligible()
                ),
                &params,
            )?;
            let Some(rs) = rows.first() else {
                return Ok(None);
            };
            let id = get::long(rs, 1)?;
            let account = get::string(rs, 2)?;
            let iron = get::int(rs, 3)?;
            let skills = get::int(rs, 4)?;
            let mut tables = vec![table_sql(HiscoreTable::Overall)];
            for i in 0..skills {
                tables.push(table_sql(HiscoreTable::Skill(i)));
            }
            tables.push(table_sql(HiscoreTable::NpcOverall));
            // Each table's rank of the character: one more than the rows its order puts first, as hiscores ranks them.
            let mut terms = Vec::new();
            let mut counts = Vec::new();
            let mut shown = Vec::new();
            for (k, t) in tables.iter().enumerate() {
                terms.push(format!("{} l{k}, {} v{k}, {} c{k}, {} in{k}", t.level, t.value, t.cap, t.where_));
                let before = format!(
                    "({}, s.id) < ({}, m.id)",
                    t.order(&format!("s.l{k}"), &format!("s.v{k}"), &format!("s.c{k}")).join(", "),
                    t.order(&format!("m.l{k}"), &format!("m.v{k}"), &format!("m.c{k}")).join(", ")
                );
                counts.push(format!("count(*) FILTER (WHERE s.in{k} AND {before}) r{k}"));
                shown.push(format!("CASE WHEN m.in{k} THEN n.r{k} + 1 END, m.l{k}, m.v{k}"));
            }
            let sql = format!(
                "{}, s AS (SELECT e.id, {} FROM e), m AS (SELECT * FROM s WHERE id = ?), n AS (SELECT {} FROM s, m) SELECT {} FROM m, n",
                eligible(),
                terms.join(", "),
                counts.join(", "),
                shown.join(", ")
            );
            let mut params = bind_eligible(realm, now, 0);
            params.push(P::Long(id));
            let rows = c.query(&sql, &params)?;
            let Some(rs) = rows.first() else {
                return Ok(None);
            };
            let mut standings = Vec::new();
            for k in 0..tables.len() {
                standings.push(HiscoreStanding {
                    rank: get::opt_long(rs, 3 * k + 1)?.map(|r| r as i32),
                    level: get::long(rs, 3 * k + 2)? as i32,
                    value: get::long(rs, 3 * k + 3)?,
                });
            }
            // Each NPC's table's rank of the character, as hiscores ranks it: by kills, then the character made first.
            let mut kills = Vec::new();
            let mut params = bind_eligible(realm, now, 0);
            params.push(P::Long(id));
            params.push(P::Long(id));
            for rs in c.query(
                &format!(
                    "{}, m AS (SELECT k.npc, k.n FROM e, unnest(e.kill_npc, e.kill_count) WITH ORDINALITY k(npc, n, at) WHERE e.id = ? AND k.n > 0 AND k.at = array_position(e.kill_npc, k.npc)), o AS (SELECT e.id, k.npc, k.n FROM e, unnest(e.kill_npc, e.kill_count) WITH ORDINALITY k(npc, n, at) WHERE k.npc IN (SELECT npc FROM m) AND k.n > 0 AND k.at = array_position(e.kill_npc, k.npc)) SELECT m.npc, 1 + count(o.id) FILTER (WHERE o.n > m.n OR (o.n = m.n AND o.id < ?)), m.n FROM m LEFT JOIN o ON o.npc = m.npc GROUP BY m.npc, m.n ORDER BY m.npc",
                    eligible()
                ),
                &params,
            )? {
                kills.push(NpcStanding {
                    npc: get::int(&rs, 1)?,
                    rank: get::long(&rs, 2)? as i32,
                    kills: get::long(&rs, 3)?,
                });
            }
            let npcs = standings.pop().ok_or_else(no_such_element)?;
            let overall = standings.remove(0);
            Ok(Some(HiscoreCharacter { account, iron_mode: iron, overall, skills: standings, npcs, kills }))
        })
    }

    /// Each realm (by name, in the database's order of names) in figures: how many of its characters played in the
    /// `window_ms` before now (a game session of theirs in the login history began or ended in it, or has not ended;
    /// a session begun more than `RECENT_LOOKBACK_MS` before is not looked at, so the read stays within the
    /// history's last partitions), how many characters it has, and since when its longest-running live world (up, its
    /// heartbeat fresh) has run.
    pub fn realm_stats(&self, window_ms: i64) -> Result<Vec<(String, RealmStats)>, Error> {
        let now = self.now();
        let accounts = self.accounts();
        accounts::snapshot(&self.db, |c| {
            let mut out: Vec<(String, RealmStats)> = Vec::new();
            for rs in c.query(
                "SELECT r.name, (SELECT count(*) FROM characters ch WHERE ch.realm = r.id), (SELECT count(DISTINCT l.character_id) FROM game_session_log l WHERE l.realm = r.id AND l.login_ms >= ? AND (l.login_ms >= ? OR l.logout_ms IS NULL OR l.logout_ms >= ?)), (SELECT (extract(epoch FROM min(w.booted_at)) * 1000)::bigint FROM worlds w WHERE w.realm = r.id AND w.up AND w.heartbeat > now() - make_interval(secs => ?)) FROM realms r ORDER BY r.name",
                &[
                    P::Long(now.wrapping_sub(RECENT_LOOKBACK_MS)),
                    P::Long(now.wrapping_sub(window_ms)),
                    P::Long(now.wrapping_sub(window_ms)),
                    P::Double(accounts.expiry().as_millis() as f64 / 1000.0),
                ],
            )? {
                let realm = get::string(&rs, 1)?;
                let r = accounts.rules(&realm);
                let stats = RealmStats {
                    recent: get::long(&rs, 3)? as i32,
                    characters: get::long(&rs, 2)? as i32,
                    up_since_ms: get::opt_long(&rs, 4)?,
                    combat_xp_rate: r.combat_xp_rate,
                    skilling_xp_rate: r.skilling_xp_rate,
                };
                match out.iter_mut().find(|(n, _)| *n == realm) {
                    Some((_, s)) => *s = stats,
                    None => out.push((realm, stats)),
                }
            }
            Ok(out)
        })
    }

    /// `combatLevel(realm, max)`: the combat level of max levels `max` in `realm`, as its worlds count it
    /// (ViewUpdater.combatLevel); in SQL, [`combat_level_sql`], which must give the same.
    pub fn combat_level(&self, realm: &str, max: &[i32]) -> i32 {
        combat_level(max, self.accounts().rules(realm).combat_mask)
    }

    /// [`combat_level_sql`].
    pub fn combat_level_sql(skill_max: &str, mask: i32) -> String {
        combat_level_sql(skill_max, mask)
    }

    /// `ints(Array)`: an integer array column's elements; a null array or element a `NullPointerException`.
    pub fn ints(row: &Row, column: usize) -> Result<Vec<i32>, Error> {
        let read = row
            .try_get::<_, Option<Vec<Option<i32>>>>(column - 1)
            .map_err(|e| SqlError::new(None, format!("column {column}: {e}")))?;
        read.ok_or_else(null_pointer)?.into_iter().map(|v| v.ok_or_else(null_pointer)).collect()
    }
}

/// `combatLevel(int[], int)`: [`Users::combat_level`] under a realm's mask: 0 where it is negative (no combat level)
/// or the levels are too few.
pub fn combat_level(max: &[i32], mask: i32) -> i32 {
    if mask < 0 || max.len() < 7 { 0 } else { combat_level_masked(max, mask) }
}

/// `combatLevelSql`: [`combat_level`] as a SQL expression over the `integer[]` of max levels `skill_max`, under the
/// realm's `mask`, for an order by combat level. ViewUpdater.combatLevel's arithmetic in eighths, every figure there a
/// whole number of eighths, so its doubles are exact and these integers equal them. The combat level SQL test holds
/// the two equal.
pub fn combat_level_sql(skill_max: &str, mask: i32) -> String {
    if mask < 0 {
        return "0".to_string();
    }
    let attack = format!("({skill_max}[1] + {skill_max}[3])");
    let defense = format!("({skill_max}[2] + {skill_max}[4])");
    let range = if mask & 1 == 0 { "0".to_string() } else { format!("{skill_max}[5]") };
    let mage = format!(
        "({} + {})",
        if mask & 4 == 0 { "0".to_string() } else { format!("{skill_max}[6]") },
        if mask & 2 == 0 { "0".to_string() } else { format!("{skill_max}[7]") }
    );
    format!(
        "CASE WHEN cardinality({skill_max}) < 7 THEN 0 ELSE floor((CASE WHEN 2 * {attack} < 3 * {range} THEN 2 * {defense} + 3 * {range} ELSE 2 * ({attack} + {defense}) END + {mage}) / 8.0)::integer END"
    )
}

// ---- names and accounts ----

/// `Users.NameAnswer`: a name check's answer: whether the name is free, else why, as a code and as a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameAnswer {
    pub name: String,
    pub available: bool,
    pub code: Option<String>,
    pub reason: Option<String>,
}

/// A name another account has.
pub const TAKEN: &str = "taken";
/// `KEPT`: a name another account had, kept for it.
pub const KEPT_NAME: &str = "kept";

/// A name of `operator_local_accounts`, which the operator's tools make and a session from no public address may
/// play: no user takes one, as no world's registration does. A deliberate deviation (design §2, D-public-clients).
fn operator_local_why(name: &str) -> String {
    format!("{name} is kept for the operator's own accounts")
}

fn taken_why(name: &str, code: &str) -> String {
    if code == TAKEN {
        format!("{name} is taken")
    } else {
        format!("{name} was another account's name, and is kept for it")
    }
}

fn unavailable(c: &mut Conn, name: &str) -> Result<Option<&'static str>, Error> {
    if !c
        .query(
            "SELECT 1 FROM accounts WHERE lower(username) = lower(?) OR username_hash = ?",
            &[P::str(name), P::Long(username_to_hash(name))],
        )?
        .is_empty()
    {
        return Ok(Some(TAKEN));
    }
    if !c
        .query(
            "SELECT 1 FROM accounts WHERE lower(former_name) = lower(?) AND former_name <> '' UNION ALL SELECT 1 FROM account_former_names WHERE lower(former_name) = lower(?) LIMIT 1",
            &[P::str(name), P::str(name)],
        )?
        .is_empty()
    {
        return Ok(Some(KEPT_NAME));
    }
    Ok(None)
}

/// `Users.PlayToken`: a browser login token minted: the account it opens, which the client logs in as, and the
/// token, its password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayToken {
    pub account: String,
    pub token: String,
}

/// `Users.Playable`: the account a login token for a character opens, its name, and the realm it opens it in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playable {
    pub account: i64,
    pub name: String,
    pub realm: i16,
}

/// User `user`'s character of account `account` in world `world`'s realm as a login token to that world opens it, at
/// `now`: refused to a banned user ([`Refusal::Forbidden`]), and for a world the deployment has not or a character
/// not the user's there ([`Refusal::NotFound`]).
pub fn playable(c: &mut Conn, user: i64, account: &str, world: i32, now: i64) -> Result<Playable, Error> {
    let rows = c.query("SELECT banned_until_ms FROM users WHERE id = ?", &[P::Long(user)])?;
    let Some(rs) = rows.first() else {
        return refuse(Refusal::NotFound, "no such user");
    };
    if accounts::banned_at(get::long(rs, 1)?, now) {
        return refuse(Refusal::Forbidden, "a banned user plays no character");
    }
    let rows = c.query("SELECT realm FROM worlds WHERE number = ?", &[P::Int(world)])?;
    let Some(rs) = rows.first() else {
        return refuse(Refusal::NotFound, format!("no world {world}"));
    };
    let realm = get::short(rs, 1)?;
    let rows = c.query(
        "SELECT a.id, a.username FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE lower(a.username) = lower(?) AND ch.realm = ? AND a.user_id = ?",
        &[P::str(account), P::Short(realm), P::Long(user)],
    )?;
    let Some(rs) = rows.first() else {
        return refuse(Refusal::NotFound, "no such character of yours");
    };
    Ok(Playable { account: get::long(rs, 1)?, name: get::string(rs, 2)?, realm })
}

impl Users {
    /// Whether a user may take `name` for a new account: registration's rules under every realm's conf, a name only
    /// an Admin gives refused (`Accounts.nameRule`), and the name free across the deployment, as an account's name or
    /// its hash, and as any account's former name, which a login by it still finds (LoginRequest's former-name path).
    /// The refusal's `code` is the rule's (`Accounts.nameRuleCode`), [`TAKEN`] or [`KEPT_NAME`].
    pub fn name_check(&self, name: Option<&str>) -> Result<NameAnswer, Error> {
        let Some(name) = name else {
            return Ok(NameAnswer {
                name: String::new(),
                available: false,
                code: Some(importer::CHARACTERS.to_string()),
                reason: Some("no name".to_string()),
            });
        };
        let accounts = self.accounts();
        if let Some(code) = accounts.name_rule_code(name, false) {
            return Ok(NameAnswer {
                name: name.to_string(),
                available: false,
                code: Some(code.to_string()),
                reason: accounts.name_rule_given(name, false),
            });
        }
        if accounts.operator_local(name) {
            return Ok(NameAnswer {
                name: name.to_string(),
                available: false,
                code: Some(importer::NOT_ALLOWED.to_string()),
                reason: Some(operator_local_why(name)),
            });
        }
        let taken = accounts::snapshot(&self.db, |c| unavailable(c, name))?;
        Ok(match taken {
            None => NameAnswer { name: name.to_string(), available: true, code: None, reason: None },
            Some(t) => NameAnswer {
                name: name.to_string(),
                available: false,
                code: Some(t.to_string()),
                reason: Some(taken_why(name, t)),
            },
        })
    }

    /// A new account of the user's, named `name`, which claims the name in every realm; each realm makes its
    /// character at its first login there, as today. Refused when the name is not free ([`Users::name_check`];
    /// [`Refusal::Taken`] or [`Refusal::Rules`]), while the user's creation bucket is empty (`TooSoon`,
    /// [`Refused::too_soon`]), and, while the policy says so, when the user has no provider login and is no test
    /// login. The bucket holds the policy's burst and gains one back each refill; it is read and moved on under the
    /// user's row lock, so two creates at once never take its last together, and kept in the user's row, so a restart
    /// leaves it as it was. How many accounts a user owns is not limited. The website's alone: the operator's tools
    /// make accounts outside it (`Accounts.create`). Every world's account index learns of the account as it commits.
    pub fn create_account(
        &self,
        user: i64,
        name: Option<&str>,
        creation_ip: Option<&str>,
    ) -> Result<OwnedAccount, Error> {
        let n = name.unwrap_or("");
        let accounts = self.accounts();
        let mut rule = accounts.name_rule_given(n, false);
        if rule.is_none() && accounts.operator_local(n) {
            rule = Some(operator_local_why(n));
        }
        if let Some(rule) = rule {
            return refuse(Refusal::Rules, rule);
        }
        let ip = match creation_ip {
            Some(ip) if !fastrsc_java::string::is_blank(ip) => clip(Some(ip)),
            _ => "0.0.0.0".to_string(),
        };
        let now = self.now();
        let created = now / 1000;
        let mut after = Vec::new();
        let id = accounts::tx(&self.db, |c| {
            after.clear();
            let rows = c.query(
                "SELECT rank, create_bucket_full_ms, test FROM users WHERE id = ? FOR UPDATE",
                &[P::Long(user)],
            )?;
            let Some(rs) = rows.first() else {
                return refuse(Refusal::NotFound, "no such user");
            };
            let rank = get::int(rs, 1)?;
            let bucket_full = get::long(rs, 2)?;
            let test = get::bool(rs, 3)?;
            let policy = policy_in(c)?;
            // A test login never has one: View as is its only way in.
            if policy.accounts_need_login && !test && Users::logins(c, user)?.is_empty() {
                return refuse(Refusal::Forbidden, "link a login (Discord) before making an account");
            }
            let full = bucket_full.max(now);
            let next = policy.next_create(full);
            if next > now {
                return Err(Refused::too_soon(
                    format!(
                        "accounts are made {} at once, then one every {} s",
                        policy.create_burst, policy.create_refill_seconds
                    ),
                    next,
                )
                .into());
            }
            c.update(
                "UPDATE users SET create_bucket_full_ms = ? WHERE id = ?",
                &[
                    P::Long(full.wrapping_add(i64::from(policy.create_refill_seconds).wrapping_mul(1000))),
                    P::Long(user),
                ],
            )?;
            if let Some(why) = unavailable(c, n)? {
                return refuse(Refusal::Taken, taken_why(n, why));
            }
            let account = match pg_character_store::insert_account_of(c, user, n, username_to_hash(n), created, &ip) {
                Ok(account) => account,
                Err(Failure::Thrown(StoreError::NameTaken(_))) => {
                    return refuse(Refusal::Taken, format!("{n} is taken"));
                }
                Err(f) => return Err(f.into()),
            };
            let body = wire::account(&wire::Account {
                realm: String::new(),
                username: n.to_string(),
                former_name: String::new(),
                group_id: rank,
            })?;
            accounts.within(c, &mut after, Message::of(EVERY_WORLD, wire::ACCOUNT, body))?;
            for m in pg_character_store::new_characters(c, account, accounts.keys())? {
                accounts.within(c, &mut after, m)?;
            }
            account_rows::user_row(
                c,
                Some(account),
                user,
                Some("self"),
                Some(user),
                "account_made",
                &format!(
                    "{{\"name\": {}, \"ip\": {}}}",
                    json::write(&Value::from(n)),
                    json::write(&Value::from(ip.as_str()))
                ),
            )?;
            Ok(account)
        })?;
        accounts.flush(after)?;
        accounts::snapshot(&self.db, |c| self.owned(c, user))?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(no_such_element)
    }

    // ---- the browser client's login ----

    /// A browser login token for the user's character of account `account` (its name in any case) in world `world`'s
    /// realm, to log in to that world (`SessionTokenRows.mintBrowser`): bound to the website session `session`, whose
    /// end revokes it, opening a login for `unused_ms` and `idle_ms` after each use. Refused to a banned user
    /// ([`Refusal::Forbidden`]), and for a world the deployment has not or a character not the user's there
    /// ([`Refusal::NotFound`]).
    pub fn play_token(
        &self,
        user: i64,
        session: &str,
        account: &str,
        world: i32,
        unused_ms: i64,
        idle_ms: i64,
    ) -> Result<PlayToken, Error> {
        let now = self.now();
        accounts::tx(&self.db, |c| {
            let p = playable(c, user, account, world, now)?;
            let token = session_token_rows::mint_browser(c, user, p.account, p.realm, session, unused_ms, idle_ms)?;
            Ok(PlayToken { account: p.name, token })
        })
    }
}

// ---- staff ----

/// Refused when the user `user` is as senior as the staff member or more, and is not the staff member: a staff rank
/// other than a player's at or above the staff member's, as a staff command refuses its target
/// (Moderator.java:1240-1245, Event.java:1037). A login or an unlink of such a user is the operator's (`UsersCli`),
/// so an Admin cannot take an Owner's or another Admin's user.
fn outranks(c: &mut Conn, staff: &StaffActor, user: i64) -> Result<(), Error> {
    let rank = rank(c, user)?;
    if user != staff.user_id() && rank != staff_rules::USER && staff.group() >= rank {
        return refuse(
            Refusal::Forbidden,
            format!(
                "user {}'s group ({rank}) is not below {}'s ({}): the operator's tools change it",
                Users::handle_of(c, user)?,
                staff.name(),
                staff.group()
            ),
        );
    }
    Ok(())
}

/// Refused unless the staff member's group holds the `USERS` capability under the deployment's rules.
fn require(c: &mut Conn, staff: &StaffActor) -> Result<(), Error> {
    if !staff_rule_rows::read_in(c)?.held(staff.group()).contains(&Capability::Users) {
        return refuse(
            Refusal::Forbidden,
            format!("{}'s group ({}) may not {}", staff.name(), staff.group(), Capability::Users.key()),
        );
    }
    Ok(())
}

/// `Users.By`: how staff find a user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// A provider's subject id, exactly (a Discord user id).
    Subject,
    /// A provider login's username or display name, or the user's label, ignoring case, by its start.
    Login,
    /// An account's name or former name, ignoring case, exactly.
    Account,
    /// The user's handle.
    Handle,
}

impl By {
    /// `name()`: the Java constant's name.
    pub fn name(self) -> &'static str {
        match self {
            By::Subject => "SUBJECT",
            By::Login => "LOGIN",
            By::Account => "ACCOUNT",
            By::Handle => "HANDLE",
        }
    }
}

/// `Users.RankChange`: a rank change: the user, its label, and its group before and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankChange {
    pub user: i64,
    pub label: String,
    pub before: i32,
    pub after: i32,
}

/// `ServerConfiguration.MESSAGE_PREFIX` (ServerConfiguration.java:34), which no conf changes.
pub const MESSAGE_PREFIX: &str = "@gre@System message:@whi@ ";

/// The most minutes a staff member below Moderator bans or mutes for (Moderator.java:1235-1238,
/// PlayerModerator.java:449-452).
pub const WEEK_MINUTES: i64 = 10_080;

/// A length past ten years is for good: a ban of it needs a reason and a fresh sign-in, as one for good does.
pub const FOR_GOOD_PAST: i64 = 10 * 365 * 1440;

/// `asked` minutes of a `what`: -1 for good, 0 lifts it, else minutes, any past [`FOR_GOOD_PAST`] for good.
pub fn length(asked: i64, what: &str) -> Result<i64, Error> {
    if asked < -1 {
        return refuse(Refusal::Rules, format!("a {what} is -1 minutes (for good), 0 (lifted) or more"));
    }
    Ok(if asked > FOR_GOOD_PAST { -1 } else { asked })
}

/// `minutes` after `now` (ms); refused where it overflows.
pub fn plus(now: i64, minutes: i64) -> Result<i64, Error> {
    match minutes.checked_mul(60_000).and_then(|m| now.checked_add(m)) {
        Some(end) => Ok(end),
        None => refuse(Refusal::Rules, "a length too long"),
    }
}

/// The user's mute ending last of its regular and global ones: -1 for good, 0 for none.
fn longest_mute(found: &UserState) -> i64 {
    sanction_reach::later(account_rows::end_of(found.flags.mute_expires), account_rows::end_of(found.flags.global_mute))
}

/// A mute's end for `minutes`: -1 for good, `now` for a lift.
fn mute_end(minutes: i64, now: i64) -> Result<i64, Error> {
    if minutes == -1 {
        Ok(-1)
    } else if minutes == 0 {
        Ok(now)
    } else {
        plus(now, minutes)
    }
}

/// `Users.Sanctioned`: a ban or a mute made: the user, its label, the end now stored (-1 for good, 0 or a past time
/// for none), and how many of its characters were online, each kicked or told where it plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sanctioned {
    pub user: i64,
    pub label: String,
    pub until: i64,
    pub online: i32,
}

/// `Users.Related`: a ban or mute of the users related to one by address (`::banall`, `::muteall`), or its preview:
/// the user named, its label, whether its characters gave no address but local ones; the handles of the related users
/// acted on or passed over, which a confirmation of a preview names; the labels of the users changed (or, previewed,
/// to be changed); the labels of those passed over as already so, as staff ([`pass_over`]), and as held longer than
/// the staff member may change (`SanctionReach`); and, confirming a preview, the handles of the users previewed that
/// are related no longer and the labels of those related now that were not previewed, neither changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Related {
    pub user: i64,
    pub label: String,
    pub webclient_only: bool,
    pub users: Vec<String>,
    pub affected: Vec<String>,
    pub skipped: Vec<String>,
    pub staff: Vec<String>,
    pub longer: Vec<String>,
    pub gone: Vec<String>,
    pub unpreviewed: Vec<String>,
}

/// Why a related user was passed over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Passed {
    Already,
    Staff,
    Longer,
}

/// The user named and the users related to it by address, theirs in the order of their first character, and each
/// one's handle, the named user's among them.
struct RelatedFound {
    label: String,
    webclient_only: bool,
    users: Vec<i64>,
    handles: HashMap<i64, String>,
}

/// The most users a confirmation names.
pub const MAX_CONFIRMED: usize = 1_000;

/// The users a confirmation names, none for a preview; refused for neither, and for more than [`MAX_CONFIRMED`].
fn confirmed(preview: bool, users: Option<&[String]>) -> Result<Option<HashSet<String>>, Error> {
    if preview {
        return Ok(None);
    }
    let Some(users) = users else {
        return refuse(Refusal::Rules, "users is the handles a preview answered");
    };
    if users.len() > MAX_CONFIRMED {
        return refuse(Refusal::Rules, format!("users is at most {MAX_CONFIRMED} handles"));
    }
    Ok(Some(users.iter().cloned().collect()))
}

/// How recent a staff member's provider sign-in must be for a rank change, a login linked or unlinked or a ban for
/// good (docs/staff-pages.md, Step-up).
pub const STEP_UP_MS: i64 = 10 * 60_000;

/// `steppedUp(staff, now)`: refuses `staff` unless their session was started by a provider's sign-in within
/// [`STEP_UP_MS`] of `now`: a View as session (`Accounts.viewAs`) never was. A staff member's provider is never none
/// here, where Java's may be null and is refused alike.
pub fn stepped_up(staff: &StaffActor, now: i64) -> Result<(), Error> {
    if staff.provider() == VIEW_AS_VIA || now.wrapping_sub(staff.signed_in_ms()) > STEP_UP_MS {
        return refuse(Refusal::StepUp, "sign in again to do this");
    }
    Ok(())
}

/// Upstream's `isSuperMod`: Super Moderator and every group senior to it (Player.java:2002-2004).
fn is_super_mod(group: i32) -> bool {
    group == staff_rules::OWNER || group == staff_rules::ADMIN || group == staff_rules::SUPER_MOD
}

/// Upstream's `isMod`: Moderator and every group senior to it (Player.java:2006-2008).
fn is_mod(group: i32) -> bool {
    group == staff_rules::OWNER
        || group == staff_rules::ADMIN
        || group == staff_rules::SUPER_MOD
        || group == staff_rules::MOD
}

/// Refused with the line for a user of a staff rank at or above the staff member's, tested on the stored rank wherever
/// the user is: a deliberate deviation (design §2, U165).
fn outranked(staff: &StaffActor, found: &UserState, line: &str) -> Result<(), Error> {
    if sanction_reach::protects(staff.group(), found.rank) {
        return refuse(Refusal::Forbidden, line);
    }
    Ok(())
}

/// Refused for a mute shorter than the stored global mute (PlayerModerator.java:474-501).
fn in_force(found: &UserState, minutes: i64, now: i64) -> Result<(), Error> {
    if minutes != -1 && minutes != 0 {
        let current = account_rows::end_of(found.flags.global_mute);
        if current != 0 {
            let remaining = current.wrapping_sub(now) / 60_000;
            if remaining > minutes || current == -1 {
                // PlayerModerator.java:493-495.
                return refuse(
                    Refusal::InForce,
                    if current == -1 {
                        format!("{} has already been permanently muted", found.label)
                    } else {
                        format!("{} has already been muted and has {remaining} minutes remaining", found.label)
                    },
                );
            }
        }
    }
    Ok(())
}

/// A related user passed over as staff: the staff member's own user, and a staff rank at or above theirs, as the
/// game's `::banall` and `::muteall` pass them over (D-staff-rank-checks).
fn pass_over(staff: &StaffActor, user: i64, found: &UserState) -> Result<(), Flow> {
    if user == staff.user_id() || sanction_reach::protects(staff.group(), found.rank) {
        return Err(Flow::Passed(Passed::Staff, found.label.clone()));
    }
    Ok(())
}

/// A related user passed over by `::muteall` as already so: online, its mute covering this one
/// (PlayerModerator.java:576-588); offline, its stored mute covering it, or for a lift none stored (:600-618).
fn mute_covered(found: &UserState, covers: i64, now: i64, minutes: i64) -> Result<(), Flow> {
    let v = found.flags.mute_expires;
    let passed = if found.held {
        redundant(account_rows::end_of(v), covers, now, minutes == 0)
    } else if minutes == 0 {
        v.is_none()
    } else {
        v.is_some_and(|v| redundant(v, covers, now, false))
    };
    if passed {
        return Err(Flow::Passed(Passed::Already, found.label.clone()));
    }
    Ok(())
}

/// `isRestrictionRedundant` (SuperModerator.java:271-283, PlayerModerator.java:384-396): a lift where there is none,
/// or a ban or mute where one for good, or one lasting at least as long, holds.
fn redundant(existing: i64, new_expiry: i64, now: i64, lifting: bool) -> bool {
    if lifting {
        return existing == 0;
    }
    if existing == -1 {
        return true;
    }
    if new_expiry == -1 {
        return false;
    }
    existing > now && existing >= new_expiry
}

/// The user as stored, not held; refused for no such user.
fn user_state(c: &mut Conn, user: i64) -> Result<UserState, Error> {
    match account_rows::user_state(c, user)? {
        Some(u) => Ok(u),
        None => refuse(Refusal::NotFound, "no such user"),
    }
}

/// The user as stored, held where a world holds any of its accounts; refused for no such user.
fn held_state(c: &mut Conn, user: i64) -> Result<UserState, Error> {
    let u = user_state(c, user)?;
    let rows = c.query(
        "SELECT EXISTS (SELECT 1 FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE a.user_id = ? AND s.world IS NOT NULL)",
        &[P::Long(user)],
    )?;
    Ok(UserState { held: get::bool(first(&rows)?, 1)?, ..u })
}

/// A character's addresses as `::banall` takes them: its login and creation IPs, each as the worlds write it
/// (`ClientAddresses.canonical`, which takes the port off); none where neither relates anyone; else one that relates
/// no one stands for the other. One relates no one where `ClientAddresses.relatable` says so: 127.0.0.1, a login IP
/// never set, an address that names no host or does not read, and under `public_clients_only` any not public, as on
/// the worlds:
/// a deliberate deviation (design §2, D-related-addresses).
pub fn addresses(login_ip: &str, creation_ip: &str, public_only: bool) -> Vec<String> {
    let relatable = |ip: &str| {
        if fastrsc_addresses::client_addresses::relatable(ip, public_only) {
            fastrsc_addresses::client_addresses::canonical(ip)
        } else {
            None
        }
    };
    match (relatable(login_ip), relatable(creation_ip)) {
        (None, None) => Vec::new(),
        (Some(l), None) => vec![l.clone(), l],
        (None, Some(c)) => vec![c.clone(), c],
        (Some(l), Some(c)) => vec![l, c],
    }
}

/// A sanction's reason for its staff row: none, or at most `MAX_FIELD` characters.
fn reason(reason: Option<&str>) -> Result<String, Error> {
    let why = fastrsc_java::string::strip(reason.unwrap_or("")).to_string();
    if fastrsc_java::string::length(&why) > MAX_FIELD {
        return refuse(Refusal::Rules, format!("a reason is at most {MAX_FIELD} characters"));
    }
    Ok(why)
}

fn detail(mut d: Value, staff: &StaffActor) -> String {
    d.put("session", staff.session());
    d.put("peer", staff.peer());
    json::write(&d)
}

/// A staff row's detail of a provider login: its provider, its subject and its username where it has one.
fn login(provider: &str, subject: &str, username: &str) -> Vec<(String, String)> {
    let mut d = vec![("provider".to_string(), provider.to_string()), ("subject".to_string(), subject.to_string())];
    if !username.is_empty() {
        d.push(("login".to_string(), username.to_string()));
    }
    d
}

/// A staff row of a change to the user: by the staff member, or the operator's tools for none; its fields in their
/// keys' order.
fn audit(
    c: &mut Conn,
    staff: Option<&StaffActor>,
    user: i64,
    action: &str,
    mut fields: Vec<(String, String)>,
) -> Result<(), Error> {
    fields.sort_by(|a, b| fastrsc_java::string::compare_to(&a.0, &b.0).cmp(&0));
    let mut d = Value::map();
    for (k, v) in fields {
        d.put(k, v);
    }
    if let Some(s) = staff {
        d.put("session", s.session());
        d.put("peer", s.peer());
    }
    account_rows::staff_row_of_user(
        c,
        0,
        None,
        Some(staff.map_or("operator", |s| s.name())),
        None,
        staff.map(StaffActor::user_id),
        Some(user),
        Some(action),
        &json::write(&d),
    )?;
    Ok(())
}

fn test(c: &mut Conn, user: i64) -> Result<bool, Error> {
    let rows = c.query("SELECT test FROM users WHERE id = ?", &[P::Long(user)])?;
    Ok(match rows.first() {
        Some(rs) => get::bool(rs, 1)?,
        None => false,
    })
}

fn lock_user(c: &mut Conn, user: i64) -> Result<(), Error> {
    if c.query("SELECT 1 FROM users WHERE id = ? FOR UPDATE", &[P::Long(user)])?.is_empty() {
        return refuse(Refusal::NotFound, "no such user");
    }
    Ok(())
}

fn rank(c: &mut Conn, user: i64) -> Result<i32, Error> {
    let rows = c.query("SELECT rank FROM users WHERE id = ?", &[P::Long(user)])?;
    Ok(get::int(first(&rows)?, 1)?)
}

/// `delete(Connection, long, StaffActor)`: [`Users::delete`] in `c`'s transaction, the user's row locked; by the staff
/// member, or the operator for none.
fn delete_in(c: &mut Conn, user: i64, staff: Option<&StaffActor>) -> Result<(), Error> {
    let owned = one(c, "SELECT count(*) FROM accounts WHERE user_id = ?", P::Long(user))?;
    if let Some(owned) = owned.filter(|o| *o > 0) {
        let who = match staff {
            None => format!("user #{user}"),
            Some(_) => format!("user {}", Users::handle_of(c, user)?),
        };
        return refuse(
            Refusal::Rules,
            format!(
                "{who} owns {owned} account{}{}",
                if owned == 1 { "" } else { "s" },
                if staff.is_none() {
                    ": give each away first, the last with give --last"
                } else {
                    ": the operator gives each away first"
                }
            ),
        );
    }
    if rank(c, user)? <= staff_rules::OWNER {
        let owners = one(
            c,
            &format!("SELECT count(*) FROM users WHERE rank <= {} AND id <> ?", staff_rules::OWNER),
            P::Long(user),
        )?;
        if owners.is_none_or(|o| o == 0) {
            return refuse(Refusal::Rules, format!("user #{user} is the last Owner: make another first"));
        }
    }
    let rows = c.query("SELECT handle, label FROM users WHERE id = ?", &[P::Long(user)])?;
    let rs = first(&rows)?;
    let d = vec![("handle".to_string(), get::string(rs, 1)?), ("label".to_string(), get::string(rs, 2)?)];
    audit(c, staff, user, "user_deleted", d)?;
    c.update("DELETE FROM users WHERE id = ?", &[P::Long(user)])?;
    Ok(())
}

fn policy_in(c: &mut Conn) -> Result<Policy, Error> {
    let rows = c.query(
        "SELECT default_online_limit, accounts_need_login, create_burst, create_refill_seconds FROM signup_policy",
        &[],
    )?;
    Ok(match rows.first() {
        Some(rs) => Policy {
            default_online_limit: get::int(rs, 1)?,
            accounts_need_login: get::bool(rs, 2)?,
            create_burst: get::int(rs, 3)?,
            create_refill_seconds: get::int(rs, 4)?,
        },
        None => Policy {
            default_online_limit: 300,
            accounts_need_login: true,
            create_burst: 100,
            create_refill_seconds: 600,
        },
    })
}

fn one(c: &mut Conn, sql: &str, arg: P) -> Result<Option<i64>, Error> {
    let rows = c.query(sql, &[arg])?;
    Ok(match rows.first() {
        Some(rs) => Some(get::long(rs, 1)?),
        None => None,
    })
}

/// The one user labelled `label`; none for none, refused for two or more.
fn by_label(c: &mut Conn, label: &str) -> Result<Option<i64>, Error> {
    let rows = c.query("SELECT id FROM users WHERE label = ? ORDER BY id LIMIT 2", &[P::str(label)])?;
    let Some(rs) = rows.first() else {
        return Ok(None);
    };
    let id = get::long(rs, 1)?;
    if rows.len() > 1 {
        return refuse(Refusal::Rules, format!("two users or more are labelled {label}: name one by #<id>"));
    }
    Ok(Some(id))
}

impl Users {
    /// The users `q` names `by` way of, at most `MAX_FOUND`; a staff row of the lookup.
    pub fn find(&self, staff: &StaffActor, by: By, q: Option<&str>) -> Result<Vec<Found>, Error> {
        let query = fastrsc_java::string::strip(&field("q", q, MAX_FIELD)?).to_string();
        accounts::tx(&self.db, |c| {
            require(c, staff)?;
            let where_ = match by {
                By::Subject => "u.id IN (SELECT user_id FROM user_logins WHERE subject = ?)",
                By::Login => {
                    "u.id IN (SELECT user_id FROM user_logins WHERE lower(username) LIKE ? ESCAPE '\\' OR lower(display_name) LIKE ? ESCAPE '\\') OR lower(u.label) LIKE ? ESCAPE '\\'"
                }
                By::Account => {
                    "u.id IN (SELECT user_id FROM accounts WHERE lower(username) = lower(?) OR lower(former_name) = lower(?) UNION SELECT a.user_id FROM account_former_names f JOIN accounts a ON a.id = f.account_id WHERE lower(f.former_name) = lower(?))"
                }
                By::Handle => "u.handle = ?",
            };
            let params = match by {
                By::Subject | By::Handle => vec![P::str(&query)],
                By::Login => {
                    let like = format!("{}%", like(&fastrsc_java::string::to_lower_case(&query)));
                    vec![P::str(&like), P::str(&like), P::str(&like)]
                }
                By::Account => vec![P::str(&query), P::str(&query), P::str(&query)],
            };
            let mut out = Vec::new();
            for rs in c.query(
                &format!(
                    "SELECT u.id, u.label, u.rank, ARRAY(SELECT username FROM accounts WHERE user_id = u.id ORDER BY lower(username)), u.handle, u.test FROM users u WHERE {where_} ORDER BY u.id LIMIT {MAX_FOUND}"
                ),
                &params,
            )? {
                let id = get::long(&rs, 1)?;
                let rank = get::int(&rs, 3)?;
                let names: Vec<String> = get::strings(&rs, 4)?
                    .into_iter()
                    .map(|n| n.ok_or_else(null_pointer))
                    .collect::<Result<_, _>>()?;
                out.push(Found {
                    id,
                    handle: get::string(&rs, 5)?,
                    label: get::string(&rs, 2)?,
                    rank,
                    group_name: accounts::group_name(rank),
                    logins: Users::logins(c, id)?,
                    accounts: names,
                    test: get::bool(&rs, 6)?,
                });
            }
            let d = Value::map()
                .with("read", "users")
                .with("by", fastrsc_java::string::to_lower_case(by.name()))
                .with("q", query.as_str())
                .with("found", out.iter().map(|f| f.id).collect::<Vec<i64>>())
                .with("session", staff.session())
                .with("peer", staff.peer());
            account_rows::staff_row_of_user(
                c,
                0,
                None,
                Some(staff.name()),
                None,
                Some(staff.user_id()),
                None,
                Some("user_lookup"),
                &json::write(&d),
            )?;
            Ok(out)
        })
    }

    /// The user `id` as staff see it; a staff row of the lookup.
    pub fn look(&self, staff: &StaffActor, id: i64) -> Result<User, Error> {
        accounts::tx(&self.db, |c| {
            require(c, staff)?;
            let u = self.user_in(c, id)?;
            account_rows::staff_row_of_user(
                c,
                0,
                None,
                Some(staff.name()),
                None,
                Some(staff.user_id()),
                Some(id),
                Some("user_lookup"),
                &format!(
                    "{{\"read\": \"user\", \"session\": {}, \"peer\": {}}}",
                    json::write(&Value::from(staff.session())),
                    json::write(&Value::from(staff.peer()))
                ),
            )?;
            Ok(u)
        })
    }

    /// The user's login of `provider` taken off, and the website sessions it started ended: the person signs in with
    /// it no more (an admin's recovery: a lost or taken provider account). Refused for a user with no such login. By
    /// the staff member, or the operator's tools for none.
    pub fn unlink(&self, staff: Option<&StaffActor>, user: i64, provider: Option<&str>) -> Result<(), Error> {
        let pr = field("provider", provider, 32)?;
        let accounts = self.accounts();
        let mut after = Vec::new();
        accounts::tx(&self.db, |c| {
            after.clear();
            if let Some(s) = staff {
                require(c, s)?;
                self.stepped_up_now(s)?;
            }
            lock_user(c, user)?;
            if let Some(s) = staff {
                outranks(c, s, user)?;
            }
            let Some(l) = Users::logins(c, user)?.into_iter().find(|x| x.provider == pr) else {
                return refuse(Refusal::NotFound, format!("user {} has no {pr} login", Users::handle_of(c, user)?));
            };
            accounts.end_login_sessions(c, user, l.id, "revoked: login unlinked", &mut after)?;
            c.update("DELETE FROM user_logins WHERE id = ?", &[P::Long(l.id)])?;
            audit(c, staff, user, "user_login_unlinked", login(&pr, &l.subject, &l.username))?;
            Ok(())
        })?;
        accounts.flush(after)
    }

    /// The provider's subject `subject` linked to the user as its login of `provider`, which signs in to it from then
    /// on: an admin's recovery (the person's new provider account), or the operator linking their own. Refused when
    /// the user has a login of that provider (unlink it first), and when the subject is another user's login, unless
    /// `move_` says to take it from that user and that user owns no account and has no other login: a user a first
    /// sign-in made by mistake, which is then removed. A user owning accounts never loses its login so; that is an
    /// unlink first.
    pub fn link(
        &self,
        staff: Option<&StaffActor>,
        user: i64,
        provider: Option<&str>,
        subject: Option<&str>,
        move_: bool,
    ) -> Result<(), Error> {
        let pr = field("provider", provider, 32)?;
        let sub = fastrsc_java::string::strip(&field("subject", subject, MAX_FIELD)?).to_string();
        let now = self.now();
        let accounts = self.accounts();
        let mut after = Vec::new();
        accounts::tx(&self.db, |c| {
            after.clear();
            if let Some(s) = staff {
                require(c, s)?;
                self.stepped_up_now(s)?;
            }
            let rows = c.query(
                "SELECT user_id FROM user_logins WHERE provider = ? AND subject = ?",
                &[P::str(&pr), P::str(&sub)],
            )?;
            let other = match rows.first() {
                Some(rs) => Some(get::long(rs, 1)?),
                None => None,
            };
            // Both users' rows locked in id order, as moving an account locks them.
            let locked = match other {
                Some(o) if o != user => vec![user.min(o), user.max(o)],
                _ => vec![user],
            };
            for u in locked {
                lock_user(c, u)?;
            }
            if let Some(s) = staff {
                outranks(c, s, user)?;
            }
            if test(c, user)? {
                return refuse(
                    Refusal::Forbidden,
                    format!("user {} is a test login: View as is its only way in", Users::handle_of(c, user)?),
                );
            }
            if other == Some(user) {
                return Ok(());
            }
            if Users::logins(c, user)?.iter().any(|x| x.provider == pr) {
                return refuse(
                    Refusal::Taken,
                    format!("user {} has a {pr} login: unlink it first", Users::handle_of(c, user)?),
                );
            }
            if let Some(other) = other {
                if !move_ {
                    return refuse(
                        Refusal::Taken,
                        format!("{pr} {sub} is user {}'s login", Users::handle_of(c, other)?),
                    );
                }
                if !self.owned(c, other)?.is_empty()
                    || Users::logins(c, other)?.len() > 1
                    || rank(c, other)? != staff_rules::USER
                {
                    return refuse(
                        Refusal::Taken,
                        format!(
                            "{pr} {sub} is user {}'s login, a user with accounts, another login or a rank: unlink it from them first",
                            Users::handle_of(c, other)?
                        ),
                    );
                }
                let l = Users::logins(c, other)?.into_iter().next().ok_or_else(no_such_element)?;
                accounts.end_login_sessions(c, other, l.id, "revoked: login moved", &mut after)?;
                c.update(
                    "UPDATE user_logins SET user_id = ?, linked_ms = ? WHERE id = ?",
                    &[P::Long(user), P::Long(now), P::Long(l.id)],
                )?;
                let mut moved = login(&pr, &sub, &l.username);
                moved.push(("to_user".to_string(), user.to_string()));
                audit(c, staff, other, "user_login_moved", moved)?;
                c.update("DELETE FROM users WHERE id = ?", &[P::Long(other)])?;
            } else {
                c.update(
                    "INSERT INTO user_logins (user_id, provider, subject, linked_ms) VALUES (?, ?, ?, ?)",
                    &[P::Long(user), P::str(&pr), P::str(&sub), P::Long(now)],
                )?;
            }
            audit(
                c,
                staff,
                user,
                "user_login_linked",
                vec![("provider".to_string(), pr.clone()), ("subject".to_string(), sub.clone())],
            )?;
            Ok(())
        })?;
        accounts.flush(after)
    }

    /// How many characters the user may have logged in in each realm: `limit`, or the policy's default for none.
    /// Characters logged in past a smaller limit stay; the next login in their realm is refused until fewer are.
    pub fn set_online_limit(&self, staff: Option<&StaffActor>, user: i64, limit: Option<i32>) -> Result<(), Error> {
        if limit.is_some_and(|l| !(0..=100_000).contains(&l)) {
            return refuse(Refusal::Rules, "an online limit is 0 to 100000 characters, or the default");
        }
        accounts::tx(&self.db, |c| {
            if let Some(s) = staff {
                require(c, s)?;
            }
            lock_user(c, user)?;
            c.update("UPDATE users SET online_limit = ? WHERE id = ?", &[P::int_or_null(limit), P::Long(user)])?;
            audit(
                c,
                staff,
                user,
                "user_online_limit",
                vec![("online_limit".to_string(), limit.map_or_else(|| "default".to_string(), |l| l.to_string()))],
            )?;
            Ok(())
        })
    }

    /// A test login (docs/staff-pages.md, New login) labelled `label`, made by a staff member holding the `USERS`
    /// capability: a user with no login, whom no login may ever be linked to ([`Users::link`]), so the only way in is
    /// View as (`Accounts.viewAs`); otherwise an ordinary user, of a player's group, with the policy's limits. A staff
    /// row (`user_made`, `test`). Its handle.
    pub fn create_test(&self, staff: &StaffActor, label_: Option<&str>) -> Result<String, Error> {
        let l = field("name", label_.map(fastrsc_java::string::strip), MAX_LABEL)?;
        let now = self.now();
        accounts::tx(&self.db, |c| {
            require(c, staff)?;
            let rows = c.query(
                "INSERT INTO users (label, created_ms, test) VALUES (?, ?, true) RETURNING id, handle",
                &[P::str(&label(&l)), P::Long(now)],
            )?;
            let rs = first(&rows)?;
            audit(
                c,
                Some(staff),
                get::long(rs, 1)?,
                "user_made",
                vec![("label".to_string(), label(&l)), ("test".to_string(), "true".to_string())],
            )?;
            Ok(get::string(rs, 2)?)
        })
    }

    /// The test login `user` deleted by a staff member holding the `USERS` capability, as the operator's
    /// [`Users::delete`] deletes a user: refused while it owns an account, and for a user who is not a test login.
    pub fn delete_test(&self, staff: &StaffActor, user: i64) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            require(c, staff)?;
            lock_user(c, user)?;
            if !test(c, user)? {
                return refuse(Refusal::Forbidden, format!("user {} is not a test login", Users::handle_of(c, user)?));
            }
            delete_in(c, user, Some(staff))
        })
    }

    // ---- the operator's ----

    /// A user with no login and no account, labelled `label`: the operator's, before its provider login is linked.
    pub fn create(&self, label_: Option<&str>) -> Result<i64, Error> {
        self.create_given(label_, false)
    }

    /// `create(label, test)`: a user with no login and no account, labelled `label`, made by the operator: with
    /// `test`, a test login as [`Users::create_test`] makes one (the admin API's `POST /v1/users`), whose ways in are
    /// View as and operator sessions ([`Accounts::operator_session`](crate::accounts::Accounts::operator_session)).
    pub fn create_given(&self, label_: Option<&str>, test: bool) -> Result<i64, Error> {
        let now = self.now();
        accounts::tx(&self.db, |c| {
            let l = field("label", label_, MAX_LABEL)?;
            let rows = c.query(
                "INSERT INTO users (label, created_ms, test) VALUES (?, ?, ?) RETURNING id",
                &[P::str(&label(&l)), P::Long(now), P::Bool(test)],
            )?;
            let id = get::long(first(&rows)?, 1)?;
            let mut fields = vec![("label".to_string(), l)];
            if test {
                fields.push(("test".to_string(), "true".to_string()));
            }
            audit(c, None, id, "user_made", fields)?;
            Ok(id)
        })
    }

    /// `setRank(user, group, owner)`: the user's rank, by `::setgroup`'s groups (by id or name), with the operator as
    /// the Owner: making an Owner, or changing an Owner's rank, only with `owner`. An account change of each of its
    /// accounts, so every world applies it to a player of theirs online, as the tools' group of an account does.
    pub fn set_rank(&self, user: i64, group: &str, owner: bool) -> Result<i32, Error> {
        let to = accounts::group_of(group)?;
        let accounts = self.accounts();
        let mut after = Vec::new();
        let before = accounts::tx(&self.db, |c| {
            after.clear();
            lock_user(c, user)?;
            let was = rank(c, user)?;
            if !owner && (to <= 0 || was <= 0) {
                return refuse(
                    Refusal::Rules,
                    if to <= 0 {
                        "no one is made an Owner without --owner".to_string()
                    } else {
                        format!("user #{user} is an Owner: their group changes only with --owner")
                    },
                );
            }
            account_rows::change_user(
                c,
                user,
                None,
                None,
                Some(to),
                Some("operator"),
                None,
                "setgroup",
                &format!("{{\"rank\": {to}, \"from\": {was}}}"),
                &mut |c, m| accounts.within(c, &mut after, m),
            )?;
            Ok(was)
        })?;
        accounts.flush(after)?;
        Ok(before)
    }

    /// `setRank(staff, user, to)`: the user `user`'s rank set to `to` by a staff member holding the `MANAGE_RANKS`
    /// capability: refused, as `::setgroup` refuses it, unless the staff member's group is below (senior to) both the
    /// group given and the user's own (Event.java:1037-1042), so never their own rank or above, nor their own user. An
    /// account change of each of the user's accounts with its staff row (`setgroup`, the staff member its issuer), so
    /// every world applies it to a player of theirs online.
    pub fn set_rank_by_staff(&self, staff: &StaffActor, user: i64, to: i32) -> Result<RankChange, Error> {
        if import_policy::groups(to).is_none() {
            return refuse(Refusal::Rules, format!("no group {to}"));
        }
        let accounts = self.accounts();
        let mut after = Vec::new();
        let change = accounts::tx(&self.db, |c| {
            after.clear();
            if !staff_rule_rows::read_in(c)?.allows(staff.group(), Capability::ManageRanks) {
                return refuse(
                    Refusal::Forbidden,
                    format!("{}'s group ({}) may not {}", staff.name(), staff.group(), Capability::ManageRanks.key()),
                );
            }
            self.stepped_up_now(staff)?;
            lock_user(c, user)?;
            let was = rank(c, user)?;
            if staff.group() >= to || staff.group() >= was {
                return refuse(
                    Refusal::Forbidden,
                    format!(
                        "{} (group {}) cannot set user {} (group {was}) to group {to}: both must be below their own",
                        staff.name(),
                        staff.group(),
                        Users::handle_of(c, user)?
                    ),
                );
            }
            let rows = c.query("SELECT label FROM users WHERE id = ?", &[P::Long(user)])?;
            let label = get::string(first(&rows)?, 1)?;
            let d = Value::map()
                .with("rank", to)
                .with("from", was)
                .with("session", staff.session())
                .with("peer", staff.peer());
            account_rows::change_user(
                c,
                user,
                None,
                None,
                Some(to),
                Some(staff.name()),
                Some(staff.user_id()),
                "setgroup",
                &json::write(&d),
                &mut |c, m| accounts.within(c, &mut after, m),
            )?;
            Ok(RankChange { user, label, before: was, after: to })
        })?;
        accounts.flush(after)?;
        Ok(change)
    }

    /// Refused unless the staff member's group holds `capability` under the deployment's rules.
    fn require_capability(&self, staff: &StaffActor, capability: Capability) -> Result<(), Error> {
        accounts::snapshot(&self.db, |c| {
            if !staff_rule_rows::read_in(c)?.allows(staff.group(), capability) {
                return refuse(
                    Refusal::Forbidden,
                    format!("{}'s group ({}) may not {}", staff.name(), staff.group(), capability.key()),
                );
            }
            Ok(())
        })
    }

    /// The user `user` banned for `minutes` (-1 for good), or its ban lifted for 0, by a staff member holding the
    /// `BAN` capability, with `::ban`'s rules (Moderator.java:1199-1249): never their own user (:1209-1212); below
    /// Moderator, no lift, none for good and none past a week (:1226-1239); a user of a staff rank at or above the
    /// staff member's refused on its stored rank wherever it is, a deliberate deviation (design §2, U165). The ban's
    /// end is `banPlayer`'s (GameDatabase.java:464-482): -1, else now plus the minutes; a lift writes 0, as the tools'
    /// unban does. Every character of the user's online is kicked where it plays, as a ban of a target online on
    /// another world kicks it (docs/account-changes.md §4.4); a lift leaves them playing (U43).
    pub fn ban(&self, staff: &StaffActor, user: i64, asked: i64, reason_: Option<&str>) -> Result<Sanctioned, Error> {
        self.require_capability(staff, Capability::Ban)?;
        let minutes = length(asked, "ban")?;
        let why = reason(reason_)?;
        if user == staff.user_id() {
            return refuse(Refusal::Forbidden, "You can't ban or unban yourself");
        }
        if !is_mod(staff.group()) {
            if minutes == 0 {
                return refuse(Refusal::Forbidden, "You are not allowed to unban users.");
            }
            if minutes == -1 {
                return refuse(Refusal::Forbidden, "You are not allowed to permanently ban users.");
            }
            if minutes > WEEK_MINUTES {
                return refuse(Refusal::Forbidden, "You are not allowed to ban for more than a week (10,080 minutes).");
            }
        }
        if minutes == -1 && why.is_empty() {
            return refuse(Refusal::Rules, "a permanent ban needs a reason");
        }
        let now = self.now();
        let until = if minutes == -1 || minutes == 0 { minutes } else { plus(now, minutes)? };
        self.sanction(
            staff,
            user,
            Capability::Ban,
            if minutes == 0 { "unban" } else { "ban" },
            &mut |found| {
                if minutes == -1 {
                    self.stepped_up_now(staff)?;
                }
                outranked(staff, found, "You can not ban a staff member of equal or greater rank.")?;
                let end = if until == 0 { now } else { until };
                if sanction_reach::refused(Reach::Ban, staff.group(), found.banned, end, now) {
                    return Err(Refused::new(Refusal::InForce, sanction_reach::line(&found.label, Reach::Ban)).into());
                }
                let mut d = Value::map().with("minutes", minutes).with("banned_until_ms", until);
                if !why.is_empty() {
                    d.put("reason", why.as_str());
                }
                Ok(Sanction {
                    banned: Some(until),
                    flags: Vec::new(),
                    kick: minutes != 0,
                    lines: Vec::new(),
                    detail: detail(d, staff),
                })
            },
            until,
        )
        .map_err(Flow::error)
    }

    /// The user `user` muted for `minutes` (-1 for good), or its mute lifted for 0, by a staff member holding the
    /// `MUTE` capability, with `::mute`'s rules (`::gmute`'s for `global_only`, PlayerModerator.java:397-509): never
    /// their own user (:405-408); below Moderator none for good and none past a week (:442-452); a user of a staff rank
    /// at or above the staff member's refused on its stored rank wherever it is,
    /// a deliberate deviation (design §2, U165);
    /// a mute shorter than the one stored refused ([`Refusal::InForce`]) unless `force` (:474-501), as the stored
    /// global mute says it.
    ///
    /// Where a world holds any of the user's accounts, the online path (:317-343): the keys set, the lift's end now,
    /// `shadow_mute` set by a mute, and each character online told `::mute`'s line unless `shadow`. Where none does,
    /// the offline path (:299-316): the keys upserted keeping their type, a regular mute's into the global mute too, a
    /// lift's 0.
    #[allow(clippy::too_many_arguments)]
    pub fn mute(
        &self,
        staff: &StaffActor,
        user: i64,
        asked: i64,
        global_only: bool,
        shadow: bool,
        reason_: Option<&str>,
        force: bool,
    ) -> Result<Sanctioned, Error> {
        self.require_capability(staff, Capability::Mute)?;
        let minutes = length(asked, "mute")?;
        let why = reason(reason_)?;
        if user == staff.user_id() {
            return refuse(Refusal::Forbidden, "You can't mute or unmute yourself");
        }
        if !is_mod(staff.group()) {
            if minutes == -1 {
                return refuse(Refusal::Forbidden, "You are not allowed to mute indefinitely.");
            }
            if minutes > WEEK_MINUTES {
                return refuse(
                    Refusal::Forbidden,
                    "You are not allowed to mute that user for more than a week (10,080 minutes).",
                );
            }
        }
        let now = self.now();
        let mut stored = 0;
        let s = self
            .sanction(
                staff,
                user,
                Capability::Mute,
                "mute",
                &mut |found| {
                    outranked(staff, found, "You can not mute a staff member of equal or greater rank.")?;
                    if !force {
                        in_force(found, minutes, now)?;
                    }
                    let end = mute_end(minutes, now)?;
                    if sanction_reach::refused(Reach::Mute, staff.group(), longest_mute(found), end, now) {
                        return Err(
                            Refused::new(Refusal::InForce, sanction_reach::line(&found.label, Reach::Mute)).into()
                        );
                    }
                    Ok(muted(staff, found, minutes, global_only, shadow, &why, now, &mut stored, Value::map())?)
                },
                0,
            )
            .map_err(Flow::error)?;
        Ok(Sanctioned { user: s.user, label: s.label, until: stored, online: s.online })
    }

    /// Every character of the user `user`'s online kicked where it plays, by a staff member holding the `KICK`
    /// capability, as `::kick` kicks a player (Moderator.java:1032-1070): no rank test and their own user too, as
    /// upstream's are left out (:1042-1051); unregistered again a second later should it still be there (:1057-1068).
    /// A user with none online is a staff row alone.
    pub fn kick(&self, staff: &StaffActor, user: i64) -> Result<Sanctioned, Error> {
        self.sanction(
            staff,
            user,
            Capability::Kick,
            "kick",
            &mut |_| {
                Ok(Sanction {
                    banned: None,
                    flags: Vec::new(),
                    kick: true,
                    lines: Vec::new(),
                    detail: detail(Value::map(), staff),
                })
            },
            0,
        )
        .map_err(Flow::error)
    }

    /// `f`'s users acted on: each passed over or changed by `change`, or tested alone by `test` for a preview
    /// (`previewed` none); confirming one, only the users it named that are related still.
    fn acted(
        &self,
        user: i64,
        f: &RelatedFound,
        previewed: Option<&HashSet<String>>,
        test: &mut dyn FnMut(i64) -> Result<(), Flow>,
        change: &mut dyn FnMut(i64) -> Result<String, Flow>,
    ) -> Result<Related, Error> {
        let mut handles = Vec::new();
        let mut affected = Vec::new();
        let mut already = Vec::new();
        let mut staff = Vec::new();
        let mut longer = Vec::new();
        let mut unpreviewed = Vec::new();
        for &u in &f.users {
            let handle = f.handles.get(&u).cloned();
            if let Some(p) = previewed
                && !handle.as_ref().is_some_and(|h| p.contains(h))
            {
                unpreviewed.push(self.label_of(u, handle.as_deref())?);
                continue;
            }
            handles.push(handle.clone());
            let outcome = match previewed {
                None => test(u).and_then(|()| Ok(self.label_of(u, handle.as_deref())?)),
                Some(_) => change(u),
            };
            match outcome {
                Ok(label) => affected.push(label),
                Err(Flow::Passed(why, label)) => match why {
                    Passed::Already => already.push(label),
                    Passed::Staff => staff.push(label),
                    Passed::Longer => longer.push(label),
                },
                Err(other) => return Err(other.error()),
            }
        }
        // By handle alone: a confirmation names any handles it likes, and a label is read only for a user related now.
        let mut gone = Vec::new();
        if let Some(p) = previewed {
            for h in p {
                if !f.handles.values().any(|r| r == h) {
                    gone.push(h.clone());
                }
            }
            gone.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
        }
        let handles = handles.into_iter().map(|h| h.ok_or_else(null_pointer)).collect::<Result<_, _>>()?;
        Ok(Related {
            user,
            label: f.label.clone(),
            webclient_only: false,
            users: handles,
            affected,
            skipped: already,
            staff,
            longer,
            gone,
            unpreviewed,
        })
    }

    /// The user's label, or its handle `handle` for no such user.
    fn label_of(&self, user: i64, handle: Option<&str>) -> Result<String, Error> {
        let found = accounts::snapshot(&self.db, |c| Ok(account_rows::user_state(c, user)?))?;
        match found {
            Some(u) => Ok(u.label),
            None => handle.map(str::to_string).ok_or_else(null_pointer),
        }
    }

    /// Every user related to `user` by address banned for `minutes` (-1 for good), or their bans lifted for 0, by a
    /// staff member holding the `BAN_RELATED` capability, as `::banall` and `::unbanall` ban the players related to
    /// one (SuperModerator.java:310-482): below Super Moderator, where the rules give it the capability, no lift, none
    /// for good and none past a day (:337-352). The related users are those [`Users::related`] finds, the user named
    /// among them; none for a webclient-only user (:360-369). The staff member's own user and a staff rank at or above
    /// theirs are passed over ([`pass_over`]), as is a user whose ban already covers this one (:400-404, :271-283).
    /// Each is banned as [`Users::ban`] bans, in a transaction of its own, its staff rows naming the user related to.
    /// A ban for good needs a reason and a fresh sign-in, as [`Users::ban`]'s. With `preview` nothing is written: the
    /// answer is who would be banned and passed over as things stand. Otherwise `users` is the handles a preview
    /// answered, and only those of them related still are acted on.
    pub fn ban_related(
        &self,
        staff: &StaffActor,
        user: i64,
        asked: i64,
        reason_: Option<&str>,
        preview: bool,
        users: Option<&[String]>,
    ) -> Result<Related, Error> {
        self.require_capability(staff, Capability::BanRelated)?;
        let previewed = confirmed(preview, users)?;
        let minutes = length(asked, "ban")?;
        let why = reason(reason_)?;
        let f = self.related(staff, user, Capability::BanRelated)?;
        if !is_super_mod(staff.group()) {
            if minutes == 0 {
                return refuse(Refusal::Forbidden, "You are not allowed to unban users.");
            }
            if minutes == -1 {
                return refuse(Refusal::Forbidden, "You are not allowed to permanently ban users.");
            }
            if minutes > 1440 {
                return refuse(Refusal::Forbidden, "You are not allowed to ban for more than a day.");
            }
        }
        if minutes == -1 && why.is_empty() {
            return refuse(Refusal::Rules, "a permanent ban needs a reason");
        }
        if minutes == -1 {
            self.stepped_up_now(staff)?;
        }
        if f.webclient_only {
            return Ok(Related {
                user,
                label: f.label,
                webclient_only: true,
                users: Vec::new(),
                affected: Vec::new(),
                skipped: Vec::new(),
                staff: Vec::new(),
                longer: Vec::new(),
                gone: Vec::new(),
                unpreviewed: Vec::new(),
            });
        }
        let now = self.now();
        let until = if minutes == -1 || minutes == 0 { minutes } else { plus(now, minutes)? };
        let covers = if minutes == -1 { -1 } else { plus(now, minutes)? };
        let passes = |u: i64, found: &UserState| -> Result<(), Flow> {
            pass_over(staff, u, found)?;
            if redundant(found.banned, covers, now, minutes == 0) {
                return Err(Flow::Passed(Passed::Already, found.label.clone()));
            }
            Ok(())
        };
        self.acted(
            user,
            &f,
            previewed.as_ref(),
            &mut |u| {
                let found = accounts::snapshot(&self.db, |c| held_state(c, u))?;
                passes(u, &found)
            },
            &mut |u| {
                Ok(self
                    .sanction(
                        staff,
                        u,
                        Capability::BanRelated,
                        if minutes == 0 { "unban" } else { "ban" },
                        &mut |found| {
                            passes(u, found)?;
                            let mut d = Value::map()
                                .with("minutes", minutes)
                                .with("banned_until_ms", until)
                                .with("related_to", f.label.as_str());
                            if !why.is_empty() {
                                d.put("reason", why.as_str());
                            }
                            Ok(Sanction {
                                banned: Some(until),
                                flags: Vec::new(),
                                kick: minutes != 0,
                                lines: Vec::new(),
                                detail: detail(d, staff),
                            })
                        },
                        until,
                    )?
                    .label)
            },
        )
    }

    /// Every user related to `user` by address muted for `minutes` (-1 for good), or their mutes lifted for 0, by a
    /// staff member holding the `MUTE` capability, as `::muteall` and `::unmuteall` mute the players related to one
    /// (PlayerModerator.java:397-700, :763-782): a regular mute, with [`Users::mute`]'s rules and its test of a longer
    /// mute in force on the user named alone (:474-501). A webclient-only user is muted alone (:530-540). Otherwise the
    /// related users ([`Users::related`]), the user named among them: the staff member's own user and a staff rank at
    /// or above theirs passed over ([`pass_over`]), as is one already so ([`mute_covered`]) and one whose mute is
    /// longer than the staff member may change (`SanctionReach`). Each is muted as [`Users::mute`] mutes, in a
    /// transaction of its own, its characters online told unless `shadow`, its staff rows naming the user related to.
    /// `preview` and `users` as [`Users::ban_related`]'s.
    #[allow(clippy::too_many_arguments)]
    pub fn mute_related(
        &self,
        staff: &StaffActor,
        user: i64,
        asked: i64,
        shadow: bool,
        reason_: Option<&str>,
        force: bool,
        preview: bool,
        users: Option<&[String]>,
    ) -> Result<Related, Error> {
        self.require_capability(staff, Capability::Mute)?;
        let previewed = confirmed(preview, users)?;
        let minutes = length(asked, "mute")?;
        let why = reason(reason_)?;
        if user == staff.user_id() {
            return refuse(Refusal::Forbidden, "You can't mute or unmute yourself");
        }
        if !is_mod(staff.group()) {
            if minutes == -1 {
                return refuse(Refusal::Forbidden, "You are not allowed to mute indefinitely.");
            }
            if minutes > WEEK_MINUTES {
                return refuse(
                    Refusal::Forbidden,
                    "You are not allowed to mute that user for more than a week (10,080 minutes).",
                );
            }
        }
        let f = self.related(staff, user, Capability::Mute)?;
        if f.webclient_only {
            let handle = f.handles.get(&user).cloned().ok_or_else(null_pointer)?;
            let alone = |label: String, users: Vec<String>, affected: Vec<String>, unpreviewed: Vec<String>| Related {
                user,
                label,
                webclient_only: true,
                users,
                affected,
                skipped: Vec::new(),
                staff: Vec::new(),
                longer: Vec::new(),
                gone: Vec::new(),
                unpreviewed,
            };
            let Some(previewed) = previewed else {
                return Ok(alone(f.label.clone(), vec![handle], vec![f.label.clone()], Vec::new()));
            };
            if !previewed.contains(&handle) {
                return Ok(alone(f.label.clone(), Vec::new(), Vec::new(), vec![f.label.clone()]));
            }
            let s = self.mute(staff, user, minutes, false, shadow, Some(&why), force)?;
            return Ok(alone(s.label.clone(), vec![handle], vec![s.label], Vec::new()));
        }
        let now = self.now();
        let named = accounts::snapshot(&self.db, |c| user_state(c, user))?;
        outranked(staff, &named, "You can not mute a staff member of equal or greater rank.")?;
        if !force {
            in_force(&named, minutes, now)?;
        }
        let covers = if minutes == -1 { -1 } else { plus(now, minutes)? };
        let end = mute_end(minutes, now)?;
        let mut stored = 0;
        let passes = |u: i64, found: &UserState| -> Result<(), Flow> {
            pass_over(staff, u, found)?;
            mute_covered(found, covers, now, minutes)?;
            if sanction_reach::refused(Reach::Mute, staff.group(), longest_mute(found), end, now) {
                return Err(Flow::Passed(Passed::Longer, found.label.clone()));
            }
            Ok(())
        };
        self.acted(
            user,
            &f,
            previewed.as_ref(),
            &mut |u| {
                let found = accounts::snapshot(&self.db, |c| held_state(c, u))?;
                passes(u, &found)
            },
            &mut |u| {
                Ok(self
                    .sanction(
                        staff,
                        u,
                        Capability::Mute,
                        "mute",
                        &mut |found| {
                            passes(u, found)?;
                            let d = Value::map().with("related_to", f.label.as_str());
                            Ok(muted(staff, found, minutes, false, shadow, &why, now, &mut stored, d)?)
                        },
                        0,
                    )?
                    .label)
            },
        )
    }

    /// The users related to `user` by address, as `::banall` and `::muteall` find the players related to one, after
    /// the staff member's capability is tested. Each of the user's characters, in every realm, gives its addresses
    /// ([`addresses`]); a user whose characters give none is webclient-only. The related users are those one of whose
    /// characters, in any realm, has one of them for its login or creation IP, as the worlds' commands find them. An
    /// address matches only itself, never one that holds it as text:
    /// a deliberate deviation (design §2, D-related-addresses).
    fn related(&self, staff: &StaffActor, user: i64, capability: Capability) -> Result<RelatedFound, Error> {
        let accounts = self.accounts();
        accounts::snapshot(&self.db, |c| {
            if !staff_rule_rows::read_in(c)?.allows(staff.group(), capability) {
                return refuse(
                    Refusal::Forbidden,
                    format!("{}'s group ({}) may not {}", staff.name(), staff.group(), capability.key()),
                );
            }
            let label = user_state(c, user)?.label;
            let mut handles = HashMap::new();
            handles.insert(user, Users::handle_of(c, user)?);
            let mut ips: Vec<String> = Vec::new();
            for rs in c.query(
                "SELECT c.last_ip, a.creation_ip FROM characters c JOIN accounts a ON a.id = c.account_id WHERE a.user_id = ? ORDER BY c.id",
                &[P::Long(user)],
            )? {
                for ip in addresses(&get::string(&rs, 1)?, &get::string(&rs, 2)?, accounts.public_only()) {
                    if !ips.contains(&ip) {
                        ips.push(ip);
                    }
                }
            }
            if ips.is_empty() {
                return Ok(RelatedFound { label, webclient_only: true, users: Vec::new(), handles });
            }
            let mut users = Vec::new();
            for rs in c.query(
                "SELECT a.user_id, u.handle FROM characters c JOIN accounts a ON a.id = c.account_id JOIN users u ON u.id = a.user_id WHERE c.last_ip = ANY (?) OR a.creation_ip = ANY (?) GROUP BY a.user_id, u.handle ORDER BY min(c.id)",
                &[P::Texts(ips.clone()), P::Texts(ips.clone())],
            )? {
                users.push(get::long(&rs, 1)?);
                handles.insert(get::long(&rs, 1)?, get::string(&rs, 2)?);
            }
            Ok(RelatedFound { label, webclient_only: false, users, handles })
        })
    }

    /// `steppedUp(staff)`: refuses `staff` unless their session was started by a provider's sign-in within
    /// [`STEP_UP_MS`].
    fn stepped_up_now(&self, staff: &StaffActor) -> Result<(), Error> {
        stepped_up(staff, self.now())
    }

    /// `sanctioning` of the user by `staff`, who holds `capability`, in one transaction; every world told.
    fn sanction(
        &self,
        staff: &StaffActor,
        user: i64,
        capability: Capability,
        action: &str,
        sanctioning: &mut dyn FnMut(&UserState) -> Result<Sanction, Flow>,
        until: i64,
    ) -> Result<Sanctioned, Flow> {
        let accounts = self.accounts();
        let mut after = Vec::new();
        let s = flow_tx(&self.db, |c| {
            after.clear();
            if !staff_rule_rows::read_in(c)?.allows(staff.group(), capability) {
                return Err(Refused::new(
                    Refusal::Forbidden,
                    format!("{}'s group ({}) may not {}", staff.name(), staff.group(), capability.key()),
                )
                .into());
            }
            let mut kept = None;
            let made = account_rows::sanction_user(
                c,
                user,
                Some(staff.name()),
                Some(staff.user_id()),
                action,
                &mut |found| sanctioning(found).map_err(|f| keep(f, &mut kept)),
                &mut |c, m| accounts.within(c, &mut after, m),
            )
            .map_err(|f| taken_back(f, &mut kept))?;
            let Some(made) = made else {
                return Err(Refused::new(Refusal::NotFound, "no such user").into());
            };
            Ok(Sanctioned { user, label: made.before.label, until, online: made.held })
        })?;
        accounts.flush(after)?;
        Ok(s)
    }

    /// `give(account, user, last)`: the account `account` given to the user `user`: it takes that user's game
    /// password, rank, ban and mutes at once (every world told), and counts against that user's online limit from its
    /// next login. The operator's, to split bots from the operator's user, or to hand an account over. A user who signs
    /// in (a provider's login) always keeps one account: their last is refused ([`Refusal::Rules`]) unless `last`, the
    /// operator's, to empty a user before [`Users::delete`]. One with no login, as each account made before users is,
    /// may give its last away, as gathering such accounts under their owner does.
    pub fn give(&self, account: &str, user: i64, last: bool) -> Result<(), Error> {
        let accounts = self.accounts();
        let mut after = Vec::new();
        accounts::tx(&self.db, |c| {
            after.clear();
            let rows = c.query("SELECT id FROM accounts WHERE lower(username) = lower(?)", &[P::str(account)])?;
            let Some(rs) = rows.first() else {
                return refuse(Refusal::NotFound, format!("no account is named {account}"));
            };
            let id = get::long(rs, 1)?;
            let rows = c.query("SELECT user_id FROM accounts WHERE id = ?", &[P::Long(id)])?;
            let from = get::long(first(&rows)?, 1)?;
            let moved = account_rows::move_account(c, id, user, Some("operator"), None, self.now(), &mut |c, m| {
                accounts.within(c, &mut after, m)
            })?;
            if !moved {
                return refuse(Refusal::NotFound, "no such user");
            }
            if !last && from != user && !Users::logins(c, from)?.is_empty() {
                let rows = c.query("SELECT EXISTS (SELECT 1 FROM accounts WHERE user_id = ?)", &[P::Long(from)])?;
                if !get::bool(first(&rows)?, 1)? {
                    return refuse(
                        Refusal::Rules,
                        format!(
                            "{account} is user #{from}'s last account, and a user who signs in always keeps one unless given with --last"
                        ),
                    );
                }
            }
            Ok(())
        })?;
        accounts.flush(after)
    }

    /// The user `user` deleted, the operator's: refused while they own an account, so while a character of theirs is
    /// online (give each away first, the last with `last`), and for the deployment's last Owner. Their logins, website
    /// sessions, session tokens and launcher approvals go with them (each table's `ON DELETE CASCADE`); the staff rows
    /// and game sessions that name them stay, the staff pages showing them as deleted (`StaffReads`). A staff row by
    /// "operator", `user_deleted`, keeps their handle and label.
    pub fn delete(&self, user: i64) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            lock_user(c, user)?;
            delete_in(c, user, None)
        })
    }

    /// Whether the user owns an account: none until their first is made, and never none again once it is.
    pub fn has_account(&self, user: i64) -> Result<bool, Error> {
        accounts::snapshot(&self.db, |c| {
            let rows = c.query("SELECT EXISTS (SELECT 1 FROM accounts WHERE user_id = ?)", &[P::Long(user)])?;
            Ok(get::bool(first(&rows)?, 1)?)
        })
    }

    /// The sign-up policy as it stands.
    pub fn policy(&self) -> Result<Policy, Error> {
        accounts::snapshot(&self.db, policy_in)
    }

    /// The sign-up policy changed: each field none to leave it.
    pub fn set_policy(
        &self,
        default_online_limit: Option<i32>,
        accounts_need_login: Option<bool>,
        create_burst: Option<i32>,
        create_refill_seconds: Option<i32>,
    ) -> Result<Policy, Error> {
        if default_online_limit.is_some_and(|l| !(0..=100_000).contains(&l)) {
            return refuse(Refusal::Rules, "an online limit is 0 to 100000 characters");
        }
        if create_burst.is_some_and(|b| !(1..=100_000).contains(&b)) {
            return refuse(Refusal::Rules, "a burst is 1 to 100000 accounts");
        }
        if create_refill_seconds.is_some_and(|r| !(1..=86_400 * 365).contains(&r)) {
            return refuse(Refusal::Rules, "a refill is 1 s to a year");
        }
        accounts::tx(&self.db, |c| {
            c.update(
                "UPDATE signup_policy SET default_online_limit = coalesce(?, default_online_limit), accounts_need_login = coalesce(?, accounts_need_login), create_burst = coalesce(?, create_burst), create_refill_seconds = coalesce(?, create_refill_seconds)",
                &[
                    P::int_or_null(default_online_limit),
                    accounts_need_login.map_or(P::NullBool, P::Bool),
                    P::int_or_null(create_burst),
                    P::int_or_null(create_refill_seconds),
                ],
            )?;
            let now = policy_in(c)?;
            account_rows::staff_row_of_user(
                c,
                0,
                None,
                Some("operator"),
                None,
                None,
                None,
                Some("signup_policy"),
                &format!(
                    "{{\"default_online_limit\": {}, \"accounts_need_login\": {}, \"create_burst\": {}, \"create_refill_seconds\": {}}}",
                    now.default_online_limit, now.accounts_need_login, now.create_burst, now.create_refill_seconds
                ),
            )?;
            Ok(now)
        })
    }

    /// The user a reference names, for the tools: `#<id>`, `handle:<handle>` (the staff pages' name for the user),
    /// `account:<name>`, `label:<label>` (a label only one user has), `<provider>:<subject>`, or a bare name, which is
    /// an account's name or a label only one user has and is refused ([`Refusal::Rules`]) when it is both, of two
    /// users; none for none.
    pub fn resolve(&self, reference: Option<&str>) -> Result<Option<i64>, Error> {
        let r = fastrsc_java::string::strip(reference.unwrap_or("")).to_string();
        accounts::snapshot(&self.db, |c| {
            if let Some(id) = r.strip_prefix('#') {
                return match fastrsc_java::number::parse_long(id, 10) {
                    Ok(id) => one(c, "SELECT id FROM users WHERE id = ?", P::Long(id)),
                    Err(_) => Ok(None),
                };
            }
            if let Some(handle) = r.strip_prefix("handle:") {
                return one(c, "SELECT id FROM users WHERE handle = ?", P::str(handle));
            }
            if let Some(name) = r.strip_prefix("account:") {
                return one(c, "SELECT user_id FROM accounts WHERE lower(username) = lower(?)", P::str(name));
            }
            if let Some(label) = r.strip_prefix("label:") {
                return by_label(c, label);
            }
            if let Some(colon) = r.find(':').filter(|&i| i > 0) {
                let rows = c.query(
                    "SELECT user_id FROM user_logins WHERE provider = ? AND subject = ?",
                    &[P::str(&r[..colon]), P::str(&r[colon + 1..])],
                )?;
                return Ok(match rows.first() {
                    Some(rs) => Some(get::long(rs, 1)?),
                    None => None,
                });
            }
            let account = one(c, "SELECT user_id FROM accounts WHERE lower(username) = lower(?)", P::str(&r))?;
            let label = by_label(c, &r)?;
            if let (Some(a), Some(l)) = (account, label)
                && a != l
            {
                return refuse(
                    Refusal::Rules,
                    format!("{r} is user #{a}'s account and user #{l}'s label: say account:{r} or label:{r}"),
                );
            }
            Ok(account.or(label))
        })
    }
}

/// The mute [`Users::mute`] writes for the user as found, its end into `stored`, `d` the staff row's detail so far.
#[allow(clippy::too_many_arguments)]
fn muted(
    staff: &StaffActor,
    found: &UserState,
    minutes: i64,
    global_only: bool,
    shadow: bool,
    why: &str,
    now: i64,
    stored: &mut i64,
    mut d: Value,
) -> Result<Sanction, Error> {
    let mute_text = if global_only { " global chat " } else { " " };
    let minute_text = if minutes == -1 { "permanent".to_string() } else { format!("{minutes} minute") };
    let mut keys = Vec::new();
    let mut lines = Vec::new();
    let set =
        |flag: Flag, value: CacheValue| FlagChange { flag, value, mode: FlagMode::Set, expected: CacheValue::Null };
    let end;
    if found.held {
        end = if minutes == 0 {
            now
        } else if minutes == -1 {
            -1
        } else {
            plus(now, minutes)?
        };
        if !global_only {
            keys.push(set(Flag::MuteExpires, CacheValue::Long(end)));
        }
        keys.push(set(Flag::GlobalMute, CacheValue::Long(end)));
        if minutes != 0 {
            keys.push(set(Flag::ShadowMute, CacheValue::Bool(shadow)));
        }
        if !shadow {
            lines.push(if minutes == 0 {
                format!("Your {mute_text}mute has been lifted. Happy Classic Scaping!")
            } else {
                format!("{MESSAGE_PREFIX}You have received a {minute_text}{mute_text}mute.")
            });
        }
    } else {
        end = if minutes == -1 || minutes == 0 { minutes } else { plus(now, minutes)? };
        let flags: &[Flag] = if global_only { &[Flag::GlobalMute] } else { &[Flag::MuteExpires, Flag::GlobalMute] };
        for f in flags {
            keys.push(set(*f, CacheValue::Long(end)));
        }
    }
    *stored = end;
    d.put("minutes", minutes);
    d.put("global", global_only);
    if shadow {
        d.put("shadow", true);
    }
    if !why.is_empty() {
        d.put("reason", why);
    }
    Ok(Sanction { banned: None, flags: keys, kick: false, lines, detail: detail(d, staff) })
}

// ---- helpers ----

fn field(name: &str, value: Option<&str>, max: usize) -> Result<String, Error> {
    match value {
        Some(v) if !fastrsc_java::string::is_blank(v) && fastrsc_java::string::length(v) <= max => Ok(v.to_string()),
        _ => refuse(Refusal::Rules, format!("{name} is 1 to {max} characters")),
    }
}

/// `s.substring(0, n)` of a Java string: a surrogate pair cut in two keeps its first half, which Java's UTF-8 encoder
/// writes as `?`.
fn utf16_prefix(s: &str, n: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().take(n).collect();
    char::decode_utf16(units).map(|r| r.unwrap_or('?')).collect()
}

fn clip(s: Option<&str>) -> String {
    let Some(s) = s else {
        return String::new();
    };
    let t = s.replace('\u{0}', " ");
    if fastrsc_java::string::length(&t) > MAX_FIELD { utf16_prefix(&t, MAX_FIELD) } else { t }
}

fn label(s: &str) -> String {
    let clipped = clip(Some(s));
    let t = fastrsc_java::string::strip(&clipped);
    if t.is_empty() {
        "user".to_string()
    } else if fastrsc_java::string::length(t) > MAX_LABEL {
        utf16_prefix(t, MAX_LABEL)
    } else {
        t.to_string()
    }
}

fn like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}
