//! `openrsc.nav.eligibility.Meals`: the foods that let a Hits gate read the base level instead of the current one:
//! carried or banked, they are hits the player can eat back before the gate.
//!
//! See [`super::eligibility_inputs::Kind::SKILL_AT_LEAST`].

use fastrsc_account_data::container::{Bank, Inventory};
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;

pub const IDS: &[i32] = &[
    item_id::SHARK,
    item_id::SWORDFISH,
    item_id::BASS,
    item_id::LOBSTER,
    item_id::TUNA,
    item_id::SALMON,
    item_id::TROUT,
    item_id::BREAD,
    item_id::SLICE_OF_CAKE,
    item_id::PARTIAL_CAKE,
    item_id::CAKE,
    item_id::COOKEDMEAT,
    item_id::SHRIMP,
    item_id::ANCHOVIES,
];

/// Whether `pack` holds an unnoted meal.
pub fn carried(pack: &dyn Inventory) -> bool {
    for s in pack.slots() {
        if !s.noted() && IDS.contains(&s.item) {
            return true;
        }
    }
    false
}

/// The banked meal that heals the most, or `-1` when the bank holds none.
pub fn best_banked(bank: &dyn Bank, defs: &ServerData) -> i32 {
    let mut best = -1;
    let mut best_heal = 0;
    for s in bank.slots() {
        let id = s.item;
        let heal = if IDS.contains(&id) { defs.heal_for(id) } else { 0 };
        if heal > best_heal {
            best = id;
            best_heal = heal;
        }
    }
    best
}
