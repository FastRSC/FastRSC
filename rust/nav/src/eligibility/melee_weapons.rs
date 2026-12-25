//! `openrsc.nav.eligibility.MeleeWeapons`: which items count as a weapon for cutting a web. Where webs are used on,
//! the server takes a main-hand item whose name has no "staff", "bow" or "cythe" (`ItemDef::is_melee_weapon`); where
//! the world lets a player click a web, it takes any main-hand item, staves and bows included.
//!
//! See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/CutWeb.java#L30>
//! and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/CutWeb.java#L70>.

use fastrsc_account_data::container::{Bank, Inventory};
use fastrsc_game_data::server_data::ServerData;

const WEAPON_SLOT: i32 = 4;

/// Whether any unnoted item in `inventory`, worn or not, counts as a weapon.
pub fn carried(inventory: &dyn Inventory, defs: &ServerData) -> bool {
    for s in inventory.slots() {
        if !s.noted() && is_melee(defs, s.item) {
            return true;
        }
    }
    false
}

/// The id of the first banked item that counts as a weapon, or `-1` when none does.
pub fn first_banked(bank: &dyn Bank, defs: &ServerData) -> i32 {
    for s in bank.slots() {
        if is_melee(defs, s.item) {
            return s.item;
        }
    }
    -1
}

/// Whether `item_id` counts as a weapon on `defs`' world; an unknown id does not.
pub fn is_melee(defs: &ServerData, item_id: i32) -> bool {
    let Some(def) = defs.item(item_id) else {
        return false;
    };
    if defs.world().rules().left_click_webs { def.wear_slot == WEAPON_SLOT } else { def.is_melee_weapon() }
}
