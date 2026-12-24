//! The fixed sets of names a script writes as strings (bot.d.ts's `Skill`, `Realm`, defs/items.d.ts's `ItemName`…).
//! Each name has a small id in its set, its place in the set's declarations (build.rs): the compiler gives one to a
//! string literal a set's type takes, and the host gives one to its answers of a set's type. To the script such a value
//! (`Value::Sym`) is the string it names, printed, joined, kept and compared as that; compared with another of its set
//! it is its id, and a fact asked of it is asked of the id.

use std::collections::HashMap;
use std::sync::LazyLock;

include!(concat!(env!("OUT_DIR"), "/sets.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Set {
    Realm,
    CombatStyle,
    EquipmentStat,
    /// Both realms' skills, Kimchi's two last: a skill's id is the host's index of it.
    Skill,
    /// A `kind`: a route step's, then a thing's or a def's (bot.d.ts `readonly kind: "npc"`).
    Kind,
    QuestName,
    ItemName,
    NpcName,
    SceneryName,
    WallName,
    PrayerName,
    SpellName,
}

impl Set {
    pub const ALL: [Set; 12] = [
        Set::Realm,
        Set::CombatStyle,
        Set::EquipmentStat,
        Set::Skill,
        Set::Kind,
        Set::QuestName,
        Set::ItemName,
        Set::NpcName,
        Set::SceneryName,
        Set::WallName,
        Set::PrayerName,
        Set::SpellName,
    ];

    /// Its name as the IR writes it: its declared type's, `Kind` for a `kind`.
    pub fn name(self) -> &'static str {
        match self {
            Set::Realm => "Realm",
            Set::CombatStyle => "CombatStyle",
            Set::EquipmentStat => "EquipmentStat",
            Set::Skill => "Skill",
            Set::Kind => "Kind",
            Set::QuestName => "QuestName",
            Set::ItemName => "ItemName",
            Set::NpcName => "NpcName",
            Set::SceneryName => "SceneryName",
            Set::WallName => "WallName",
            Set::PrayerName => "PrayerName",
            Set::SpellName => "SpellName",
        }
    }

    pub fn of(name: &str) -> Option<Set> {
        Set::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Its names, by their ids.
    pub fn names(self) -> &'static [&'static str] {
        NAMES[self as usize]
    }

    /// The id of its name `s`.
    pub fn id(self, s: &str) -> Option<u16> {
        TABLES[self as usize].ids.get(s).copied()
    }

    /// Its name of id `id`.
    #[inline]
    pub fn text(self, id: u16) -> &'static str {
        NAMES[self as usize][id as usize]
    }

    /// Name `id`'s hash as a key (coll.rs `text_hash`).
    #[inline]
    pub(crate) fn hash(self, id: u16) -> u64 {
        TABLES[self as usize].hashes[id as usize]
    }

    /// Name `id`'s length in UTF-16 units.
    #[inline]
    pub(crate) fn units(self, id: u16) -> u32 {
        TABLES[self as usize].units[id as usize]
    }

    pub(crate) fn from_u8(n: u8) -> Option<Set> {
        Set::ALL.get(n as usize).copied()
    }
}

/// A def's `kind` as a script reads it (`def.kind`), by its kind's number (api.rs `DEF_KINDS`): its id in `Set::Kind`,
/// "itemDef" for an item's.
pub(crate) fn def_kind(kind: u8) -> Option<u16> {
    static IDS: LazyLock<Vec<Option<u16>>> =
        LazyLock::new(|| crate::api::DEF_KINDS.iter().map(|k| Set::Kind.id(&format!("{k}Def"))).collect());
    IDS.get(kind as usize).copied().flatten()
}

struct Table {
    ids: HashMap<&'static str, u16>,
    hashes: Vec<u64>,
    units: Vec<u32>,
}

static TABLES: LazyLock<Vec<Table>> = LazyLock::new(|| {
    NAMES
        .iter()
        .map(|names| Table {
            ids: names.iter().enumerate().map(|(i, n)| (*n, i as u16)).collect(),
            hashes: names.iter().map(|n| crate::coll::text_hash(n)).collect(),
            units: names.iter().map(|n| crate::text::utf16_len(n) as u32).collect(),
        })
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_set_is_read_in_its_order() {
        assert_eq!(Set::ALL.len(), NAMES.len());
        for (i, s) in Set::ALL.into_iter().enumerate() {
            assert_eq!(s as usize, i);
            assert_eq!(Set::of(s.name()), Some(s));
            assert_eq!(Set::from_u8(i as u8), Some(s));
        }
        assert_eq!(Set::Realm.names(), ["radium", "kimchi"]);
        assert_eq!(Set::CombatStyle.names(), ["Controlled", "Aggressive", "Accurate", "Defensive"]);
        assert_eq!(Set::Skill.names()[3], "Hits");
        assert_eq!(Set::Skill.names()[18..], ["Runecraft", "Harvesting"]);
        assert_eq!(Set::Kind.names()[0], "walk");
        assert!(Set::Kind.names().contains(&"wait"));
        assert!(Set::Kind.id("npc").is_some() && Set::Kind.id("itemDef").is_some());
        assert!((0..crate::api::DEF_KINDS.len() as u8).all(|k| def_kind(k).is_some()));
        assert_eq!(Set::ItemName.id("Lobster").map(|i| Set::ItemName.text(i)), Some("Lobster"));
        assert_eq!(Set::ItemName.id("Lobstr"), None);
        assert!(Set::QuestName.id("Cook's assistant").is_some());
    }
}
