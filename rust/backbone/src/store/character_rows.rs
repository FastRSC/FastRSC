//! `fastrsc.backbone.store.CharacterRows`: a character's rows as the schema keeps them (docs/schema.md §2.2): the
//! character's one row of arrays, its bank row, its presets' rows and its account's friend and ignore entries; how
//! a read turns them into a [`CharacterRow`] and how a save writes what differs from the image, any number of
//! characters at once, one batch per statement.

use crate::sql::{Conn, Failure, P, SqlError, get};
use crate::store::cache_keys::CacheKeys;
use fastrsc_server::model::player::CacheValue;
use fastrsc_server::model::player::player::BANK_PRESETS;
use fastrsc_server::persist::character_row::{cache_text, cache_type, cache_value, pairs};
use fastrsc_server::persist::character_store::{Flag, UserFlags};
use fastrsc_server::persist::socials::{DELAYED_IGNORES_KEPT, SocialsAt};
use fastrsc_server::persist::{
    Appearance, CacheMap, CharacterRow, Counts, Friend, Ignore, IronMan, JavaKey, Preset, Settings, Slot, StoreError,
};
use std::collections::{HashMap, HashSet};
use tokio_postgres::Row;

/// The players table's appearance defaults (core.sqlite:238-260), a character made before its appearance is set.
pub const NEW_APPEARANCE: Appearance = Appearance {
    hair_colour: 2,
    top_colour: 8,
    trouser_colour: 14,
    skin_colour: 0,
    head_sprite: 1,
    body_sprite: 2,
    male: true,
};

/// The characters' columns a read selects, from `c`, in [`character`]'s order, but the creation time and the four
/// stored privacy settings, which are the account's (`a`); the bank's after them, then where the account's socials
/// stand on the bus and its waiting delayed ignores (D-socials-every-realm).
pub const COLUMNS: &str = "c.id, a.created_ws, c.last_login_ws, c.last_ip, c.hair_colour, c.top_colour, c.trouser_colour, c.skin_colour, c.head_sprite, c.body_sprite, c.male, a.block_chat, a.block_private, a.block_trade, a.block_duel, c.camera_auto, c.one_mouse, c.sound_off, c.iron_mode, c.iron_restriction, c.iron_hc_death, c.exp_capped, c.cache_key, c.cache_type, c.cache_value, c.quest_id, c.quest_stage, c.kill_npc, c.kill_count, c.eq_slot, c.eq_item, c.eq_amount, c.eq_noted, c.eq_worn, c.inv_item, c.inv_amount, c.inv_noted, c.inv_worn, c.skill_cur, c.skill_max, c.skill_xp, c.quest_points, c.pk_kills, c.pk_deaths, c.npc_kills, c.combat_style, c.fatigue, c.x, c.y, c.save_seq, b.item, b.amount, b.noted, b.worn, a.socials_version, a.delayed_ignores";

/// How many columns [`COLUMNS`] names.
pub const COLUMN_COUNT: usize = 56;

/// The presets of the character `c`, flattened to one element a filled slot, for a lateral join: preset, container
/// (0 inventory, 1 equipment), slot, item, amount, noted, in that order.
pub const PRESETS: &str = "LEFT JOIN LATERAL (SELECT array_agg(f.preset ORDER BY f.preset, f.container, f.slot) ps, array_agg(f.container ORDER BY f.preset, f.container, f.slot) ct, array_agg(f.slot ORDER BY f.preset, f.container, f.slot) sl, array_agg(f.item ORDER BY f.preset, f.container, f.slot) id, array_agg(f.amount ORDER BY f.preset, f.container, f.slot) am, array_agg(f.noted ORDER BY f.preset, f.container, f.slot) nt FROM character_presets p, LATERAL ( SELECT p.preset::int AS preset, 0 AS container, unnest(p.inv_slot) AS slot, unnest(p.inv_item) AS item, unnest(p.inv_amount) AS amount, unnest(p.inv_noted) AS noted UNION ALL SELECT p.preset::int, 1, unnest(p.eq_slot), unnest(p.eq_item), unnest(p.eq_amount), unnest(p.eq_noted)) f WHERE p.character_id = c.id) ps ON true";

/// The account's friends and ignores, in their order, for lateral joins on the account `a`.
pub const SOCIALS: &str = "LEFT JOIN LATERAL (SELECT array_agg(hash ORDER BY ord, hash) h, array_agg(name ORDER BY ord, hash) n, array_agg(former_name ORDER BY ord, hash) f FROM account_friends WHERE account_id = a.id) fr ON true LEFT JOIN LATERAL (SELECT array_agg(hash ORDER BY ord, hash, nth) h, array_agg(former_hash ORDER BY ord, hash, nth) f FROM account_ignores WHERE account_id = a.id) ig ON true";

/// The account's columns a read selects, from the account `a` and its user `u` ([`ACCOUNTS`]), in
/// [`Account::read`]'s order: the password, the ban, the rank and the flags are the user's.
pub const ACCOUNT_COLUMNS: &str = "a.id, a.username, u.password, u.password_salt, u.banned_until_ms, u.rank, a.version, a.former_name, u.mute_until_ms, u.global_mute_until_ms, u.shadow_mute, u.map_hidden";

/// The accounts as `a` with each one's user as `u`, what [`ACCOUNT_COLUMNS`] reads from.
pub const ACCOUNTS: &str = "accounts a JOIN users u ON u.id = a.user_id";

/// How many columns [`ACCOUNT_COLUMNS`] names.
pub const ACCOUNT_COLUMN_COUNT: usize = 12;

/// An account as a read sees it: what a load takes into its character, and the login's data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub username: String,
    pub password: String,
    pub salt: String,
    pub banned: i64,
    pub rank: i32,
    pub version: i64,
    pub former_name: String,
    pub flags: UserFlags,
}

impl Account {
    /// [`ACCOUNT_COLUMNS`] from `at`.
    pub fn read(row: &Row, at: usize) -> Result<Account, SqlError> {
        Ok(Account {
            id: get::long(row, at)?,
            username: get::string(row, at + 1)?,
            password: get::string(row, at + 2)?,
            salt: get::string(row, at + 3)?,
            banned: get::long(row, at + 4)?,
            rank: get::int(row, at + 5)?,
            version: get::long(row, at + 6)?,
            former_name: get::string(row, at + 7)?,
            flags: flags(row, at + 8)?,
        })
    }
}

