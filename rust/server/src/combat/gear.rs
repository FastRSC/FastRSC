//! What the combat reads of a player's gear: `Combat.Gear` as the server wires it, the worn items read from the
//! player as it stands.

use crate::fault::Fault;
use crate::model::player::ItemRef;
use crate::model::{GameWorld, PlayerId};
use fastrsc_world::defs::ItemDef;

/// The item's definition; an id the image lacks is a null dereferenced.
pub fn def(world: &GameWorld, id: i32) -> Result<&ItemDef, Fault> {
    world.image.definitions.item(id).ok_or_else(Fault::null_pointer)
}

/// What the player wears: the equipment tab's slots, or the wielded inventory items.
fn worn(world: &GameWorld, p: PlayerId) -> Vec<ItemRef> {
    let player = world.player(p);
    if world.config.custom.want_equipment_tab {
        player.equipment.iter().flatten().cloned().collect()
    } else {
        player.inventory.iter().filter(|i| i.wielded()).cloned().collect()
    }
}

/// `Equipment.hasEquipped` (`Items.hasEquipped`): in a slot of the equipment tab, or wielded in the inventory.
pub fn equipped(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    worn(world, p).iter().any(|i| i.id() == id)
}

/// Aim, power and armour points (`Player.getWeaponAimPoints` and the rest, Player.java:1618-1633): 1 plus each worn
/// item's bonus, never under 1 (Equipment.java:773-877).
pub fn points(world: &GameWorld, p: PlayerId) -> Result<[i32; 3], Fault> {
    let (mut aim, mut power, mut armour) = (1_i32, 1_i32, 1_i32);
    for i in worn(world, p) {
        let d = def(world, i.id())?;
        armour = armour.wrapping_add(d.armour_bonus as i32);
        aim = aim.wrapping_add(d.weapon_aim_bonus);
        power = power.wrapping_add(d.weapon_power_bonus);
    }
    Ok([aim.max(1), power.max(1), armour.max(1)])
}

/// The worn weapon's catalog id, -1 for none.
pub fn weapon(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    let player = world.player(p);
    if world.config.custom.want_equipment_tab {
        return Ok(player.equipment[4].as_ref().map_or(-1, |w| w.id()));
    }
    for i in player.inventory.iter() {
        if i.wielded() && def(world, i.id())?.worn_item_index == 4 {
            return Ok(i.id());
        }
    }
    Ok(-1)
}
