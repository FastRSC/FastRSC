//! `fastrsc.backbone.store.AccountRows`: an account change's rows (docs/account-changes.md §4.2), the same whether a
//! world makes it or the operator's tools do (`fastrsc_admin::accounts`): the account's row locked, its state and
//! version written, its staff row, and the notification every other world takes, each in the caller's transaction,
//! handed to its `post`, with no realm-scoped ban or mute: a deliberate deviation (design §2, D-account-state). The
//! rank, the ban and the account-level keys are the user's who owns the account, so the change is every one of the
//! user's accounts': a deliberate deviation (design §2, D-user-state).

use super::character_rows::{ACCOUNT_COLUMNS, ACCOUNTS, Account};
use crate::bus::{ALL_WORLDS, Message};
use crate::social::wire;
use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::StoreError;
use fastrsc_server::persist::character_store::{
    AccountChange, AccountState, ChangeOutcome, Changed, Flag, FlagChange, FlagMode, Rename, UserFlags,
};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::social::map_session::{self, MapSession};
use fastrsc_server::social::staff_order::{AccountChanged, Held, RenameParked, StaffOrder};
use std::collections::HashMap;

fn long_or_null(v: Option<i64>) -> P {
    v.map_or(P::NullLong, P::Long)
}

/// `UserFlags.get` (CharacterStore.java:648-655).
fn get_flag(flags: &UserFlags, f: Flag) -> CacheValue {
    match f {
        Flag::MuteExpires => flags.mute_expires.map_or(CacheValue::Null, CacheValue::Long),
        Flag::GlobalMute => flags.global_mute.map_or(CacheValue::Null, CacheValue::Long),
        Flag::ShadowMute => flags.shadow_mute.map_or(CacheValue::Null, CacheValue::Bool),
        Flag::MapHidden => {
            if flags.map_hidden {
                CacheValue::Bool(true)
            } else {
                CacheValue::Null
            }
        }
    }
}

/// `UserFlags.with` (CharacterStore.java:658-665): a Long for an end, a Boolean for the others; null for none. A
/// value of another type is the `ClassCastException` of Java's cast.
fn with_flag(flags: UserFlags, f: Flag, v: &CacheValue) -> Result<UserFlags, Failure> {
    let cast = || Failure::Thrown(StoreError::IllegalState(format!("ClassCastException: {v:?} as {}", f.key())));
    let end = |v: &CacheValue| match v {
        CacheValue::Null => Ok(None),
        CacheValue::Long(n) => Ok(Some(*n)),
        _ => Err(cast()),
    };
    Ok(match f {
        Flag::MuteExpires => UserFlags { mute_expires: end(v)?, ..flags },
        Flag::GlobalMute => UserFlags { global_mute: end(v)?, ..flags },
        Flag::ShadowMute => UserFlags {
            shadow_mute: match v {
                CacheValue::Null => None,
                CacheValue::Bool(b) => Some(*b),
                _ => return Err(cast()),
            },
            ..flags
        },
        Flag::MapHidden => UserFlags { map_hidden: *v == CacheValue::Bool(true), ..flags },
    })
}

/// `AccountRows.lockUser` (AccountRows.java:112-132): the user's row locked `FOR UPDATE`, then each of its accounts'
/// rows in id order, each as a read sees it; none for no user. Every change of a user's state takes the locks in
/// this order.
fn lock_user(c: &mut Conn, user: i64) -> Result<Option<Vec<Account>>, SqlError> {
    if c.query("SELECT 1 FROM users WHERE id = ? FOR UPDATE", &[P::Long(user)])?.is_empty() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for rs in c.query(
        &format!("SELECT {ACCOUNT_COLUMNS} FROM {ACCOUNTS} WHERE a.user_id = ? ORDER BY a.id FOR UPDATE OF a"),
        &[P::Long(user)],
    )? {
        out.push(Account::read(&rs, 1)?);
    }
    Ok(Some(out))
}

/// `AccountRows.accountAndUser` (AccountRows.java:135-142): the account named `username` (its case aside) and its
/// user, read without a lock.
fn account_and_user(c: &mut Conn, username: &str) -> Result<Option<(i64, i64)>, SqlError> {
    match c.query("SELECT id, user_id FROM accounts WHERE lower(username) = lower(?)", &[P::str(username)])?.first() {
        Some(rs) => Ok(Some((get::long(rs, 1)?, get::long(rs, 2)?))),
        None => Ok(None),
    }
}

fn none() -> ChangeOutcome {
    ChangeOutcome { changed: Changed::NoAccount, before: None, state: None, held_by: 0, held_character: 0 }
}

/// `AccountRows.change` (AccountRows.java:160-198): the change `change` in `c`'s transaction, by world `world`: the
/// sessions it must read first under a share lock (the account's when it kicks, tells the target or is made only
/// where held; each other account's when a ban kicks), which orders the change against claims; then the user's row
/// and its accounts' rows locked; the command's rank test made on the user's rank; the user's state written and
/// every one of its accounts' versions moved on, a staff row by `world` for each, and a notification each handed to
/// `post`. `attempted` is the version an earlier attempt of the change by this world wrote before its answer was
/// lost: when the account's staff rows hold it, nothing is written again and the state is told again.
pub fn change(
    c: &mut Conn,
    change: &AccountChange,
    world: i32,
    post: Post<'_>,
    attempted: Option<i64>,
) -> Result<ChangeOutcome, Failure> {
    let ban_kicks = change.kick && change.banned.is_some();
    if change.password_of.is_some() && attempted.is_none() {
        // The password written below revokes the user's tokens (V15's trigger); what they logged in goes first, as on
        // the other two paths that write it.
        let found = c.query("SELECT user_id FROM accounts WHERE username = ?", &[P::str(&change.username)])?;
        if let Some(rs) = found.first() {
            let user = get::long(rs, 1)?;
            log_out_token_logins(c, user, None, change.issuer.as_deref(), world, post)?;
        }
    }
    let mut attempt = 0;
    loop {
        let Some((target, user)) = account_and_user(c, &change.username)? else {
            return Ok(none());
        };
        let siblings = if ban_kicks { accounts_of(c, user)? } else { vec![target] };
        let held = if change.kick || change.command.is_some() {
            let ids = if siblings.contains(&target) { siblings } else { concat(&siblings, target) };
            sessions(c, &ids, world)?
        } else {
            HashMap::new()
        };
        let all = lock_user(c, user)?;
        let found = all.as_ref().and_then(|all| {
            all.iter()
                .find(|x| x.id == target && fastrsc_java::string::equals_ignore_case(&x.username, &change.username))
                .cloned()
        });
        match (all, found) {
            (Some(all), Some(a)) => {
                return made(c, change, world, post, attempted, &a, user, &all, &held, ban_kicks);
            }
            _ => {
                // Moved to another user, or renamed, between the read and the lock.
                if attempt < 3 && account_and_user(c, &change.username)?.is_some() {
                    attempt += 1;
                    continue;
                }
                return Ok(none());
            }
        }
    }
}

