//! `ItemDef`, `ItemDefs` and `EquipmentTabItems`.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;

use crate::data::item_id;
use crate::error;
use crate::json::{self, Node};

/// One item of `ItemDefs.json`, by its JSON names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDef {
    pub id: i32,
    pub name: Option<String>,
    pub description: Option<String>,
    pub base_price: i32,
    pub stackable: bool,
    pub wearable: bool,
    pub required_level: i32,
    pub required_skill_id: i32,
    pub wear_slot: i32,
    pub wearable_id: i32,
    pub untradable: bool,
    pub noteable: bool,
    pub members_only: bool,
    pub female_only: bool,
    pub command: Option<String>,
    pub appearance_id: i32,
    pub armour_bonus: i32,
    pub weapon_aim_bonus: i32,
    pub weapon_power_bonus: i32,
    pub magic_bonus: i32,
    pub prayer_bonus: i32,
}

impl ItemDef {
    /// `treeToValue(n, ItemDef.class)`.
    pub fn from_json(n: &Node) -> io::Result<ItemDef> {
        if !n.is_object() {
            return Err(error(format!("cannot read an ItemDef from {}", n.kind())));
        }
        Ok(ItemDef {
            id: json::int(n, "id")?,
            name: json::string(n, "name")?,
            description: json::string(n, "description")?,
            base_price: json::int(n, "basePrice")?,
            stackable: json::boolean(n, "isStackable")?,
            wearable: json::boolean(n, "isWearable")?,
            required_level: json::int(n, "requiredLevel")?,
            required_skill_id: json::int(n, "requiredSkillID")?,
            wear_slot: json::int(n, "wearSlot")?,
            wearable_id: json::int(n, "wearableID")?,
            untradable: json::boolean(n, "isUntradable")?,
            noteable: json::boolean(n, "isNoteable")?,
            members_only: json::boolean(n, "isMembersOnly")?,
            female_only: json::boolean(n, "isFemaleOnly")?,
            command: json::string(n, "command")?,
            appearance_id: json::int(n, "appearanceID")?,
            armour_bonus: json::int(n, "armourBonus")?,
            weapon_aim_bonus: json::int(n, "weaponAimBonus")?,
            weapon_power_bonus: json::int(n, "weaponPowerBonus")?,
            magic_bonus: json::int(n, "magicBonus")?,
            prayer_bonus: json::int(n, "prayerBonus")?,
        })
    }

    pub fn bank_noteable(&self) -> bool {
        !self.stackable && (!self.untradable || self.noteable)
    }

    pub fn is_melee_weapon(&self) -> bool {
        let Some(name) = self.name.as_deref().filter(|_| self.wear_slot == 4) else { return false };
        let n = name.to_lowercase();
        !n.contains("staff") && !n.contains("bow") && !n.contains("cythe")
    }
}

/// Every item, by id; an id no def has is none.
#[derive(Clone, Debug)]
pub struct ItemDefs {
    by_id: Vec<Option<ItemDef>>,
    ambiguous_names: HashSet<String>,
}

impl ItemDefs {
    pub fn of(by_id: Vec<Option<ItemDef>>) -> ItemDefs {
        let mut counts: HashMap<&str, i32> = HashMap::new();
        for name in by_id.iter().flatten().filter_map(|e| e.name.as_deref()) {
            *counts.entry(name).or_default() += 1;
        }
        let ambiguous_names = counts.into_iter().filter(|&(_, n)| n > 1).map(|(k, _)| k.to_string()).collect();
        ItemDefs { by_id, ambiguous_names }
    }

    /// `ItemDefs.json`'s `item` array, then the custom file's `items` when it exists; a later def of an id wins.
    pub fn load(base_file: &Path, custom_file: Option<&Path>) -> io::Result<ItemDefs> {
        let mut all = read_array(base_file, "item")?;
        if let Some(custom) = custom_file.filter(|f| f.exists()) {
            all.extend(read_array(custom, "items")?);
        }
        let max = all.iter().map(|e| e.id).fold(0, i32::max);
        let mut arr: Vec<Option<ItemDef>> = vec![None; max as usize + 1];
        for e in all {
            let id = usize::try_from(e.id).map_err(|_| error(format!("Index {} out of bounds", e.id)))?;
            arr[id] = Some(e);
        }
        Ok(ItemDefs::of(arr))
    }

    pub fn get(&self, id: i32) -> Option<&ItemDef> {
        usize::try_from(id).ok().and_then(|i| self.by_id.get(i)).and_then(Option::as_ref)
    }

    pub fn size(&self) -> i32 {
        self.by_id.len() as i32
    }

    pub fn is_stackable(&self, id: i32) -> bool {
        self.get(id).is_some_and(|e| e.stackable)
    }

    /// The server's name for the item; where two items share it, or it has none, the `ItemId` constant's.
    pub fn name_of(&self, id: i32) -> String {
        let name = self.get(id).and_then(|e| e.name.clone());
        if name.as_ref().is_none_or(|n| self.ambiguous_names.contains(n))
            && id != item_id::NOTHING
            && let Some(constant) = item_id::name_by_id(id)
        {
            return item_id::display_name(constant);
        }
        name.unwrap_or_else(|| item_id::name_of(id))
    }
}