/// The user `u`'s flags' columns from `at`: `u.mute_until_ms, u.global_mute_until_ms, u.shadow_mute, u.map_hidden`.
pub fn flags(row: &Row, at: usize) -> Result<UserFlags, SqlError> {
    Ok(UserFlags {
        mute_expires: get::opt_long(row, at)?,
        global_mute: get::opt_long(row, at + 1)?,
        shadow_mute: get::opt_bool(row, at + 2)?,
        map_hidden: get::bool(row, at + 3)?,
    })
}

/// A character as one read sees it: its row and the save sequence it was read at.
#[derive(Clone, Debug)]
pub struct Stored {
    pub row: CharacterRow,
    pub seq: i64,
}

fn thrown(message: String) -> Failure {
    Failure::Thrown(StoreError::IllegalState(message))
}

/// The character's columns of a read from `at` ([`COLUMNS`]), with its account's fields and socials: the row a load
/// returns, its group the account's rank and its user's flags with it, and when the account's pending recovery
/// change was asked (`recovery_change_set`, 0 for none).
#[allow(clippy::too_many_arguments)]
pub fn character(
    c: &mut Conn,
    rs: &Row,
    at: usize,
    account: &Account,
    friends: Vec<Friend>,
    ignores: Vec<Ignore>,
    presets_at: usize,
    recovery_change_set: i64,
    keys: &CacheKeys,
) -> Result<Stored, Failure> {
    let id = get::long(rs, at)?;
    let appearance = Appearance {
        hair_colour: get::int(rs, at + 4)?,
        top_colour: get::int(rs, at + 5)?,
        trouser_colour: get::int(rs, at + 6)?,
        skin_colour: get::int(rs, at + 7)?,
        head_sprite: get::int(rs, at + 8)?,
        body_sprite: get::int(rs, at + 9)?,
        male: get::bool(rs, at + 10)?,
    };
    let settings = Settings {
        block_chat: get::int(rs, at + 11)?,
        block_private: get::int(rs, at + 12)?,
        block_trade: get::int(rs, at + 13)?,
        block_duel: get::int(rs, at + 14)?,
        camera_auto: get::bool(rs, at + 15)?,
        one_mouse: get::bool(rs, at + 16)?,
        sound_off: get::bool(rs, at + 17)?,
    };
    let iron_man = match get::opt_int(rs, at + 18)? {
        None => None,
        Some(mode) => Some(IronMan { mode, restriction: get::int(rs, at + 19)?, hc_death: get::int(rs, at + 20)? }),
    };
    let exp_caps = get::longs_or_null(rs, at + 21)?;
    let mut cache = cache(c, rs, at + 22, keys)?;
    let socials_version = get::long(rs, at + 54)?;
    // The waiting delayed ignores are the account's once a save has stored its socials where the bus orders them, a
    // deliberate deviation (design §2, D-socials-every-realm).
    if socials_version > 0 {
        let key = JavaKey(DELAYED_IGNORES_KEPT.to_string());
        match get::string(rs, at + 55)? {
            kept if kept.is_empty() => cache.remove(&key),
            kept => cache.insert(key, CacheValue::Str(kept)),
        };
    }
    // Quests in the order they were saved and kill counts in the order first put, which a login puts them back in.
    let quests = pairs(&get::ints(rs, at + 25)?, &get::ints(rs, at + 26)?);
    let kills = pairs(&get::ints(rs, at + 27)?, &get::ints(rs, at + 28)?);
    let es = get::ints(rs, at + 29)?;
    let ei = get::ints(rs, at + 30)?;
    let ea = get::ints(rs, at + 31)?;
    let en = get::bools(rs, at + 32)?;
    let ew = get::bools_or_null(rs, at + 33)?;
    let mut equipment = Vec::with_capacity(es.len());
    for k in 0..es.len() {
        equipment.push(Slot {
            slot: es[k],
            id: ei[k],
            amount: ea[k],
            noted: en[k],
            wielded: ew.as_ref().is_none_or(|w| w[k]),
        });
    }
    let inventory =
        slots(&get::ints(rs, at + 34)?, &get::ints(rs, at + 35)?, &get::bools(rs, at + 36)?, &get::bools(rs, at + 37)?);
    let level = get::ints(rs, at + 38)?;
    let max_level = get::ints(rs, at + 39)?;
    let xp = get::longs(rs, at + 40)?;
    let counts = Counts {
        pk_kills: get::int(rs, at + 42)?,
        pk_deaths: get::int(rs, at + 43)?,
        npc_kills: get::int(rs, at + 44)?,
    };
    let seq = get::long(rs, at + 49)?;
    let bi = get::ints(rs, at + 50)?;
    let bw = get::bools_or_null(rs, at + 53)?.unwrap_or_else(|| vec![false; bi.len()]);
    let bank = slots(&bi, &get::ints(rs, at + 51)?, &get::bools(rs, at + 52)?, &bw);
    let presets = presets(rs, presets_at)?;
    let row = CharacterRow {
        id,
        username: account.username.clone(),
        password: account.password.clone(),
        group_id: account.rank,
        x: get::int(rs, at + 47)?,
        y: get::int(rs, at + 48)?,
        created_at: get::long(rs, at + 1)?,
        last_login: get::long(rs, at + 2)?,
        last_ip: get::string(rs, at + 3)?,
        fatigue: get::int(rs, at + 46)?,
        combat_style: get::int(rs, at + 45)?,
        quest_points: get::int(rs, at + 41)?,
        level,
        max_level,
        xp,
        inventory,
        equipment,
        bank,
        cache,
        quests,
        kills,
        appearance,
        counts,
        settings,
        iron_man,
        friends,
        ignores,
        presets: Some(presets),
        exp_caps,
        account_version: account.version,
        account_banned: account.banned,
        user_flags: account.flags,
        recovery_change_set,
        socials: SocialsAt::At(socials_version),
    };
    Ok(Stored { row, seq })
}