fn state(a: &Account, version: i64) -> AccountState {
    AccountState {
        id: a.id,
        username: a.username.clone(),
        former_name: a.former_name.clone(),
        rank: a.rank,
        version,
        banned: a.banned,
        flags: a.flags,
    }
}

/// `AccountRows.made` (AccountRows.java:206-262).
#[allow(clippy::too_many_arguments)]
fn made(
    c: &mut Conn,
    change: &AccountChange,
    world: i32,
    post: Post<'_>,
    attempted: Option<i64>,
    a: &Account,
    user: i64,
    all: &[Account],
    sessions: &HashMap<i64, Sessions>,
    ban_kicks: bool,
) -> Result<ChangeOutcome, Failure> {
    let command = change.command.as_ref();
    let mine = sessions.get(&a.id).cloned().unwrap_or_default();
    let h = mine.first();
    // copyPassword's target is named exactly (MySqlQueries.java:82), as the reference's SQLite compares it.
    if change.password_of.is_some() && a.username != change.username {
        return Ok(none());
    }
    let was = state(a, a.version);
    if let Some(attempted) = attempted
        && landed(c, a.id, world, attempted)?
    {
        for x in all {
            post(c, notification(&changed(state(x, x.version), None, 0, 0, false, Vec::new(), world, false))?)?;
        }
        return Ok(ChangeOutcome {
            changed: Changed::Made,
            before: Some(was.clone()),
            state: Some(was),
            held_by: h.world,
            held_character: h.character,
        });
    }
    if let Some(command) = command
        && let Some(issuer_group) = command.issuer_group
        && a.rank != 10
        && !change.issuer.as_deref().is_some_and(|i| fastrsc_java::string::equals_ignore_case(&a.username, i))
        && issuer_group >= a.rank
    {
        return Ok(ChangeOutcome {
            changed: Changed::Refused,
            before: Some(was.clone()),
            state: Some(was),
            held_by: h.world,
            held_character: h.character,
        });
    }
    if command.is_some_and(|k| k.held_only) && h.world == 0 {
        return Ok(ChangeOutcome {
            changed: Changed::NotHeld,
            before: Some(was.clone()),
            state: Some(was),
            held_by: 0,
            held_character: 0,
        });
    }
    if let Some(of) = &change.password_of {
        c.update(
            "UPDATE users t SET password = f.password, password_salt = f.password_salt FROM accounts fa JOIN users f ON f.id = fa.user_id WHERE lower(fa.username) = lower(?) AND t.id = ?",
            &[P::str(of), P::Long(user)],
        )?;
    }
    let rank = change.rank.unwrap_or(a.rank);
    let banned = change.banned.unwrap_or(a.banned);
    let flags = applied(a.flags, &change.flags)?;
    let versions = write(c, user, rank, banned, &flags, post)?;
    let detail = detail(change, a.rank, h.world);
    let mut after = None;
    for x in all {
        let version = version_of(&versions, x.id)?;
        let s = AccountState {
            id: x.id,
            username: x.username.clone(),
            former_name: x.former_name.clone(),
            rank,
            version,
            banned,
            flags,
        };
        if x.id == a.id {
            after = Some(s.clone());
            staff_row(c, world, Some(x.id), Some(version), change.issuer.as_deref(), Some(&change.action), &detail)?;
            // ::kick's alone of the kicks, not a ban's (GameDatabase.java:467-469).
            let later = change.kick && change.action == "kick";
            let mut o = changed(
                s,
                None,
                h.world,
                h.epoch,
                change.kick,
                command.map_or_else(Vec::new, |k| k.lines.clone()),
                world,
                later,
            );
            o.log_out = change.kick && change.action == LOG_OUT;
            o.also_kicked = mine.rest(change.kick);
            post(c, notification(&o)?)?;
        } else {
            let others = sessions.get(&x.id).cloned().unwrap_or_default();
            let o = others.first();
            let of = format!(
                "{}{}\"user_of\": {}}}",
                &detail[..detail.len() - 1],
                if detail.len() > 2 { ", " } else { "" },
                json(&a.username)
            );
            staff_row(c, world, Some(x.id), Some(version), change.issuer.as_deref(), Some(&change.action), &of)?;
            let mut told = changed(
                s,
                None,
                if ban_kicks { o.world } else { 0 },
                if ban_kicks { o.epoch } else { 0 },
                ban_kicks,
                Vec::new(),
                world,
                false,
            );
            told.also_kicked = others.rest(ban_kicks);
            post(c, notification(&told)?)?;
        }
    }
    Ok(ChangeOutcome {
        changed: Changed::Made,
        before: Some(was),
        state: after,
        held_by: h.world,
        held_character: h.character,
    })
}

