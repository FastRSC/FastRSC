//! `fastrsc.server.persist.CharacterRow`: a character as the store keeps it, what a save writes and a login loads.

use crate::model::player::player_cache::CacheValue;
use crate::persist::character_store::UserFlags;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A row as the store hands it out and takes it: a login's claim names the row its read returned by identity, as
/// the Java store compares references.
pub type RowRef = Arc<CharacterRow>;

/// A `String` key in `String.compareTo`'s order, which the cache's `TreeMap` keeps: by UTF-16 unit, not by code
/// point.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct JavaKey(pub String);

impl Ord for JavaKey {
    fn cmp(&self, other: &JavaKey) -> Ordering {
        fastrsc_java::string::compare_to(&self.0, &other.0).cmp(&0)
    }
}

impl PartialOrd for JavaKey {
    fn partial_cmp(&self, other: &JavaKey) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The cache as a row holds it: a `TreeMap<String, Object>`.
pub type CacheMap = BTreeMap<JavaKey, CacheValue>;

/// `CharacterRows.type`: the cache's types, 0 Integer, 1 String, 2 Boolean, 3 Long; any other object is kept as its
/// text.
pub fn cache_type(v: &CacheValue) -> i32 {
    match v {
        CacheValue::Int(_) => 0,
        CacheValue::Bool(_) => 2,
        CacheValue::Long(_) => 3,
        _ => 1,
    }
}

/// `String.valueOf` of a cache value.
pub fn cache_text(v: &CacheValue) -> String {
    match v {
        CacheValue::Int(i) => i.to_string(),
        CacheValue::Bool(b) => b.to_string(),
        CacheValue::Long(l) => l.to_string(),
        CacheValue::Str(s) | CacheValue::Other(s) => s.clone(),
        CacheValue::Null => "null".to_string(),
    }
}

/// `CharacterRows.value`: a stored cache value of `type_`. `Integer.valueOf`, `Long.valueOf` and `Boolean.valueOf`
/// read it; a number they refuse is a row no save wrote.
pub fn cache_value(type_: i32, v: &str) -> Option<CacheValue> {
    Some(match type_ {
        0 => CacheValue::Int(v.parse().ok()?),
        2 => CacheValue::Bool(v.eq_ignore_ascii_case("true")),
        3 => CacheValue::Long(v.parse().ok()?),
        _ => CacheValue::Str(v.to_string()),
    })
}

/// The players table's privacy and game settings: block chat, private, trade and duel (0 none, 1 non-friends,
/// 2 all), auto camera, one mouse button, sound off (GameDatabase.java:822-833).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub block_chat: i32,
    pub block_private: i32,
    pub block_trade: i32,
    pub block_duel: i32,
    pub camera_auto: bool,
    pub one_mouse: bool,
    pub sound_off: bool,
}

impl Settings {
    /// The players table's column defaults (core.sqlite:248-254).
    pub const DEFAULT: Settings = Settings {
        block_chat: 0,
        block_private: 0,
        block_trade: 0,
        block_duel: 0,
        camera_auto: true,
        one_mouse: false,
        sound_off: false,
    };
}

/// The `ironman` table's row (GameDatabase.java:812-816).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IronMan {
    pub mode: i32,
    pub restriction: i32,
    pub hc_death: i32,
}

/// A `friends` row: the friend's hash, its name as it was added and its former name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Friend {
    pub hash: i64,
    pub name: String,
    pub former_name: Option<String>,
}

/// An `ignores` row: the ignored hash and its former name's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ignore {
    pub hash: i64,
    pub former_hash: i64,
}

/// The players table's `kills`, `deaths` and `npc_kills`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub pk_kills: i32,
    pub pk_deaths: i32,
    pub npc_kills: i32,
}

/// The players table's appearance columns: colours, head and body sprites, and sex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub hair_colour: i32,
    pub top_colour: i32,
    pub trouser_colour: i32,
    pub skin_colour: i32,
    pub head_sprite: i32,
    pub body_sprite: i32,
    pub male: bool,
}

/// One item in a container, at its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub slot: i32,
    pub id: i32,
    pub amount: i32,
    pub noted: bool,
    pub wielded: bool,
}

/// A `bankpresets` row (add_bank_presets.sql): the inventory it loads, by inventory slot, and the equipment, by
/// equipment slot; an empty slot has no entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preset {
    pub inventory: Vec<Slot>,
    pub equipment: Vec<Slot>,
}

/// A character as the store keeps it.
///
/// `password` is a bcrypt hash, or plain for an account the test capability auto-created. `last_login` is game-time
/// seconds, 0 for none yet. `presets` is each bank preset by its slot; none where the world keeps none, which
/// leaves the stored ones as they are, as a world without `want_bank_presets` neither loads nor saves them
/// (PlayerService.java:312-318, GameDatabase.java:895-948). `xp` is in quarter points, never negative. `exp_caps`
/// is `Skills.expCaps` (Skills.java:28, :220-224), by skill the wall second it first reached the experience limit;
/// none where it is not known, which leaves the stored ones as they are. `quests` and `kills` are in the order a
/// login puts them back. No save writes `account_version`, `account_banned`, `user_flags` or
/// `recovery_change_set` (`loadPlayerLastRecoveryChangeRequest`, PlayerService.java:388-395): they are the
/// account's as the row read them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterRow {
    pub id: i64,
    pub username: String,
    pub password: String,
    pub group_id: i32,
    pub x: i32,
    pub y: i32,
    pub created_at: i64,
    pub last_login: i64,
    pub last_ip: String,
    pub fatigue: i32,
    pub combat_style: i32,
    pub quest_points: i32,
    pub level: Vec<i32>,
    pub max_level: Vec<i32>,
    pub xp: Vec<i64>,
    pub inventory: Vec<Slot>,
    pub equipment: Vec<Slot>,
    pub bank: Vec<Slot>,
    pub cache: CacheMap,
    pub quests: Vec<(i32, i32)>,
    pub kills: Vec<(i32, i32)>,
    pub appearance: Appearance,
    pub counts: Counts,
    pub settings: Settings,
    pub iron_man: Option<IronMan>,
    pub friends: Vec<Friend>,
    pub ignores: Vec<Ignore>,
    pub presets: Option<Vec<Preset>>,
    pub exp_caps: Option<Vec<i64>>,
    pub account_version: i64,
    pub account_banned: i64,
    pub user_flags: UserFlags,
    pub recovery_change_set: i64,
    /// Where its friends, ignores and privacy settings stand among the changes the bus orders; a save writes them as
    /// it says (D-socials-every-realm).
    pub socials: super::socials::SocialsAt,
}

impl CharacterRow {
    /// Experience held as ints, a new character's or an upstream row's, as a row keeps it: each int unsigned.
    pub fn xp(xp: &[i32]) -> Vec<i64> {
        xp.iter().map(|&v| i64::from(v as u32)).collect()
    }

    /// `count` empty presets: a character none was saved for.
    pub fn no_presets(count: usize) -> Vec<Preset> {
        vec![Preset::default(); count]
    }
}

/// A `LinkedHashMap<Integer, Integer>` built by `put` in order: a key put again keeps its first place and takes the
/// later value.
pub fn pairs(keys: &[i32], values: &[i32]) -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = Vec::with_capacity(keys.len());
    for (k, v) in keys.iter().zip(values) {
        match out.iter_mut().find(|e| e.0 == *k) {
            Some(e) => e.1 = *v,
            None => out.push((*k, *v)),
        }
    }
    out
}