/// The account's friends from a read's [`SOCIALS`] columns at `at`.
pub fn friends(rs: &Row, at: usize) -> Result<Vec<Friend>, SqlError> {
    let h = get::longs(rs, at)?;
    let n = get::strings(rs, at + 1)?;
    let f = get::strings(rs, at + 2)?;
    Ok((0..h.len())
        .map(|k| Friend { hash: h[k], name: n[k].clone().unwrap_or_default(), former_name: f[k].clone() })
        .collect())
}

/// The account's ignores from a read's [`SOCIALS`] columns at `at`.
pub fn ignores(rs: &Row, at: usize) -> Result<Vec<Ignore>, SqlError> {
    let h = get::longs(rs, at)?;
    let f = get::longs(rs, at + 1)?;
    Ok((0..h.len()).map(|k| Ignore { hash: h[k], former_hash: f[k] }).collect())
}

/// A cache's three arrays from `at`, by key; empty for null arrays.
pub fn cache(c: &mut Conn, rs: &Row, at: usize, keys: &CacheKeys) -> Result<CacheMap, Failure> {
    let mut cache = CacheMap::new();
    let k = get::shorts(rs, at)?;
    let t = get::ints(rs, at + 1)?;
    let v = get::strings(rs, at + 2)?;
    for i in 0..k.len() {
        let text = v[i].clone().unwrap_or_else(|| "null".to_string());
        let value = cache_value(t[i], &text)
            .ok_or_else(|| thrown(format!("java.lang.NumberFormatException: For input string: \"{text}\"")))?;
        cache.insert(JavaKey(keys.name(c, k[i])?), value);
    }
    Ok(cache)
}

/// Each bank preset by its slot, at least [`BANK_PRESETS`], from [`PRESETS`]' columns at `at`.
fn presets(rs: &Row, at: usize) -> Result<Vec<Preset>, SqlError> {
    let preset = get::ints(rs, at)?;
    let container = get::ints(rs, at + 1)?;
    let slot = get::ints(rs, at + 2)?;
    let item = get::ints(rs, at + 3)?;
    let amount = get::ints(rs, at + 4)?;
    let noted = get::bools(rs, at + 5)?;
    let mut by_preset: Vec<Preset> = Vec::new();
    for k in 0..preset.len() {
        while by_preset.len() <= preset[k] as usize {
            by_preset.push(Preset::default());
        }
        let s = Slot { slot: slot[k], id: item[k], amount: amount[k], noted: noted[k], wielded: false };
        let p = &mut by_preset[preset[k] as usize];
        if container[k] == 0 { p.inventory.push(s) } else { p.equipment.push(s) }
    }
    while by_preset.len() < BANK_PRESETS {
        by_preset.push(Preset::default());
    }
    Ok(by_preset)
}

/// A container's slots from its columns, each at its place; a place holding [`EMPTY`] is no slot.
fn slots(item: &[i32], amount: &[i32], noted: &[bool], worn: &[bool]) -> Vec<Slot> {
    (0..item.len())
        .filter(|&k| item[k] != EMPTY)
        .map(|k| Slot { slot: k as i32, id: item[k], amount: amount[k], noted: noted[k], wielded: worn[k] })
        .collect()
}

/// The item of an inventory or bank place no slot holds. A character's rows keep each slot's number, so an item
/// taken out of a character offline leaves its place empty, as upstream's rows do: its removals delete the one row
/// and leave the others' slots (MySqlGameDatabase.java:2117-2128, :2184-2195). The next save writes them packed.
pub const EMPTY: i32 = -1;

/// The places a container's columns need for `slots`, each at its own number, which must rise.
fn places(slots: &[Slot]) -> Result<usize, StoreError> {
    let mut last = -1;
    for s in slots {
        if s.slot <= last {
            return Err(StoreError::IllegalState(format!("slot {} after slot {last}", s.slot)));
        }
        last = s.slot;
    }
    Ok((last + 1) as usize)
}

// ---- a character made ----

/// Inserts the character `row` of the account in the realm, its bank row with it, and returns its id. The
/// account's friends and ignores are the account's, written apart ([`Batch::socials`]).
pub fn insert(
    c: &mut Conn,
    account: i64,
    realm: i16,
    row: &CharacterRow,
    holder: i64,
    keys: &CacheKeys,
) -> Result<i64, Failure> {
    let cache = character_cache(&row.cache);
    keys.add(cache.keys().map(|k| k.0.as_str()))?;
    let a = &row.appearance;
    let s = &row.settings;
    let m = row.iron_man;
    let mut p = vec![
        P::Long(account),
        P::Short(realm),
        P::Long(holder),
        P::Long(row.last_login),
        P::str(&row.last_ip),
        P::Int(a.hair_colour),
        P::Int(a.top_colour),
        P::Int(a.trouser_colour),
        P::Int(a.skin_colour),
        P::Int(a.head_sprite),
        P::Int(a.body_sprite),
        P::Bool(a.male),
        P::Int(s.block_chat),
        P::Int(s.block_private),
        P::Int(s.block_trade),
        P::Int(s.block_duel),
        P::Bool(s.camera_auto),
        P::Bool(s.one_mouse),
        P::Bool(s.sound_off),
        P::int_or_null(m.map(|m| m.mode)),
        P::int_or_null(m.map(|m| m.restriction)),
        P::int_or_null(m.map(|m| m.hc_death)),
        longs_or_null(exp_caps(row.exp_caps.as_deref())),
    ];
    Encoded::of(row, &cache, keys)?.bind_arrays(&mut p);
    p.extend([
        P::Int(row.quest_points),
        P::Int(row.counts.pk_kills),
        P::Int(row.counts.pk_deaths),
        P::Int(row.counts.npc_kills),
        P::Int(row.combat_style),
        P::Int(row.fatigue),
        P::Int(row.x),
        P::Int(row.y),
    ]);
    let sql = format!(
        "INSERT INTO characters (account_id, realm, holder, last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male, block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse, sound_off, iron_mode, iron_restriction, iron_hc_death, exp_capped, cache_key, cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted, eq_worn, inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths, npc_kills, combat_style, fatigue, x, y) VALUES ({}?) RETURNING id",
        "?, ".repeat(49)
    );
    let id = get::long(&c.query(&sql, &p)?[0], 1)?;
    let mut bank = vec![P::Long(id)];
    bind_bank(&mut bank, &row.bank)?;
    c.update("INSERT INTO character_banks (character_id, item, amount, noted, worn) VALUES (?, ?, ?, ?, ?)", &bank)?;
    // The four stored privacy settings are the account's: its first character's are its, a character made in another
    // realm takes them. A deliberate deviation (design §2, D-socials-every-realm).
    c.update(
        "UPDATE accounts SET block_chat = ?, block_private = ?, block_trade = ?, block_duel = ? WHERE id = ? AND NOT EXISTS (SELECT 1 FROM characters WHERE account_id = ? AND id <> ?)",
        &[
            P::Int(s.block_chat),
            P::Int(s.block_private),
            P::Int(s.block_trade),
            P::Int(s.block_duel),
            P::Long(account),
            P::Long(account),
            P::Long(id),
        ],
    )?;
    if let Some(presets) = &row.presets {
        let mut b = Batch::new(keys);
        b.presets(id, None, presets);
        b.flush_dependents(c, &HashSet::new())?;
    }
    Ok(id)
}