/// `AccountRows.applied` (AccountRows.java:341-355): `before` with `changes` made to it, each by its mode.
fn applied(before: UserFlags, changes: &[FlagChange]) -> Result<UserFlags, Failure> {
    let mut flags = before;
    for k in changes {
        let had = get_flag(&flags, k.flag);
        let writes = match k.mode {
            FlagMode::Set => true,
            FlagMode::Update => had != CacheValue::Null,
            FlagMode::SetIf => had == k.expected,
        };
        if writes {
            flags = with_flag(flags, k.flag, &k.value)?;
        }
    }
    Ok(flags)
}

/// `AccountRows.write` (AccountRows.java:603-632): the user's state written, and every one of its accounts'
/// versions moved on by one; the new versions by account id. A change of its rank or its ban is news for each of its
/// website sessions' map links ([`map_sessions_changed`]).
fn write(
    c: &mut Conn,
    user: i64,
    rank: i32,
    banned: i64,
    flags: &UserFlags,
    post: Post<'_>,
) -> Result<HashMap<i64, i64>, Failure> {
    let found = c.query("SELECT rank, banned_until_ms FROM users WHERE id = ?", &[P::Long(user)])?;
    if let Some(rs) = found.first()
        && (get::int(rs, 1)? != rank || get::long(rs, 2)? != banned)
    {
        map_sessions_changed(c, user, post)?;
    }
    c.update(
        "UPDATE users SET rank = ?, banned_until_ms = ?, mute_until_ms = ?, global_mute_until_ms = ?, shadow_mute = ?, map_hidden = ? WHERE id = ?",
        &[
            P::Int(rank),
            P::Long(banned),
            long_or_null(flags.mute_expires),
            long_or_null(flags.global_mute),
            flags.shadow_mute.map_or(P::NullBool, P::Bool),
            P::Bool(flags.map_hidden),
            P::Long(user),
        ],
    )?;
    let mut out = HashMap::new();
    for rs in
        c.query("UPDATE accounts SET version = version + 1 WHERE user_id = ? RETURNING id, version", &[P::Long(user)])?
    {
        out.insert(get::long(&rs, 1)?, get::long(&rs, 2)?);
    }
    Ok(out)
}

/// `AccountRows.detail` (AccountRows.java:747-768): the staff row's detail of the change, a JSON object.
fn detail(change: &AccountChange, from_rank: i32, kick_world: i32) -> String {
    let mut fields = Vec::new();
    if let Some(rank) = change.rank {
        fields.push(format!("\"rank\": {rank}"));
        fields.push(format!("\"from_rank\": {from_rank}"));
    }
    if let Some(banned) = change.banned {
        fields.push(format!("\"banned_until_ms\": {banned}"));
    }
    for k in &change.flags {
        let value = match &k.value {
            CacheValue::Null => "null".to_string(),
            CacheValue::Long(n) => json(&n.to_string()),
            CacheValue::Int(n) => json(&n.to_string()),
            CacheValue::Bool(b) => json(&b.to_string()),
            CacheValue::Str(s) | CacheValue::Other(s) => json(s),
        };
        fields.push(format!("{}: {value}", json(k.flag.key())));
    }
    if change.kick {
        fields.push(format!("\"kick_world\": {kick_world}"));
    }
    if let Some(of) = &change.password_of {
        fields.push(format!("\"password_of\": {}", json(of)));
    }
    format!("{{{}}}", fields.join(", "))
}

/// `AccountRows.json` (AccountRows.java:771-789): `s` as a JSON string, by UTF-16 unit as Java walks it.
fn json(s: &str) -> String {
    let mut b = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            // jsonb refuses U+0000 even escaped.
            '\u{0}' => b.push('\u{FFFD}'),
            ch if (ch as u32) < 0x20 => b.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => b.push(ch),
        }
    }
    b.push('"');
    b
}

/// `AccountRows.staffRow` (AccountRows.java:686-702): a world's change names its staff member, an account by that
/// name; the operator's tools (world 0) name none.
pub fn staff_row(
    c: &mut Conn,
    world: i32,
    account: Option<i64>,
    version: Option<i64>,
    issuer: Option<&str>,
    action: Option<&str>,
    detail: &str,
) -> Result<(), SqlError> {
    let issuer = P::Str(issuer.map(str::to_string));
    c.update(
        "INSERT INTO staff_actions (world, account_id, version, issuer, issuer_id, issuer_user_id, action, detail) SELECT ?, ?, ?, ?, i.id, i.user_id, ?, ?::jsonb FROM (SELECT NULL) x LEFT JOIN accounts i ON ? <> 0 AND lower(i.username) = lower(?)",
        &[
            P::Int(world),
            long_or_null(account),
            long_or_null(version),
            issuer.clone(),
            P::str(action.unwrap_or("account")),
            P::str(detail),
            P::Int(world),
            issuer,
        ],
    )?;
    Ok(())
}

/// `AccountRows.staffRow` (AccountRows.java:708-720): a staff row whose issuer is the account `issuer_id`, named
/// `issuer`: a map session's, a staff read's. Its id and its time in epoch microseconds, which together are its key.
pub fn staff_row_by_account(
    c: &mut Conn,
    world: i32,
    account: Option<i64>,
    issuer: Option<&str>,
    issuer_id: Option<i64>,
    action: Option<&str>,
    detail: &str,
) -> Result<[i64; 2], SqlError> {
    let mut user = None;
    if let Some(issuer_id) = issuer_id {
        let rows = c.query("SELECT user_id FROM accounts WHERE id = ?", &[P::Long(issuer_id)])?;
        user = match rows.first() {
            Some(row) => Some(get::long(row, 1)?),
            None => None,
        };
    }
    staff_row_of_user(c, world, account, issuer, issuer_id, user, None, action, detail)
}