fn read_array(file: &Path, root_key: &str) -> io::Result<Vec<ItemDef>> {
    let root = json::read_tree(&std::fs::read(file)?, &file.display().to_string())?;
    let arr = root.path(root_key);
    if !arr.is_array() {
        return Err(error(format!("no \"{root_key}\" array in {}", file.display())));
    }
    arr.elements().map(ItemDef::from_json).collect()
}

/// `EquipmentTabItems`: the items an equipment-tab server makes wearable as it loads them (EntityHandler.java:462 at
/// df86308af).
pub struct EquipmentTabItems;

impl EquipmentTabItems {
    pub const WEARABLE_ARROWS: i32 = 1000;
    pub const WEARABLE_BOLTS: i32 = 1001;
    pub const AMMO_SLOT: i32 = 12;
    pub const RING_SLOT: i32 = 13;
    const WEAPON_TYPE: i32 = 16;
    const WEAPON_SLOT: i32 = 4;
    const RING_TYPE: i32 = 1200;
    const RANGED: i32 = 4;
    const ATTACK: i32 = 0;

    const ARROWS: [&'static str; 15] = [
        "BRONZE_ARROWS",
        "POISON_BRONZE_ARROWS",
        "IRON_ARROWS",
        "POISON_IRON_ARROWS",
        "STEEL_ARROWS",
        "POISON_STEEL_ARROWS",
        "MITHRIL_ARROWS",
        "POISON_MITHRIL_ARROWS",
        "ADAMANTITE_ARROWS",
        "POISON_ADAMANTITE_ARROWS",
        "RUNE_ARROWS",
        "POISON_RUNE_ARROWS",
        "ICE_ARROWS",
        "DRAGON_ARROWS",
        "POISON_DRAGON_ARROWS",
    ];
    const BOLTS: [&'static str; 5] =
        ["CROSSBOW_BOLTS", "POISON_CROSSBOW_BOLTS", "OYSTER_PEARL_BOLTS", "POISON_DRAGON_BOLTS", "DRAGON_BOLTS"];
    /// Pickaxe, Attack level, aim, power and appearance, as the server sets them.
    const PICKAXES: [(&'static str, i32, i32, i32, i32); 6] = [
        ("BRONZE_PICKAXE", 1, 0, 0, 434),
        ("IRON_PICKAXE", 1, 7, 5, 435),
        ("STEEL_PICKAXE", 5, 11, 8, 436),
        ("MITHRIL_PICKAXE", 20, 16, 12, 437),
        ("ADAMANTITE_PICKAXE", 30, 23, 17, 438),
        ("RUNE_PICKAXE", 40, 36, 26, 439),
    ];
    const RINGS: [&'static str; 7] =
        ["GOLD_RING", "SAPPHIRE_RING", "EMERALD_RING", "RUBY_RING", "DIAMOND_RING", "DRAGONSTONE_RING", "OPAL_RING"];

    pub fn apply(defs: &ItemDefs) -> ItemDefs {
        let mut out = defs.by_id.clone();
        for arrow in Self::ARROWS {
            wear(&mut out, id(arrow), Self::WEARABLE_ARROWS, Self::AMMO_SLOT, 1, Self::RANGED);
        }
        for bolt in Self::BOLTS {
            wear(&mut out, id(bolt), Self::WEARABLE_BOLTS, Self::AMMO_SLOT, 1, Self::RANGED);
        }
        for (pick, level, aim, power, appearance) in Self::PICKAXES {
            if let Some(d) = out.get_mut(id(pick) as usize).and_then(Option::as_mut) {
                d.wearable = true;
                d.required_level = level;
                d.required_skill_id = Self::ATTACK;
                d.wear_slot = Self::WEAPON_SLOT;
                d.wearable_id = Self::WEAPON_TYPE;
                d.appearance_id = appearance;
                d.weapon_aim_bonus = aim;
                d.weapon_power_bonus = power;
            }
        }
        for ring in Self::RINGS {
            let ring = id(ring);
            // The server sets a ring's skill and leaves its required level.
            if let Some(level) = out.get(ring as usize).and_then(Option::as_ref).map(|d| d.required_level) {
                wear(&mut out, ring, Self::RING_TYPE, Self::RING_SLOT, level, Self::ATTACK);
            }
        }
        ItemDefs::of(out)
    }
}

fn id(constant: &str) -> i32 {
    crate::data::ITEM_IDS.iter().find(|&&(n, _)| n == constant).map(|&(_, i)| i).expect("an ItemId constant")
}

fn wear(out: &mut [Option<ItemDef>], id: i32, wearable_id: i32, slot: i32, level: i32, skill: i32) {
    if let Some(d) = out.get_mut(id as usize).and_then(Option::as_mut) {
        d.wearable = true;
        d.required_level = level;
        d.required_skill_id = skill;
        d.wear_slot = slot;
        d.wearable_id = wearable_id;
    }
}