fn longs_or_null(v: Option<&[i64]>) -> P {
    v.map_or(P::NullArray, |v| P::Longs(v.to_vec()))
}

/// The stamps of `caps` as a column holds them: none when no skill has one.
fn exp_caps(caps: Option<&[i64]>) -> Option<&[i64]> {
    caps.filter(|caps| caps.iter().any(|&cap| cap != 0))
}

/// `cache` without a key named as a user flag ([`Flag::NAMES`]), which the user's row holds for every realm and
/// only an account change writes, where upstream's save writes the mutes with the player's cache
/// (PlayerService.java:431-441): a deliberate deviation (design §2, D-account-state).
pub fn character_cache(cache: &CacheMap) -> CacheMap {
    cache.iter().filter(|(k, _)| !Flag::NAMES.contains(&k.0.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// The bank's four columns: worn null where no slot is.
fn bind_bank(p: &mut Vec<P>, bank: &[Slot]) -> Result<(), StoreError> {
    let places = places(bank)?;
    let mut item = vec![EMPTY; places];
    let mut amount = vec![0; places];
    let mut noted = vec![false; places];
    let mut worn = vec![false; places];
    let mut any_worn = false;
    for s in bank {
        let k = s.slot as usize;
        item[k] = s.id;
        amount[k] = s.amount;
        noted[k] = s.noted;
        worn[k] = s.wielded;
        any_worn |= s.wielded;
    }
    p.extend([P::Ints(item), P::Ints(amount), P::Bools(noted), if any_worn { P::Bools(worn) } else { P::NullArray }]);
    Ok(())
}

/// A character's arrays as the columns hold them, in the characters table's order from `cache_key`.
struct Encoded {
    cache_key: Vec<i16>,
    cache_type: Vec<i16>,
    cache_value: Vec<String>,
    quest_id: Vec<i32>,
    quest_stage: Vec<i32>,
    kill_npc: Vec<i32>,
    kill_count: Vec<i32>,
    eq_slot: Vec<i32>,
    eq_item: Vec<i32>,
    eq_amount: Vec<i32>,
    eq_noted: Vec<bool>,
    eq_worn: Option<Vec<bool>>,
    inv_item: Vec<i32>,
    inv_amount: Vec<i32>,
    inv_noted: Vec<bool>,
    inv_worn: Vec<bool>,
    skill_cur: Vec<i32>,
    skill_max: Vec<i32>,
    skill_xp: Vec<i64>,
}

impl Encoded {
    fn of(r: &CharacterRow, cache: &CacheMap, keys: &CacheKeys) -> Result<Encoded, StoreError> {
        let mut cache_key = Vec::with_capacity(cache.len());
        let mut cache_types = Vec::with_capacity(cache.len());
        let mut cache_value = Vec::with_capacity(cache.len());
        for (k, v) in cache {
            cache_key.push(keys.id(&k.0)?);
            cache_types.push(cache_type(v) as i16);
            cache_value.push(cache_text(v));
        }
        let eq = &r.equipment;
        let all_worn = eq.iter().all(|s| s.wielded);
        let places = places(&r.inventory)?;
        let mut inv_item = vec![EMPTY; places];
        let mut inv_amount = vec![0; places];
        let mut inv_noted = vec![false; places];
        let mut inv_worn = vec![false; places];
        for s in &r.inventory {
            let k = s.slot as usize;
            inv_item[k] = s.id;
            inv_amount[k] = s.amount;
            inv_noted[k] = s.noted;
            inv_worn[k] = s.wielded;
        }
        Ok(Encoded {
            cache_key,
            cache_type: cache_types,
            cache_value,
            quest_id: r.quests.iter().map(|e| e.0).collect(),
            quest_stage: r.quests.iter().map(|e| e.1).collect(),
            kill_npc: r.kills.iter().map(|e| e.0).collect(),
            kill_count: r.kills.iter().map(|e| e.1).collect(),
            eq_slot: eq.iter().map(|s| s.slot).collect(),
            eq_item: eq.iter().map(|s| s.id).collect(),
            eq_amount: eq.iter().map(|s| s.amount).collect(),
            eq_noted: eq.iter().map(|s| s.noted).collect(),
            eq_worn: if all_worn { None } else { Some(eq.iter().map(|s| s.wielded).collect()) },
            inv_item,
            inv_amount,
            inv_noted,
            inv_worn,
            skill_cur: r.level.clone(),
            skill_max: r.max_level.clone(),
            skill_xp: r.xp.clone(),
        })
    }

    /// Every array from `cache_key` to `skill_xp`, bound in order.
    fn bind_arrays(self, p: &mut Vec<P>) {
        p.extend([
            P::Shorts(self.cache_key),
            P::Shorts(self.cache_type),
            P::Texts(self.cache_value),
            P::Ints(self.quest_id),
            P::Ints(self.quest_stage),
            P::Ints(self.kill_npc),
            P::Ints(self.kill_count),
            P::Ints(self.eq_slot),
            P::Ints(self.eq_item),
            P::Ints(self.eq_amount),
            P::Bools(self.eq_noted),
            self.eq_worn.map_or(P::NullArray, P::Bools),
            P::Ints(self.inv_item),
            P::Ints(self.inv_amount),
            P::Bools(self.inv_noted),
            P::Bools(self.inv_worn),
            P::Ints(self.skill_cur),
            P::Ints(self.skill_max),
            P::Longs(self.skill_xp),
        ]);
    }
}

// ---- a save: only what differs from the image ----

/// A kind of dependent row: each row's parameters, and the character it is of, so a character whose update wrote
/// nothing has none written.
#[derive(Default)]
struct Kind {
    rows: Vec<Vec<P>>,
    of: Vec<i64>,
}

impl Kind {
    fn add(&mut self, of: i64, row: Vec<P>) {
        self.rows.push(row);
        self.of.push(of);
    }

    fn kept(&self, skip: &HashSet<i64>) -> Vec<Vec<P>> {
        self.rows.iter().zip(&self.of).filter(|(_, of)| !skip.contains(of)).map(|(r, _)| r.clone()).collect()
    }
}

/// The writes of any number of characters' saves, gathered: the characters' updates in one batch, then each kind
/// of dependent row in one batch. Each character's update writes where its holder and save sequence are the
/// image's (docs/schema.md §2.3); its dependents are written only once that update has.
pub struct Batch<'a> {
    keys: &'a CacheKeys,
    characters: Vec<Vec<P>>,
    character_ids: Vec<i64>,
    banks: Kind,
    presets: Kind,
    presets_gone: Kind,
    presets_all_gone: Kind,
    friends: Kind,
    friends_new: Kind,
    friends_gone: Kind,
    ignores_gone: Kind,
    ignores_kept: Kind,
    ignores_placed: Kind,
    privacy: Kind,
    ordered: Vec<Ordered>,
}

/// A save's socials where the bus orders them: written whole over the account's stored ones of an earlier place.
struct Ordered {
    of: i64,
    account: i64,
    at: i64,
    privacy: [i32; 4],
    delayed: String,
    friends: Vec<Friend>,
    ignores: Vec<Ignore>,
}

fn same_cache(a: &CacheMap, b: &CacheMap) -> bool {
    a.len() == b.len()
        && b.iter().all(|(k, v)| {
            a.get(k).is_some_and(|was| cache_type(was) == cache_type(v) && cache_text(was) == cache_text(v))
        })
}

fn preset_slots(p: &mut Vec<P>, slots: &[Slot]) {
    p.extend([
        P::Ints(slots.iter().map(|s| s.slot).collect()),
        P::Ints(slots.iter().map(|s| s.id).collect()),
        P::Ints(slots.iter().map(|s| s.amount).collect()),
        P::Bools(slots.iter().map(|s| s.noted).collect()),
    ]);
}

/// Which of the list's entries of its hash each entry is, from 0.
fn nths(list: &[Ignore]) -> Vec<i32> {
    let mut seen: HashMap<i64, i32> = HashMap::new();
    list.iter()
        .map(|g| {
            let n = seen.entry(g.hash).or_insert(0);
            *n += 1;
            *n - 1
        })
        .collect()
}

/// A group of arrays of a character's update: its changed flag before each column's value, a null where unchanged.
fn group(p: &mut Vec<P>, changed: bool, columns: Vec<P>) {
    for column in columns {
        p.push(P::Bool(changed));
        p.push(if changed { column } else { P::NullArray });
    }
}

impl<'a> Batch<'a> {
    pub fn new(keys: &'a CacheKeys) -> Batch<'a> {
        Batch {
            keys,
            characters: Vec::new(),
            character_ids: Vec::new(),
            banks: Kind::default(),
            presets: Kind::default(),
            presets_gone: Kind::default(),
            presets_all_gone: Kind::default(),
            friends: Kind::default(),
            friends_new: Kind::default(),
            friends_gone: Kind::default(),
            ignores_gone: Kind::default(),
            ignores_kept: Kind::default(),
            ignores_placed: Kind::default(),
            privacy: Kind::default(),
            ordered: Vec::new(),
        }
    }

    /// The cache keys `next`'s rows name, which must be in the dictionary before the rows are written.
    pub fn keys_of(next: &CharacterRow) -> Vec<String> {
        character_cache(&next.cache).into_keys().map(|k| k.0).collect()
    }

    /// The save of the character `next.id` of `account`, against `before` as stored at save sequence `seq` under
    /// the holder `epoch`; with `release` its holder set to 0.
    pub fn add(
        &mut self,
        account: i64,
        epoch: i64,
        seq: i64,
        release: bool,
        before: &CharacterRow,
        next: &CharacterRow,
    ) -> Result<(), StoreError> {
        let id = next.id;
        let cache_before = character_cache(&before.cache);
        let cache_next = character_cache(&next.cache);
        let e = Encoded::of(next, &cache_next, self.keys)?;
        let cache = !same_cache(&cache_before, &cache_next);
        let quests = before.quests != next.quests;
        let kills = before.kills != next.kills;
        let equipment = before.equipment != next.equipment;
        let inventory = before.inventory != next.inventory;
        let skills = before.level != next.level || before.max_level != next.max_level || before.xp != next.xp;
        let caps = next.exp_caps.is_some() && before.exp_caps != next.exp_caps;
        let a = &next.appearance;
        let s = &next.settings;
        let m = next.iron_man;
        let mut p = vec![
            P::Bool(release),
            P::Long(next.last_login),
            P::str(&next.last_ip),
            P::Int(a.hair_colour),
            P::Int(a.top_colour),
            P::Int(a.trouser_colour),
            P::Int(a.skin_colour),
            P::Int(a.head_sprite),
            P::Int(a.body_sprite),
            P::Bool(a.male),
            P::Int(s.block_chat),
            P::Int(s.block_private),
            P::Int(s.block_trade),
            P::Int(s.block_duel),
            P::Bool(s.camera_auto),
            P::Bool(s.one_mouse),
            P::Bool(s.sound_off),
            P::int_or_null(m.map(|m| m.mode)),
            P::int_or_null(m.map(|m| m.restriction)),
            P::int_or_null(m.map(|m| m.hc_death)),
            P::Bool(caps),
            if caps { longs_or_null(exp_caps(next.exp_caps.as_deref())) } else { P::NullArray },
        ];
        group(&mut p, cache, vec![P::Shorts(e.cache_key), P::Shorts(e.cache_type), P::Texts(e.cache_value)]);
        group(&mut p, quests, vec![P::Ints(e.quest_id), P::Ints(e.quest_stage)]);
        group(&mut p, kills, vec![P::Ints(e.kill_npc), P::Ints(e.kill_count)]);
        group(
            &mut p,
            equipment,
            vec![
                P::Ints(e.eq_slot),
                P::Ints(e.eq_item),
                P::Ints(e.eq_amount),
                P::Bools(e.eq_noted),
                e.eq_worn.map_or(P::NullArray, P::Bools),
            ],
        );
        group(
            &mut p,
            inventory,
            vec![P::Ints(e.inv_item), P::Ints(e.inv_amount), P::Bools(e.inv_noted), P::Bools(e.inv_worn)],
        );
        group(&mut p, skills, vec![P::Ints(e.skill_cur), P::Ints(e.skill_max), P::Longs(e.skill_xp)]);
        p.extend([
            P::Int(next.quest_points),
            P::Int(next.counts.pk_kills),
            P::Int(next.counts.pk_deaths),
            P::Int(next.counts.npc_kills),
            P::Int(next.combat_style),
            P::Int(next.fatigue),
            P::Int(next.x),
            P::Int(next.y),
            P::Long(id),
            P::Long(epoch),
            P::Long(seq),
        ]);
        self.characters.push(p);
        self.character_ids.push(id);
        if before.bank != next.bank {
            let mut bank = Vec::new();
            bind_bank(&mut bank, &next.bank)?;
            bank.push(P::Long(id));
            self.banks.add(id, bank);
        }
        if let Some(presets) = &next.presets {
            self.presets(id, before.presets.as_deref(), presets);
        }
        match next.socials {
            SocialsAt::Kept => return Ok(()),
            SocialsAt::At(at) => {
                let delayed = match next.cache.get(&JavaKey(DELAYED_IGNORES_KEPT.to_string())) {
                    Some(CacheValue::Str(kept)) => kept.clone(),
                    _ => String::new(),
                };
                self.ordered.push(Ordered {
                    of: id,
                    account,
                    at,
                    privacy: [s.block_chat, s.block_private, s.block_trade, s.block_duel],
                    delayed,
                    friends: next.friends.clone(),
                    ignores: next.ignores.clone(),
                });
                return Ok(());
            }
            SocialsAt::Unordered => {}
        }
        self.socials(id, account, &before.friends, &next.friends, &before.ignores, &next.ignores);
        let was = &before.settings;
        if s.block_chat != was.block_chat
            || s.block_private != was.block_private
            || s.block_trade != was.block_trade
            || s.block_duel != was.block_duel
        {
            self.privacy.add(
                id,
                vec![
                    P::Int(s.block_chat),
                    P::Int(s.block_private),
                    P::Int(s.block_trade),
                    P::Int(s.block_duel),
                    P::Long(account),
                ],
            );
        }
        Ok(())
    }

    /// Each preset that differs from `before`'s, written whole or deleted when empty; every one when unknown.
    pub fn presets(&mut self, id: i64, before: Option<&[Preset]>, next: &[Preset]) {
        if before.is_none() {
            self.presets_all_gone.add(id, vec![P::Long(id)]);
        }
        let empty = Preset::default();
        for (k, n) in next.iter().enumerate() {
            let b = before.and_then(|b| b.get(k)).unwrap_or(&empty);
            if before.is_some() && n == b {
                continue;
            }
            if n.inventory.is_empty() && n.equipment.is_empty() {
                if before.is_some() {
                    self.presets_gone.add(id, vec![P::Long(id), P::Short(k as i16)]);
                }
                continue;
            }
            let mut p = vec![P::Long(id), P::Short(k as i16)];
            preset_slots(&mut p, &n.inventory);
            preset_slots(&mut p, &n.equipment);
            self.presets.add(id, p);
        }
        if let Some(before) = before {
            for k in next.len()..before.len() {
                self.presets_gone.add(id, vec![P::Long(id), P::Short(k as i16)]);
            }
        }
    }

    /// The friend and ignore entries that differ by position or content: a friend, keyed by the other's hash, new
    /// to the list is inserted, one gone deleted, one kept but moved or changed updated where it still stands, so
    /// an entry a rename elsewhere moved to another hash is not put back; the ignores as [`Batch::ignore_entries`]
    /// writes them.
    pub fn socials(
        &mut self,
        id: i64,
        account: i64,
        before_friends: &[Friend],
        next_friends: &[Friend],
        before_ignores: &[Ignore],
        next_ignores: &[Ignore],
    ) {
        // The friends before, by hash, in their order: the first of a hash stands for it.
        let mut was: Vec<(i64, usize, &Friend)> = Vec::new();
        for (k, f) in before_friends.iter().enumerate() {
            if !was.iter().any(|w| w.0 == f.hash) {
                was.push((f.hash, k, f));
            }
        }
        let mut seen: HashSet<i64> = HashSet::new();
        let mut ord = 0usize;
        for f in next_friends {
            if !seen.insert(f.hash) {
                continue;
            }
            let former = f.former_name.clone().unwrap_or_default();
            match was.iter().position(|w| w.0 == f.hash) {
                None => self.friends_new.add(
                    id,
                    vec![P::Long(account), P::Long(f.hash), P::Int(ord as i32), P::str(&f.name), P::str(&former)],
                ),
                Some(at) => {
                    let (_, place, friend) = was.remove(at);
                    if place != ord || f != friend {
                        self.friends.add(
                            id,
                            vec![
                                P::Int(ord as i32),
                                P::str(&f.name),
                                P::str(&former),
                                P::Long(account),
                                P::Long(f.hash),
                            ],
                        );
                    }
                }
            }
            ord += 1;
        }
        for (hash, _, _) in was {
            self.friends_gone.add(id, vec![P::Long(account), P::Long(hash)]);
        }
        self.ignore_entries(id, account, before_ignores, next_ignores);
    }

    /// The ignore entries that differ, each keyed by the other's hash and which of the list's entries of that hash
    /// it is. The entries the list kept, matched in order, are not written but for a key or former hash that
    /// changed, so an entry a rename elsewhere moved to another hash keeps its place and is never put back. An
    /// entry gone is deleted. An entry added goes after every other; one whose key is already stored is the entry a
    /// rename moved under its hash, which a lister following the rename has moved to its list's end
    /// (UsernameChange.java:64-70), and is moved there rather than added twice. A kept entry after an added one,
    /// which no change to a player's list makes, goes after it in turn, so the stored order is the list's.
    pub fn ignore_entries(&mut self, id: i64, account: i64, before: &[Ignore], next: &[Ignore]) {
        if before == next {
            return;
        }
        let before_nth = nths(before);
        let next_nth = nths(next);
        let mut kept_from: Vec<Option<usize>> = vec![None; next.len()];
        let mut kept = vec![false; before.len()];
        let mut from = 0;
        for j in 0..next.len() {
            for i in from..before.len() {
                if before[i].hash == next[j].hash {
                    kept_from[j] = Some(i);
                    kept[i] = true;
                    from = i + 1;
                    break;
                }
            }
        }
        for i in 0..before.len() {
            if !kept[i] {
                self.ignores_gone
                    .add(id, vec![P::Long(account), P::Long(before[i].hash), P::Short(before_nth[i] as i16)]);
            }
        }
        // A kept entry is never written back from memory, so a list that names a renamed player twice loads the new name twice: a deliberate deviation (design §2, D-ignores-by-entry).
        // A kept entry's nth only falls, and they are written in the list's order, so each one's new key is free.
        for j in 0..next.len() {
            let g = next[j];
            if let Some(i) = kept_from[j]
                && (before_nth[i] != next_nth[j] || g.former_hash != before[i].former_hash)
            {
                self.ignores_kept.add(
                    id,
                    vec![
                        P::Short(next_nth[j] as i16),
                        P::Long(g.former_hash),
                        P::Long(account),
                        P::Long(g.hash),
                        P::Short(before_nth[i] as i16),
                    ],
                );
            }
        }
        let mut placing = false;
        for j in 0..next.len() {
            let g = next[j];
            let added = kept_from[j].is_none();
            placing |= added;
            if placing {
                let nth = next_nth[j] as i16;
                self.ignores_placed.add(
                    id,
                    vec![
                        P::Long(account),
                        P::Long(g.former_hash),
                        P::Long(account),
                        P::Long(g.hash),
                        P::Short(nth),
                        P::Long(account),
                        P::Long(g.hash),
                        P::Short(nth),
                        P::Long(g.former_hash),
                        P::Bool(added),
                    ],
                );
            }
        }
    }

    /// Whether any character's update was added.
    pub fn any(&self) -> bool {
        !self.characters.is_empty()
    }

    /// The characters' updates, in one batch: each character's id whose update wrote nothing, its holder or its
    /// save sequence not the image's.
    pub fn flush_characters(&self, c: &mut Conn) -> Result<HashSet<i64>, SqlError> {
        let mut missed = HashSet::new();
        if self.characters.is_empty() {
            return Ok(missed);
        }
        let counts = c.batch(
            "UPDATE characters SET holder = CASE WHEN ? THEN 0 ELSE holder END, last_login_ws = ?, last_ip = ?, hair_colour = ?, top_colour = ?, trouser_colour = ?, skin_colour = ?, head_sprite = ?, body_sprite = ?, male = ?, block_chat = ?, block_private = ?, block_trade = ?, block_duel = ?, camera_auto = ?, one_mouse = ?, sound_off = ?, iron_mode = coalesce(?, iron_mode), iron_restriction = coalesce(?, iron_restriction), iron_hc_death = coalesce(?, iron_hc_death), exp_capped = CASE WHEN ? THEN ?::bigint[] ELSE exp_capped END, cache_key = CASE WHEN ? THEN ?::smallint[] ELSE cache_key END, cache_type = CASE WHEN ? THEN ?::smallint[] ELSE cache_type END, cache_value = CASE WHEN ? THEN ?::text[] ELSE cache_value END, quest_id = CASE WHEN ? THEN ?::integer[] ELSE quest_id END, quest_stage = CASE WHEN ? THEN ?::integer[] ELSE quest_stage END, kill_npc = CASE WHEN ? THEN ?::integer[] ELSE kill_npc END, kill_count = CASE WHEN ? THEN ?::integer[] ELSE kill_count END, eq_slot = CASE WHEN ? THEN ?::integer[] ELSE eq_slot END, eq_item = CASE WHEN ? THEN ?::integer[] ELSE eq_item END, eq_amount = CASE WHEN ? THEN ?::integer[] ELSE eq_amount END, eq_noted = CASE WHEN ? THEN ?::boolean[] ELSE eq_noted END, eq_worn = CASE WHEN ? THEN ?::boolean[] ELSE eq_worn END, inv_item = CASE WHEN ? THEN ?::integer[] ELSE inv_item END, inv_amount = CASE WHEN ? THEN ?::integer[] ELSE inv_amount END, inv_noted = CASE WHEN ? THEN ?::boolean[] ELSE inv_noted END, inv_worn = CASE WHEN ? THEN ?::boolean[] ELSE inv_worn END, skill_cur = CASE WHEN ? THEN ?::integer[] ELSE skill_cur END, skill_max = CASE WHEN ? THEN ?::integer[] ELSE skill_max END, skill_xp = CASE WHEN ? THEN ?::bigint[] ELSE skill_xp END, quest_points = ?, pk_kills = ?, pk_deaths = ?, npc_kills = ?, combat_style = ?, fatigue = ?, x = ?, y = ?, save_seq = save_seq + 1, saved_at = now() WHERE id = ? AND holder = ? AND save_seq = ?",
            &self.characters,
        )?;
        for (n, count) in counts.iter().enumerate() {
            if *count == 0 {
                missed.insert(self.character_ids[n]);
            }
        }
        Ok(missed)
    }

    /// Every dependent row of the characters not in `skip`, each kind in one batch.
    pub fn flush_dependents(&self, c: &mut Conn, skip: &HashSet<i64>) -> Result<(), SqlError> {
        run(
            c,
            "UPDATE character_banks SET item = ?, amount = ?, noted = ?, worn = ? WHERE character_id = ?",
            &self.banks,
            skip,
        )?;
        run(c, "DELETE FROM character_presets WHERE character_id = ?", &self.presets_all_gone, skip)?;
        run(c, "DELETE FROM character_presets WHERE character_id = ? AND preset = ?", &self.presets_gone, skip)?;
        // An INSERT … VALUES: the driver's batch of it is rewritten into multi-row inserts.
        c.insert_batch(
            "INSERT INTO character_presets (character_id, preset, inv_slot, inv_item, inv_amount, inv_noted, eq_slot, eq_item, eq_amount, eq_noted) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (character_id, preset) DO UPDATE SET inv_slot = EXCLUDED.inv_slot, inv_item = EXCLUDED.inv_item, inv_amount = EXCLUDED.inv_amount, inv_noted = EXCLUDED.inv_noted, eq_slot = EXCLUDED.eq_slot, eq_item = EXCLUDED.eq_item, eq_amount = EXCLUDED.eq_amount, eq_noted = EXCLUDED.eq_noted",
            &self.presets.kept(skip),
        )?;
        // The four stored privacy settings are the account's, a deliberate deviation (design §2, D-socials-every-realm).
        run(
            c,
            "UPDATE accounts SET block_chat = ?, block_private = ?, block_trade = ?, block_duel = ? WHERE id = ?",
            &self.privacy,
            skip,
        )?;
        self.flush_ordered(c, skip)?;
        run(c, "DELETE FROM account_friends WHERE account_id = ? AND hash = ?", &self.friends_gone, skip)?;
        run(
            c,
            "UPDATE account_friends SET ord = ?, name = ?, former_name = ? WHERE account_id = ? AND hash = ?",
            &self.friends,
            skip,
        )?;
        // An INSERT … VALUES: rewritten likewise.
        c.insert_batch(
            "INSERT INTO account_friends (account_id, hash, ord, name, former_name) VALUES (?, ?, ?, ?, ?) ON CONFLICT (account_id, hash) DO UPDATE SET ord = EXCLUDED.ord, name = EXCLUDED.name, former_name = EXCLUDED.former_name",
            &self.friends_new.kept(skip),
        )?;
        run(c, "DELETE FROM account_ignores WHERE account_id = ? AND hash = ? AND nth = ?", &self.ignores_gone, skip)?;
        run(
            c,
            "UPDATE account_ignores SET nth = ?, former_hash = ? WHERE account_id = ? AND hash = ? AND nth = ?",
            &self.ignores_kept,
            skip,
        )?;
        // An entry a statement, in the list's order, each after every entry stored before it: the stored entry of its
        // key moved there, else, for an entry added, inserted there.
        run(
            c,
            "WITH e AS (SELECT coalesce(max(ord) + 1, 0) o FROM account_ignores WHERE account_id = ?), m AS (UPDATE account_ignores SET ord = (SELECT o FROM e), former_hash = ? WHERE account_id = ? AND hash = ? AND nth = ? RETURNING 1) INSERT INTO account_ignores (account_id, hash, nth, ord, former_hash) SELECT ?, ?, ?, o, ? FROM e WHERE ? AND NOT EXISTS (SELECT 1 FROM m)",
            &self.ignores_placed,
            skip,
        )
    }
}

impl Batch<'_> {
    /// Each account's socials where the bus orders them, written whole where the stored ones are of an earlier place
    /// on the bus, and none where they are of the same or a later one, which hold every change these do:
    /// a deliberate deviation (design §2, D-socials-every-realm). The accounts are locked in the order of their ids, so
    /// two batches of saves never wait on each other's.
    fn flush_ordered(&self, c: &mut Conn, skip: &HashSet<i64>) -> Result<(), SqlError> {
        let mut ordered: Vec<&Ordered> = self.ordered.iter().filter(|o| !skip.contains(&o.of)).collect();
        if ordered.is_empty() {
            return Ok(());
        }
        // One write an account, its latest: two would both pass the version test and insert its lists twice.
        ordered.sort_by_key(|o| (o.account, std::cmp::Reverse(o.at)));
        ordered.dedup_by_key(|o| o.account);
        let rows: Vec<Vec<P>> = ordered
            .iter()
            .map(|o| {
                vec![
                    P::Long(o.at),
                    P::Int(o.privacy[0]),
                    P::Int(o.privacy[1]),
                    P::Int(o.privacy[2]),
                    P::Int(o.privacy[3]),
                    P::str(&o.delayed),
                    P::Long(o.account),
                    P::Long(o.at),
                ]
            })
            .collect();
        let counts = c.batch(
            "UPDATE accounts SET socials_version = ?, block_chat = ?, block_private = ?, block_trade = ?, block_duel = ?, delayed_ignores = ? WHERE id = ? AND socials_version < ?",
            &rows,
        )?;
        let won: Vec<&Ordered> = ordered.into_iter().zip(counts).filter(|(_, n)| *n > 0).map(|(o, _)| o).collect();
        if won.is_empty() {
            return Ok(());
        }
        let accounts: Vec<Vec<P>> = won.iter().map(|o| vec![P::Long(o.account)]).collect();
        c.batch("DELETE FROM account_friends WHERE account_id = ?", &accounts)?;
        c.batch("DELETE FROM account_ignores WHERE account_id = ?", &accounts)?;
        let mut friends = Vec::new();
        let mut ignores = Vec::new();
        for o in &won {
            for (ord, f) in o.friends.iter().enumerate() {
                let former = f.former_name.clone().unwrap_or_default();
                friends.push(vec![
                    P::Long(o.account),
                    P::Long(f.hash),
                    P::Int(ord as i32),
                    P::str(&f.name),
                    P::str(&former),
                ]);
            }
            for (ord, (g, nth)) in o.ignores.iter().zip(nths(&o.ignores)).enumerate() {
                ignores.push(vec![
                    P::Long(o.account),
                    P::Long(g.hash),
                    P::Short(nth as i16),
                    P::Int(ord as i32),
                    P::Long(g.former_hash),
                ]);
            }
        }
        c.insert_batch(
            "INSERT INTO account_friends (account_id, hash, ord, name, former_name) VALUES (?, ?, ?, ?, ?)",
            &friends,
        )?;
        c.insert_batch(
            "INSERT INTO account_ignores (account_id, hash, nth, ord, former_hash) VALUES (?, ?, ?, ?, ?)",
            &ignores,
        )?;
        Ok(())
    }
}

fn run(c: &mut Conn, sql: &str, kind: &Kind, skip: &HashSet<i64>) -> Result<(), SqlError> {
    let rows = kind.kept(skip);
    if !rows.is_empty() {
        c.batch(sql, &rows)?;
    }
    Ok(())
}