/// `AccountRows.staffRow` (AccountRows.java:727-744): a staff row whose issuer is the user `issuer_user` (by its
/// account `issuer_id` where one is known), named `issuer`, about the account `account` or the user `user`, each none
/// for none. Its id and its time in epoch microseconds, which together are its key.
#[allow(clippy::too_many_arguments)]
pub fn staff_row_of_user(
    c: &mut Conn,
    world: i32,
    account: Option<i64>,
    issuer: Option<&str>,
    issuer_id: Option<i64>,
    issuer_user: Option<i64>,
    user: Option<i64>,
    action: Option<&str>,
    detail: &str,
) -> Result<[i64; 2], SqlError> {
    let rows = c.query(
        "INSERT INTO staff_actions (world, account_id, issuer, issuer_id, issuer_user_id, user_id, action, detail) VALUES (?, ?, ?, ?, ?, ?, ?, ?::jsonb) RETURNING id, (extract(epoch FROM at) * 1000000)::bigint",
        &[
            P::Int(world),
            long_or_null(account),
            P::Str(issuer.map(str::to_string)),
            long_or_null(issuer_id),
            long_or_null(issuer_user),
            long_or_null(user),
            P::Str(action.map(str::to_string)),
            P::str(detail),
        ],
    )?;
    let row = rows.first().ok_or_else(|| SqlError::new(None, "an insert returned no row"))?;
    Ok([get::long(row, 1)?, get::long(row, 2)?])
}

// ---- the sessions a change reads, the user's own changes, the bus's notifications and renames ----

/// Where a change hands each message it makes for the bus: inside `c`'s transaction on a bus in the database, else
/// kept for after the commit.
pub type Post<'a> = &'a mut dyn FnMut(&mut Conn, Message) -> Result<(), Failure>;

/// `CharacterRows.USER_FLAGS`: the user `u`'s flags' columns, which [`super::character_rows::flags`] reads.
const USER_FLAGS: &str = "u.mute_until_ms, u.global_mute_until_ms, u.shadow_mute, u.map_hidden";

/// `AccountRows.LOG_OUT` (AccountRows.java:437): the action of a logout a character's own user asked for elsewhere:
/// a session of theirs ended or revoked, or their game password written. Its world makes it an ordinary logout
/// request and then closes the connection, never a kick. A deliberate deviation (design §2, D-self-service-logout).
pub const LOG_OUT: &str = "logout";

/// `AccountRows.Held`: the world holding an account's session, the session's epoch and the account's character
/// there; world 0 for none.
#[derive(Clone, Copy, Debug, Default)]
struct HeldSession {
    world: i32,
    epoch: i64,
    character: i64,
}

/// `AccountRows.Sessions` (AccountRows.java:40-52): the sessions an account's characters hold, one a realm: the first
/// is the one a change tells and makes only where held, the rest are kicked with it,
/// a deliberate deviation (design §2, D-session-per-realm).
#[derive(Clone, Debug, Default)]
struct Sessions {
    held: Vec<HeldSession>,
}

impl Sessions {
    fn first(&self) -> HeldSession {
        self.held.first().copied().unwrap_or_default()
    }

    /// The rest, which a kick reaches too; none without one.
    fn rest(&self, kick: bool) -> Vec<Held> {
        if !kick || self.held.len() < 2 {
            return Vec::new();
        }
        self.held[1..].iter().map(|h| Held { world: h.world, epoch: h.epoch }).collect()
    }
}

/// `AccountRows.sessions` (AccountRows.java:62-90): the sessions of each account named, read under a share lock, by
/// account id, the realm of world `world` first, then by realm; an account no world holds is absent. Each character
/// with no session row is given one first, as a claim gives it.
fn sessions(c: &mut Conn, accounts: &[i64], world: i32) -> Result<HashMap<i64, Sessions>, SqlError> {
    let mut out: HashMap<i64, Sessions> = HashMap::new();
    if accounts.is_empty() {
        return Ok(out);
    }
    c.update(
        "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id = ANY (?) ORDER BY account_id, realm ON CONFLICT DO NOTHING",
        &[P::Longs(accounts.to_vec())],
    )?;
    for rs in c.query(
        "SELECT s.account_id, s.world, s.epoch, ch.id FROM game_sessions s LEFT JOIN characters ch ON ch.account_id = s.account_id AND ch.realm = s.realm WHERE s.account_id = ANY (?) ORDER BY s.account_id, s.realm IS NOT DISTINCT FROM (SELECT realm FROM worlds WHERE number = ?) DESC, s.realm FOR SHARE OF s",
        &[P::Longs(accounts.to_vec()), P::Int(world)],
    )? {
        if let Some(w) = get::opt_int(&rs, 2)? {
            out.entry(get::long(&rs, 1)?).or_default().held.push(HeldSession {
                world: w,
                epoch: get::long(&rs, 3)?,
                character: get::long(&rs, 4)?,
            });
        }
    }
    Ok(out)
}

/// `AccountRows.accountsOf` (AccountRows.java:93-104): the ids of the user's accounts, in id order, read without a
/// lock.
fn accounts_of(c: &mut Conn, user: i64) -> Result<Vec<i64>, SqlError> {
    let mut out = Vec::new();
    for rs in c.query("SELECT id FROM accounts WHERE user_id = ? ORDER BY id", &[P::Long(user)])? {
        out.push(get::long(&rs, 1)?);
    }
    Ok(out)
}

fn concat(ids: &[i64], id: i64) -> Vec<i64> {
    let mut out = ids.to_vec();
    out.push(id);
    out
}

/// `versions.get(id)`, the version [`write`] gave the account `id`: a `NullPointerException` in Java where none.
fn version_of(versions: &HashMap<i64, i64>, id: i64) -> Result<i64, Failure> {
    versions
        .get(&id)
        .copied()
        .ok_or_else(|| Failure::Thrown(StoreError::IllegalState(format!("no version of account {id}"))))
}

/// `new StaffOrder.AccountChanged(state, previousName, heldWorld, heldEpoch, kick, lines, world, unregisterLater)`:
/// no logout of the user's own asking, and no other session kicked.
#[allow(clippy::too_many_arguments)]
fn changed(
    state: AccountState,
    previous_name: Option<String>,
    held_world: i32,
    held_epoch: i64,
    kick: bool,
    lines: Vec<String>,
    world: i32,
    unregister_later: bool,
) -> AccountChanged {
    AccountChanged {
        state,
        previous_name,
        held_world,
        held_epoch,
        kick,
        lines,
        world,
        unregister_later,
        log_out: false,
        also_kicked: Vec::new(),
    }
}

