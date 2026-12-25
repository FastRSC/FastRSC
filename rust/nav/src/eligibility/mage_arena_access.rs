//! `openrsc.nav.eligibility.MageArenaAccess`: what the Mage Arena barrier refuses: it lets a player into the arena
//! only while nothing carried, in the pack or (on a world with an equipment tab) worn, is refused. A wearable is
//! refused unless it goes on the neck or cape, is one of [`STAVES`], is low-tier magic or prayer gear (a bonus of 1 to
//! 10 with a melee bonus of at most 5), is armour of at most 2 with no aim or power, or is the ice gloves. A
//! non-wearable passes, except the [`STAT_BOOSTING_POTIONS`] on a Combat Odyssey world.
//!
//! See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/minigames/mage_arena/MageArena.java#L446>
//! and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/minigames/mage_arena/MageArena.java#L494>.

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;

/// The staves the barrier lets through although they are weapons.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/minigames/mage_arena/MageArena.java#L415>.
pub const STAVES: &[i32] = &[
    item_id::STAFF,
    item_id::MAGIC_STAFF,
    item_id::STAFF_OF_AIR,
    item_id::STAFF_OF_WATER,
    item_id::STAFF_OF_EARTH,
    item_id::STAFF_OF_FIRE,
    item_id::STAFF_OF_SARADOMIN,
    item_id::STAFF_OF_ZAMORAK,
    item_id::STAFF_OF_GUTHIX,
];

/// The potions the barrier also refuses on a Combat Odyssey world.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/minigames/mage_arena/MageArena.java#L427>.
pub const STAT_BOOSTING_POTIONS: &[i32] = &[
    item_id::FULL_ATTACK_POTION,
    item_id::TWO_ATTACK_POTION,
    item_id::ONE_ATTACK_POTION,
    item_id::FULL_STRENGTH_POTION,
    item_id::THREE_STRENGTH_POTION,
    item_id::TWO_STRENGTH_POTION,
    item_id::ONE_STRENGTH_POTION,
    item_id::FULL_SUPER_ATTACK_POTION,
    item_id::TWO_SUPER_ATTACK_POTION,
    item_id::ONE_SUPER_ATTACK_POTION,
    item_id::FULL_SUPER_STRENGTH_POTION,
    item_id::TWO_SUPER_STRENGTH_POTION,
    item_id::ONE_SUPER_STRENGTH_POTION,
    item_id::FULL_STAT_RESTORATION_POTION,
    item_id::TWO_STAT_RESTORATION_POTION,
    item_id::ONE_STAT_RESTORATION_POTION,
];

const OFFHAND: i32 = 3;

const MAINHAND: i32 = 4;
const NECK: i32 = 10;
const CAPE: i32 = 11;

/// Whether the barrier refuses `item_id` on `sd`'s world; an unknown id passes.
pub fn refused(item_id: i32, sd: &ServerData) -> bool {
    let Some(def) = sd.item(item_id) else {
        return false;
    };
    if !def.wearable {
        return sd.world().rules().combat_odyssey && STAT_BOOSTING_POTIONS.contains(&item_id);
    }
    let pos = def.wear_slot;
    if pos == NECK || pos == CAPE {
        return false;
    }
    if STAVES.contains(&item_id) {
        return false;
    }
    if pos == MAINHAND || pos == OFFHAND {
        return true;
    }
    // The server's melee bonus counts aim twice and power not at all:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/external/ItemDefinition.java#L433
    let melee_bonus = i64::from(def.armour_bonus) + i64::from(def.weapon_aim_bonus) + i64::from(def.weapon_aim_bonus);
    if ((def.magic_bonus > 0 && def.magic_bonus <= 10) || (def.prayer_bonus > 0 && def.prayer_bonus <= 10))
        && melee_bonus <= 5
    {
        return false;
    }
    if (def.armour_bonus <= 2 && def.weapon_power_bonus == 0 && def.weapon_aim_bonus == 0)
        || item_id == item_id::ICE_GLOVES
    {
        return false;
    }
    true
}

/// Whether any carried slot, worn or not and on every world, holds something the barrier refuses.
pub fn carries_refused_gear(state: &dyn AccountFacts, sd: &ServerData) -> bool {
    for it in state.inventory().slots() {
        if refused(it.item, sd) {
            return true;
        }
    }
    false
}
