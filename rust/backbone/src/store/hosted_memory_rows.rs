//! `fastrsc.backbone.store.HostedMemoryRows`: a hosted bot's memory's rows (docs/hosted-engine.md §10,
//! docs/schema.md): `hosted_memory` by character, `hosted_world_memory` by user and world, `hosted_user_memory` by
//! user.
//! A deliberate deviation (design §2, D-hosted-engine).

use crate::sql::{Conn, P, SqlError, get};
use fastrsc_server::persist::hosted_memory::{Kept, Loaded, Saved, User};
use tokio_postgres::Row;

const READ: &str = "SELECT a.user_id, m.base, m.log, m.kept, w.base, w.log, w.kept, u.version, u.memory, u.kept FROM characters c JOIN accounts a ON a.id = c.account_id LEFT JOIN hosted_memory m ON m.character_id = c.id LEFT JOIN hosted_world_memory w ON w.user_id = a.user_id AND w.world = ? LEFT JOIN hosted_user_memory u ON u.user_id = a.user_id WHERE c.id = ?";

const BOT_ROW: &str = "SELECT m.base, m.log, m.kept FROM hosted_memory m JOIN characters ch ON ch.id = m.character_id JOIN accounts a ON a.id = ch.account_id WHERE m.character_id = ? AND a.user_id = ?";

const WORLD_ROW: &str = "SELECT base, log, kept FROM hosted_world_memory WHERE world = ? AND user_id = ?";

/// The memory of the hosted bot of character `id`, with its user's on `world`; none for no such character.
pub fn read(c: &mut Conn, id: i64, world: i32) -> Result<Option<Loaded>, SqlError> {
    let rows = c.query(READ, &[P::Int(world), P::Long(id)])?;
    let Some(rs) = rows.first() else {
        return Ok(None);
    };
    let user = match get::bytes(rs, 9)? {
        None => User::NONE,
        Some(bytes) => User { version: get::long(rs, 8)?, bytes, kept: get::long(rs, 10)? },
    };
    Ok(Some(Loaded { user_id: get::long(rs, 1)?, bot: kept(rs, 2)?, world: kept(rs, 5)?, user }))
}

/// The store whose base, log and what it takes are columns `at` on; empty for none.
fn kept(rs: &Row, at: usize) -> Result<Kept, SqlError> {
    Ok(match get::bytes(rs, at)? {
        None => Kept::EMPTY,
        Some(base) => Kept { base, log: get::bytes(rs, at + 1)?.unwrap_or_default(), kept: get::long(rs, at + 2)? },
    })
}

/// `s`, which a save of character `id` carries: each store it changed written over what was kept, the user's only
/// over an earlier version. `s`'s stores are given apart, as the latest save that changed each has it.
pub fn write(
    c: &mut Conn,
    id: i64,
    user_id: i64,
    world: i32,
    bot: Option<&Kept>,
    world_memory: Option<&Kept>,
    user: Option<&User>,
) -> Result<(), SqlError> {
    if let Some(bot) = bot {
        c.update(
            "INSERT INTO hosted_memory (character_id, base, log, kept) VALUES (?, ?, ?, ?) ON CONFLICT (character_id) DO UPDATE SET base = excluded.base, log = excluded.log, kept = excluded.kept, saved_at = now()",
            &[P::Long(id), P::Bytes(Some(bot.base.clone())), P::Bytes(Some(bot.log.clone())), P::Long(bot.kept)],
        )?;
    }
    if let Some(mine) = world_memory {
        c.update(
            "INSERT INTO hosted_world_memory (user_id, world, base, log, kept) VALUES (?, ?, ?, ?, ?) ON CONFLICT (user_id, world) DO UPDATE SET base = excluded.base, log = excluded.log, kept = excluded.kept, saved_at = now()",
            &[
                P::Long(user_id),
                P::Int(world),
                P::Bytes(Some(mine.base.clone())),
                P::Bytes(Some(mine.log.clone())),
                P::Long(mine.kept),
            ],
        )?;
    }
    if let Some(user) = user {
        c.update(
            "INSERT INTO hosted_user_memory (user_id, version, memory, kept) VALUES (?, ?, ?, ?) ON CONFLICT (user_id) DO UPDATE SET version = excluded.version, memory = excluded.memory, kept = excluded.kept, saved_at = now() WHERE hosted_user_memory.version < excluded.version",
            &[P::Long(user_id), P::Long(user.version), P::Bytes(Some(user.bytes.clone())), P::Long(user.kept)],
        )?;
    }
    Ok(())
}

/// [`write`] of one save's `s`.
pub fn write_saved(c: &mut Conn, id: i64, s: &Saved) -> Result<(), SqlError> {
    write(c, id, s.user_id, s.world, s.bot.as_ref(), s.world_memory.as_ref(), s.user.as_ref())
}