fn wired(order: StaffOrder) -> Result<Message, Failure> {
    let body = wire::staff(&wire::Staff { realm: String::new(), order })
        .map_err(|e| Failure::Thrown(StoreError::IllegalState(e.to_string())))?;
    Ok(Message::of(ALL_WORLDS, wire::STAFF, body))
}

/// `AccountRows.notification` (AccountRows.java:673-675): the bus message of an account change, for every world, the
/// one that made it included: a kick of a session its own claim took after the change was asked is its own to apply
/// (docs/account-changes.md §4.3).
pub fn notification(o: &AccountChanged) -> Result<Message, Failure> {
    wired(StaffOrder::AccountChanged(o.clone()))
}

/// `AccountRows.parked` (AccountRows.java:678-680): the bus message of a rename parked with the world that holds the
/// session, for every world as an account change's.
pub fn parked(o: &RenameParked) -> Result<Message, Failure> {
    wired(StaffOrder::RenameParked(o.clone()))
}

/// `AccountRows.ENDS`: the mutes a merge of two users' sanctions compares, each an end as the ban's is.
const ENDS: [Flag; 2] = [Flag::MuteExpires, Flag::GlobalMute];

/// `AccountRows.stricter` (AccountRows.java:275-309): user `to`'s sanctions made the stricter of its own and user
/// `from`'s, whose account `moving` is moving to it ([`move_account`]), both users locked: written, with every
/// account of `to`'s changed and told, only where that changes `to`'s.
#[allow(clippy::too_many_arguments)]
fn stricter(
    c: &mut Conn,
    from: i64,
    to: i64,
    moving: i64,
    issuer: Option<&str>,
    issuer_user: Option<i64>,
    now_ms: i64,
    held: &HashMap<i64, Sessions>,
    post: Post<'_>,
) -> Result<(), Failure> {
    let missing = || Failure::Thrown(StoreError::IllegalState("NullPointerException: no such user".to_string()));
    let f = user_state(c, from)?.ok_or_else(missing)?;
    let t = user_state(c, to)?.ok_or_else(missing)?;
    let banned = if stricter_end(t.banned, f.banned, now_ms) { f.banned } else { t.banned };
    let mut flags = t.flags;
    for k in ENDS {
        let theirs = end_of(flag_end(&f.flags, k));
        if stricter_end(end_of(flag_end(&t.flags, k)), theirs, now_ms) {
            flags = with_flag(flags, k, &CacheValue::Long(theirs))?;
        }
    }
    // A shadow mute goes with a mute of the moving user's that still holds; with none it says nothing.
    let from_muted = holds(end_of(f.flags.mute_expires), now_ms) || holds(end_of(f.flags.global_mute), now_ms);
    if from_muted && f.flags.shadow_mute == Some(true) && t.flags.shadow_mute != Some(true) {
        flags = with_flag(flags, Flag::ShadowMute, &CacheValue::Bool(true))?;
    }
    if banned == t.banned && flags == t.flags {
        return Ok(());
    }
    let kicks = holds(banned, now_ms) && !holds(t.banned, now_ms);
    let versions = write(c, to, t.rank, banned, &flags, post)?;
    let detail = format!("{{\"from_user\": {from}, \"account\": {moving}, \"banned_until_ms\": {banned}}}");
    if versions.is_empty() {
        user_row(c, None, to, issuer, issuer_user, "user_sanctions_merged", &detail)?;
    }
    for x in lock_user(c, to)?.unwrap_or_default() {
        let version = version_of(&versions, x.id)?;
        user_row_version(c, Some(x.id), to, issuer, issuer_user, "user_sanctions_merged", &detail, Some(version))?;
        let all = if kicks { held.get(&x.id).cloned().unwrap_or_default() } else { Sessions::default() };
        let h = all.first();
        let state = AccountState {
            id: x.id,
            username: x.username.clone(),
            former_name: x.former_name.clone(),
            rank: t.rank,
            version,
            banned,
            flags,
        };
        let mut o = changed(state, None, h.world, h.epoch, kicks, Vec::new(), 0, false);
        o.also_kicked = all.rest(kicks);
        post(c, notification(&o)?)?;
    }
    Ok(())
}

/// `(Long) flags.get(k)` of a mute's end.
fn flag_end(flags: &UserFlags, k: Flag) -> Option<i64> {
    match k {
        Flag::MuteExpires => flags.mute_expires,
        _ => flags.global_mute,
    }
}

/// `AccountRows.UserState`: a user's label and state as a sanction finds it locked, and whether any world holds a
/// session of any of its accounts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserState {
    pub label: String,
    pub rank: i32,
    pub banned: i64,
    pub flags: UserFlags,
    pub held: bool,
}

/// `AccountRows.userState` (AccountRows.java:312-323): the user's label, rank, ban and flags as stored, not held;
/// none for no such user.
pub fn user_state(c: &mut Conn, user: i64) -> Result<Option<UserState>, SqlError> {
    let found = c.query(
        &format!("SELECT u.rank, u.banned_until_ms, {USER_FLAGS}, u.label FROM users u WHERE u.id = ?"),
        &[P::Long(user)],
    )?;
    let Some(rs) = found.first() else {
        return Ok(None);
    };
    Ok(Some(UserState {
        label: get::string(rs, 7)?,
        rank: get::int(rs, 1)?,
        banned: get::long(rs, 2)?,
        flags: super::character_rows::flags(rs, 3)?,
        held: false,
    }))
}

/// Whether the end `theirs` outlasts `ours` at `now_ms`: -1, for good, outlasts every end; one past, none.
fn stricter_end(ours: i64, theirs: i64, now_ms: i64) -> bool {
    holds(theirs, now_ms) && ours != -1 && (theirs == -1 || theirs > ours)
}

