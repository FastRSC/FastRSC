//! An inventory item used on another (`ItemUseOnItem`, 91 ITEM_USE_ITEM), which hands `UseInv` to the plugin seam
//! at once, with no walk-to action; `fastrsc.server.player.ItemUse`.

use super::packets::Cx;
use super::{duels, items};
use crate::action::actions;
use crate::content::{Datum, Trigger, TriggerKind};
use crate::fault::Fault;
use crate::model::player::ItemRef;
use crate::model::{GameWorld, PlayerId};

/// `Inventory.MAX_SIZE`.
const INVENTORY_MAX: i32 = 30;
/// `Player.MEMBER_MESSAGE` (Player.java:110).
const MEMBER_MESSAGE: &str = "This feature is only available for members only";

/// `Inventory.get(index)` (Inventory.java:562-569): none outside the list.
fn slot(world: &GameWorld, p: PlayerId, index: i32) -> Option<ItemRef> {
    usize::try_from(index).ok().and_then(|i| world.player(p).inventory.get(i).ok().cloned())
}

/// `ItemUseOnItem.process` (handlers/ItemUseOnItem.java:14-63).
pub fn on_item(world: &mut GameWorld, p: PlayerId, index1: i32, index2: i32, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    if world.player(p).mob.in_combat() {
        return items::message(world, p, "You can't do that whilst you are fighting");
    }
    // In a duel past the confirm screen nothing else is done (ItemUseOnItem.java:19-21).
    if duels::dueling(world, p) {
        return Ok(());
    }
    if world.player(p).mob.busy {
        return actions::reset_path(world, p);
    }
    actions::reset_all(world, p)?;
    let (Some(item1), Some(item2)) = (slot(world, p, index1), slot(world, p, index2)) else {
        let name = world.player_name(p);
        world.log(&format!("player {name} suspicious for use item on item has null item1 or item2"));
        return Ok(());
    };
    if index1 == index2 {
        return items::message(world, p, "Nothing interesting happens");
    }
    if item1.noted() || item2.noted() {
        return items::message(world, p, "Nothing interesting happens");
    }
    if world.config.custom.want_equipment_tab && (index1 > INVENTORY_MAX || index2 > INVENTORY_MAX) {
        return items::message(world, p, "Please unequip your item and try again.");
    }
    let members = |id: i32| items::def(world, id).map(|d| d.is_members_only).ok_or_else(Fault::null_pointer);
    if (members(item1.id())? || members(item2.id())?) && !world.config.game.member_world {
        // Player.sendMemberErrorMessage (Player.java:2766-2768).
        return items::message(world, p, MEMBER_MESSAGE);
    }
    let data = [Datum::Int(index1), Datum::Item(item1), Datum::Item(item2)];
    world.dispatch(&Trigger { kind: TriggerKind::UseInv, player: p, data: &data })?;
    Ok(())
}