/// User `user_id`'s rows as `CharacterStore::hosted_memory_rows` reads them.
pub fn rows(c: &mut Conn, user_id: i64, character_id: i64, world: i32) -> Result<Loaded, SqlError> {
    let mut bot = None;
    let mut mine = None;
    let mut user = User::NONE;
    if character_id != 0 {
        bot = kept_row(c, BOT_ROW, character_id, user_id, false)?;
    }
    if world != 0 {
        mine = kept_row(c, WORLD_ROW, i64::from(world), user_id, false)?;
    }
    let found =
        c.query("SELECT version, memory, kept FROM hosted_user_memory WHERE user_id = ?", &[P::Long(user_id)])?;
    if let Some(rs) = found.first() {
        user =
            User { version: get::long(rs, 1)?, bytes: get::bytes(rs, 2)?.unwrap_or_default(), kept: get::long(rs, 3)? };
    }
    Ok(Loaded { user_id, bot: bot.unwrap_or(Kept::EMPTY), world: mine.unwrap_or(Kept::EMPTY), user })
}

/// The row `sql` reads of `a` and `b`, locked with `lock`; none for none. `a` is bound as the Java store binds it, a
/// long, whether it is a character's id or a world's number.
fn kept_row(c: &mut Conn, sql: &str, a: i64, b: i64, lock: bool) -> Result<Option<Kept>, SqlError> {
    let locked;
    let sql = if lock {
        locked = format!("{sql} FOR UPDATE");
        locked.as_str()
    } else {
        sql
    };
    let found = c.query(sql, &[P::Long(a), P::Long(b)])?;
    Ok(match found.first() {
        None => None,
        Some(rs) => Some(Kept {
            base: get::bytes(rs, 1)?.unwrap_or_default(),
            log: get::bytes(rs, 2)?.unwrap_or_default(),
            kept: get::long(rs, 3)?,
        }),
    })
}

/// One row replaced where it holds what `was` read (`CharacterStore::hosted_memory_replace`); false where it changed
/// since.
#[allow(clippy::too_many_arguments)]
pub fn replace(
    c: &mut Conn,
    user_id: i64,
    character_id: i64,
    world: i32,
    was: &Loaded,
    kept: &Kept,
    user: &User,
) -> Result<bool, SqlError> {
    if character_id != 0 {
        let now = kept_row(c, BOT_ROW, character_id, user_id, true)?;
        if !same(now.as_ref(), &was.bot) {
            return Ok(false);
        }
        return upsert(
            c,
            now.is_some(),
            "INSERT INTO hosted_memory (character_id, base, log, kept) VALUES (?, ?, ?, ?)",
            "UPDATE hosted_memory SET base = ?, log = ?, kept = ?, saved_at = now() WHERE character_id = ?",
            character_id,
            0,
            kept,
        );
    }
    if world != 0 {
        let now = kept_row(c, WORLD_ROW, i64::from(world), user_id, true)?;
        if !same(now.as_ref(), &was.world) {
            return Ok(false);
        }
        return upsert(
            c,
            now.is_some(),
            "INSERT INTO hosted_world_memory (user_id, world, base, log, kept) VALUES (?, ?, ?, ?, ?)",
            "UPDATE hosted_world_memory SET base = ?, log = ?, kept = ?, saved_at = now() WHERE user_id = ? AND world = ?",
            user_id,
            world,
            kept,
        );
    }
    if was.user.version == 0 {
        let n = c.update(
            "INSERT INTO hosted_user_memory (user_id, version, memory, kept) VALUES (?, ?, ?, ?) ON CONFLICT (user_id) DO NOTHING",
            &[P::Long(user_id), P::Long(user.version), P::Bytes(Some(user.bytes.clone())), P::Long(user.kept)],
        )?;
        return Ok(n == 1);
    }
    let n = c.update(
        "UPDATE hosted_user_memory SET version = ?, memory = ?, kept = ?, saved_at = now() WHERE user_id = ? AND version = ?",
        &[
            P::Long(user.version),
            P::Bytes(Some(user.bytes.clone())),
            P::Long(user.kept),
            P::Long(user_id),
            P::Long(was.user.version),
        ],
    )?;
    Ok(n == 1)
}

/// Whether a row read now, none for none, holds what was read before, the empty for none.
fn same(now: Option<&Kept>, was: &Kept) -> bool {
    match now {
        None => was.base.is_empty() && was.log.is_empty(),
        Some(now) => now.base == was.base && now.log == was.log,
    }
}

/// `kept` written: inserted where no row was, a row that came since refusing it; else the row updated.
fn upsert(
    c: &mut Conn,
    present: bool,
    insert: &str,
    update: &str,
    key: i64,
    world: i32,
    kept: &Kept,
) -> Result<bool, SqlError> {
    let mut params = Vec::with_capacity(5);
    if !present {
        params.push(P::Long(key));
        if world != 0 {
            params.push(P::Int(world));
        }
        params.push(P::Bytes(Some(kept.base.clone())));
        params.push(P::Bytes(Some(kept.log.clone())));
        params.push(P::Long(kept.kept));
        return Ok(c.update(&format!("{insert} ON CONFLICT DO NOTHING"), &params)? == 1);
    }
    params.push(P::Bytes(Some(kept.base.clone())));
    params.push(P::Bytes(Some(kept.log.clone())));
    params.push(P::Long(kept.kept));
    params.push(P::Long(key));
    if world != 0 {
        params.push(P::Int(world));
    }
    Ok(c.update(update, &params)? == 1)
}