/// `AccountRows.endOf`: a mute's end, 0 for none.
pub fn end_of(v: Option<i64>) -> i64 {
    v.unwrap_or(0)
}

fn holds(banned: i64, now_ms: i64) -> bool {
    banned == -1 || banned > now_ms
}

/// `AccountRows.Sanction`: what a sanction writes: the ban's end (none leaves it), the flags, whether it kicks, and
/// its lines for a player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sanction {
    pub banned: Option<i64>,
    pub flags: Vec<FlagChange>,
    pub kick: bool,
    pub lines: Vec<String>,
    pub detail: String,
}

/// `AccountRows.Sanctioning`: a sanction chosen on the user's state as locked; it may refuse by failing.
pub type Sanctioning<'a> = &'a mut dyn FnMut(&UserState) -> Result<Sanction, Failure>;

/// `AccountRows.Sanctioned`: what a sanction found and how many of the user's accounts a world held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sanctioned {
    pub before: UserState,
    pub held: i32,
}

/// `AccountRows.sanctionUser` (AccountRows.java:381-428): a ban or mute of the user `user` as a whole, the website's:
/// every one of its accounts' sessions read under a share lock first, then the user's row and its accounts' rows
/// locked; `sanctioning` chooses the change on that state (and may refuse); the user's state written, every account's
/// version moved on, a staff row for each by `issuer` (its user `issuer_user`) about the user, and a notification each,
/// which the world holding that account's session takes with the kick and the lines.
/// A deliberate deviation (design §2, D-user-state). None for no user.
pub fn sanction_user(
    c: &mut Conn,
    user: i64,
    issuer: Option<&str>,
    issuer_user: Option<i64>,
    action: &str,
    sanctioning: Sanctioning<'_>,
    post: Post<'_>,
) -> Result<Option<Sanctioned>, Failure> {
    let mut attempt = 0;
    loop {
        let ids = accounts_of(c, user)?;
        let held = sessions(c, &ids, 0)?;
        let Some(all) = lock_user(c, user)? else {
            return Ok(None);
        };
        // An account given to or taken from the user between the read and the lock: read again under the user's
        // lock, which every such move takes.
        if all.iter().map(|a| a.id).collect::<Vec<_>>() != ids {
            if attempt < 2 {
                attempt += 1;
                continue;
            }
            return Err(Failure::Thrown(StoreError::IllegalState(format!(
                "user #{user}'s accounts changed while it was locked"
            ))));
        }
        let found = {
            let rows = c.query(
                &format!("SELECT u.rank, u.banned_until_ms, {USER_FLAGS}, u.label FROM users u WHERE u.id = ?"),
                &[P::Long(user)],
            )?;
            let rs = &rows[0];
            UserState {
                label: get::string(rs, 7)?,
                rank: get::int(rs, 1)?,
                banned: get::long(rs, 2)?,
                flags: super::character_rows::flags(rs, 3)?,
                held: !held.is_empty(),
            }
        };
        let s = sanctioning(&found)?;
        let banned = s.banned.unwrap_or(found.banned);
        let flags = applied(found.flags, &s.flags)?;
        let versions = write(c, user, found.rank, banned, &flags, post)?;
        if all.is_empty() {
            user_row(c, None, user, issuer, issuer_user, action, &s.detail)?;
        }
        let tells = s.kick || !s.lines.is_empty();
        for x in &all {
            let version = version_of(&versions, x.id)?;
            user_row_version(c, Some(x.id), user, issuer, issuer_user, action, &s.detail, Some(version))?;
            let sx = if tells { held.get(&x.id).cloned().unwrap_or_default() } else { Sessions::default() };
            let h = sx.first();
            // ::kick's alone of the kicks, not a ban's (GameDatabase.java:467-469).
            let later = s.kick && action == "kick";
            let state = AccountState {
                id: x.id,
                username: x.username.clone(),
                former_name: x.former_name.clone(),
                rank: found.rank,
                version,
                banned,
                flags,
            };
            let mut o = changed(state, None, h.world, h.epoch, s.kick, s.lines.clone(), 0, later);
            o.also_kicked = sx.rest(s.kick);
            post(c, notification(&o)?)?;
        }
        return Ok(Some(Sanctioned { before: found, held: held.len() as i32 }));
    }
}

/// `AccountRows.logOutTokenLogins` (AccountRows.java:445-453): before a write of user `user`'s game password, which
/// revokes every login token of theirs (V15's trigger), the characters those tokens logged in logged out where they
/// play ([`LOG_OUT`]), each by `issuer` on world `world`'s behalf (0 for none); the account named `except` kept.
pub fn log_out_token_logins(
    c: &mut Conn,
    user: i64,
    except: Option<&str>,
    issuer: Option<&str>,
    world: i32,
    post: Post<'_>,
) -> Result<(), Failure> {
    for name in super::session_token_rows::opened_by(c, "t.user_id = ?", &[P::Long(user)])? {
        if !fastrsc_java::string::equals_ignore_case(&name, except.unwrap_or("")) {
            let logout = AccountChange {
                username: name,
                rank: None,
                banned: None,
                flags: Vec::new(),
                kick: true,
                issuer: issuer.map(str::to_string),
                action: LOG_OUT.to_string(),
                password_of: None,
                command: None,
            };
            change(c, &logout, world, post, None)?;
        }
    }
    Ok(())
}

