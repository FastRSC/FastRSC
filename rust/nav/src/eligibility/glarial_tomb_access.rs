//! `openrsc.nav.eligibility.GlarialTombAccess`: what Glarial's tomb refuses: using the pebble on the gravestone opens
//! it only while the inventory holds no item whose lower-cased name contains one of a list of weapon and armour words,
//! or the rune skirt. The test is on names, so it also refuses bowls ("bow") and pickaxes ("axe") but lets arrows and
//! darts through; swordfish is exempt from "sword".
//!
//! The server reads the inventory only: on a world with an equipment tab a worn item is not in it.
//!
//! See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L970>
//! and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L730>.

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;

const BANNED_FRAGMENTS: &[&str] = &[
    "dagger",
    "scimitar",
    "bow",
    "mail",
    "plated",
    "shield",
    "sword",
    "mace",
    "helmet",
    "axe",
    "throwing knife",
    "spear",
];

const SWORD_EXEMPT: &[&str] = &["swordfish", "burnt swordfish", "raw swordfish"];

/// Whether the tomb refuses `item_id` under `sd`'s item names; an unknown id is let through.
pub fn is_banned(sd: &ServerData, item_id: i32) -> bool {
    if item_id == item_id::RUNE_SKIRT {
        return true;
    }
    let Some(name) = sd.item(item_id).and_then(|def| def.name.as_deref()) else {
        return false;
    };
    let n = name.to_lowercase();
    for &frag in BANNED_FRAGMENTS {
        if !n.contains(frag) {
            continue;
        }
        if frag == "sword" && is_sword_exempt(&n) {
            continue;
        }
        return true;
    }
    false
}

/// Whether anything in the pack is refused; worn items count unless the world has an equipment tab.
pub fn carries_banned_gear(state: &dyn AccountFacts, sd: &ServerData) -> bool {
    let inventory = state.inventory();
    for it in inventory.slots() {
        if inventory.takes_pack_slot(it) && is_banned(sd, it.item) {
            return true;
        }
    }
    false
}

fn is_sword_exempt(lower_name: &str) -> bool {
    SWORD_EXEMPT.contains(&lower_name)
}