/// `AccountRows.changeUser` (AccountRows.java:466-505): a change of the user `user`'s own state outside a world, the
/// operator's or an admin's: its game password (`password` with its legacy `salt`; none leaves it), its rank (none
/// leaves it), every one of its accounts' versions moved on, its staff row (`action` by `issuer`, `detail` a JSON
/// object) and its notification; a user with no account has one staff row of its own. False for no user.
#[allow(clippy::too_many_arguments)]
pub fn change_user(
    c: &mut Conn,
    user: i64,
    password: Option<&str>,
    salt: Option<&str>,
    rank: Option<i32>,
    issuer: Option<&str>,
    issuer_user: Option<i64>,
    action: &str,
    detail: &str,
    post: Post<'_>,
) -> Result<bool, Failure> {
    let Some(all) = lock_user(c, user)? else {
        return Ok(false);
    };
    if let Some(password) = password {
        log_out_token_logins(c, user, None, issuer, 0, post)?;
        c.update(
            "UPDATE users SET password = ?, password_salt = ? WHERE id = ?",
            &[P::str(password), P::str(salt.unwrap_or("")), P::Long(user)],
        )?;
    }
    let (new_rank, banned, flags) = {
        let rows = c.query(
            &format!("SELECT u.rank, u.banned_until_ms, {USER_FLAGS} FROM users u WHERE u.id = ?"),
            &[P::Long(user)],
        )?;
        let rs = &rows[0];
        (rank.map_or_else(|| get::int(rs, 1), Ok)?, get::long(rs, 2)?, super::character_rows::flags(rs, 3)?)
    };
    let versions = write(c, user, new_rank, banned, &flags, post)?;
    if all.is_empty() {
        user_row(c, None, user, issuer, issuer_user, action, detail)?;
    }
    for x in &all {
        let version = version_of(&versions, x.id)?;
        user_row_version(c, Some(x.id), user, issuer, issuer_user, action, detail, Some(version))?;
        let state = AccountState {
            id: x.id,
            username: x.username.clone(),
            former_name: x.former_name.clone(),
            rank: new_rank,
            version,
            banned,
            flags,
        };
        post(c, notification(&changed(state, None, 0, 0, false, Vec::new(), 0, false))?)?;
    }
    Ok(true)
}

/// `AccountRows.moveAccount` (AccountRows.java:517-571): the account `account` moved to the user `to`: both users'
/// rows locked in id order, then the account's; the account takes the new user's rank, flags and password, its
/// version moved on, its staff row and its notification, which kicks its player where it is held when the user's
/// ban holds at `now_ms`. The sanctions the account brings are the user's after it, the stricter of each kept, a
/// deliberate deviation (design §2, D-user-state). False for no such account or user.
pub fn move_account(
    c: &mut Conn,
    account: i64,
    to: i64,
    issuer: Option<&str>,
    issuer_user: Option<i64>,
    now_ms: i64,
    post: Post<'_>,
) -> Result<bool, Failure> {
    let found = c.query("SELECT user_id FROM accounts WHERE id = ?", &[P::Long(account)])?;
    let Some(rs) = found.first() else {
        return Ok(false);
    };
    let from = get::long(rs, 1)?;
    let ids = concat(&accounts_of(c, to)?, account);
    let held = sessions(c, &ids, 0)?;
    let n =
        c.query("SELECT id FROM users WHERE id IN (?, ?) ORDER BY id FOR UPDATE", &[P::Long(from), P::Long(to)])?.len();
    if n != if from == to { 1 } else { 2 } {
        return Ok(false);
    }
    if from != to {
        stricter(c, from, to, account, issuer, issuer_user, now_ms, &held, post)?;
    }
    if c.update(
        "UPDATE accounts SET user_id = ?, version = version + 1 WHERE id = ? AND user_id = ?",
        &[P::Long(to), P::Long(account), P::Long(from)],
    )? != 1
    {
        return Ok(false);
    }
    let a = {
        let rows = c.query(&format!("SELECT {ACCOUNT_COLUMNS} FROM {ACCOUNTS} WHERE a.id = ?"), &[P::Long(account)])?;
        Account::read(&rows[0], 1)?
    };
    user_row_version(
        c,
        Some(account),
        to,
        issuer,
        issuer_user,
        "user_account_moved",
        &format!("{{\"from_user\": {from}, \"to_user\": {to}}}"),
        Some(a.version),
    )?;
    let kick = a.banned == -1 || a.banned > now_ms;
    let mine = held.get(&account).cloned().unwrap_or_default();
    let h = mine.first();
    let mut o = changed(
        state(&a, a.version),
        None,
        if kick { h.world } else { 0 },
        if kick { h.epoch } else { 0 },
        kick,
        Vec::new(),
        0,
        false,
    );
    o.also_kicked = mine.rest(kick);
    post(c, notification(&o)?)?;
    Ok(true)
}

/// `AccountRows.userRow` (AccountRows.java:577-580): a staff row about the user `user` by the operator's tools or
/// the website (world 0): of its account `account` where one is named.
pub fn user_row(
    c: &mut Conn,
    account: Option<i64>,
    user: i64,
    issuer: Option<&str>,
    issuer_user: Option<i64>,
    action: &str,
    detail: &str,
) -> Result<(), SqlError> {
    user_row_version(c, account, user, issuer, issuer_user, action, detail, None)
}

/// `AccountRows.userRow` (AccountRows.java:582-595), with the version the account's change made.
#[allow(clippy::too_many_arguments)]
fn user_row_version(
    c: &mut Conn,
    account: Option<i64>,
    user: i64,
    issuer: Option<&str>,
    issuer_user: Option<i64>,
    action: &str,
    detail: &str,
    version: Option<i64>,
) -> Result<(), SqlError> {
    c.update(
        "INSERT INTO staff_actions (world, account_id, version, issuer, issuer_user_id, user_id, action, detail) VALUES (0, ?, ?, ?, ?, ?, ?, ?::jsonb)",
        &[
            long_or_null(account),
            long_or_null(version),
            P::Str(issuer.map(str::to_string)),
            long_or_null(issuer_user),
            P::Long(user),
            P::str(action),
            P::str(detail),
        ],
    )?;
    Ok(())
}

/// `AccountRows.mapSessionsChanged` (AccountRows.java:641-652): every website session of the user `user` told the
/// JVMs as changed: what their map tokens name is no longer so, and their links end at once
/// (docs/2026-11-24-world-map.md §7.2). A deliberate deviation (design §2, D-map-link).
fn map_sessions_changed(c: &mut Conn, user: i64, post: Post<'_>) -> Result<(), Failure> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    for rs in c.query("SELECT id FROM website_sessions WHERE user_id = ? ORDER BY id", &[P::Long(user)])? {
        let id = get::string(&rs, 1)?;
        let m = wire::map_session(&MapSession { key: map_session::key(&id), ended: false, at_ms: now })
            .map_err(|e| Failure::Thrown(StoreError::IllegalState(e.to_string())))?;
        post(c, m)?;
    }
    Ok(())
}

/// `AccountRows.landed` (AccountRows.java:658-667): whether the account's staff rows hold `version` written by
/// `world`: one world's account changes run one at a time on its account lane, so that row is the earlier attempt's.
pub fn landed(c: &mut Conn, account: i64, world: i32, version: i64) -> Result<bool, SqlError> {
    Ok(!c
        .query(
            "SELECT 1 FROM staff_actions WHERE account_id = ? AND world = ? AND version = ?",
            &[P::Long(account), P::Int(world), P::Long(version)],
        )?
        .is_empty())
}

/// `AccountRows.rename` (AccountRows.java:799-882): `renamePlayer` then `insertFormerName`
/// (MySqlGameDatabase.java:179-221, :2838-2852): the account's name, hash and former name, every friend entry of the
/// old name (its case aside) and every ignore of its hash moved to the new name, and the old name among the
/// account's former names; with the account's version, its staff row and the notification. `r`'s character id is
/// not read. A friend entry a lister already has of the new name gives way to the moved one, as a friend is keyed by
/// its hash; an ignore list that names both keeps both, as upstream's does.
pub fn rename(c: &mut Conn, account: i64, r: &Rename, world: i32, post: Post<'_>) -> Result<(), Failure> {
    let new_hash = username_to_hash(&r.new_name);
    let old_hash = username_to_hash(&r.old_name);
    let found = c.query("SELECT username FROM accounts WHERE id = ? FOR UPDATE", &[P::Long(account)])?;
    let previous = match found.first() {
        Some(rs) => Some(get::string(rs, 1)?),
        None => None,
    };
    c.update(
        "UPDATE accounts SET username = ?, username_hash = ?, former_name = ?, version = version + 1 WHERE id = ?",
        &[P::str(&r.new_name), P::Long(new_hash), P::str(&r.former_name), P::Long(account)],
    )?;
    if new_hash != old_hash {
        c.update(
            "DELETE FROM account_friends f USING account_friends o WHERE lower(o.name) = lower(?) AND f.account_id = o.account_id AND f.hash = ?",
            &[P::str(&r.old_name), P::Long(new_hash)],
        )?;
    }
    c.update(
        "UPDATE account_friends SET name = ?, former_name = ?, hash = ? WHERE lower(name) = lower(?)",
        &[P::str(&r.new_name), P::str(&r.former_name), P::Long(new_hash), P::str(&r.old_name)],
    )?;
    // Each ignore of the old hash takes the new one where it stands, its ord kept, and a lister's entries of the new
    // hash, those it already had among them, are numbered again in ord's order: first to negative numbers, which no
    // stored entry has, then back, so no two entries ever hold one key.
    // A list already naming the new name so keeps its copies in their stored order, not in the order a lister's memory adds them: a deliberate deviation (design §2, D-ignores-by-entry).
    c.update(
        "UPDATE account_ignores g SET hash = ?, nth = -1 - r.n, former_hash = CASE WHEN g.hash = ? THEN ? ELSE g.former_hash END FROM (SELECT account_id, hash, nth, row_number() OVER (PARTITION BY account_id ORDER BY ord, nth) - 1 n FROM account_ignores WHERE hash IN (?, ?) AND account_id IN (SELECT account_id FROM account_ignores WHERE hash = ?)) r WHERE g.account_id = r.account_id AND g.hash = r.hash AND g.nth = r.nth",
        &[
            P::Long(new_hash),
            P::Long(old_hash),
            P::Long(r.former_hash),
            P::Long(old_hash),
            P::Long(new_hash),
            P::Long(old_hash),
        ],
    )?;
    c.update("UPDATE account_ignores SET nth = -1 - nth WHERE hash = ? AND nth < 0", &[P::Long(new_hash)])?;
    if new_hash != old_hash {
        // The account's changes to its socials that its stored ones do not hold, which a login reads by its name:
        // under the new one (D-socials-every-realm).
        c.update(
            "UPDATE bus_messages SET body = int8send(?) || substring(body FROM 9) WHERE kind = 15 AND substring(body FROM 1 FOR 8) = int8send(?)",
            &[P::Long(new_hash), P::Long(old_hash)],
        )?;
    }
    c.update(
        "INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason) VALUES (?, (SELECT coalesce(max(ord) + 1, 0) FROM account_former_names WHERE account_id = ?), ?, ?, ?, ?, ?)",
        &[
            P::Long(account),
            P::Long(account),
            P::str(&r.old_name),
            P::Int(r.change_type),
            P::Long(r.time_sec),
            P::str(&r.who_changed),
            P::str(&r.reason),
        ],
    )?;
    let a = {
        let rows = c.query(&format!("SELECT {ACCOUNT_COLUMNS} FROM {ACCOUNTS} WHERE a.id = ?"), &[P::Long(account)])?;
        Account::read(&rows[0], 1)?
    };
    staff_row(
        c,
        world,
        Some(account),
        Some(a.version),
        Some(&r.who_changed),
        Some("rename"),
        &format!(
            "{{\"from\": {}, \"to\": {}, \"change_type\": {}}}",
            json(&r.old_name),
            json(&r.new_name),
            r.change_type
        ),
    )?;
    post(c, notification(&changed(state(&a, a.version), previous, 0, 0, false, Vec::new(), world, false))?)?;
    Ok(())
}
