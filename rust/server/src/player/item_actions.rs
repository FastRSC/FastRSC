//! The inventory's own commands: an item's command (`ItemActionHandler`, 90 ITEM_COMMAND), which hands `OpInv` to
//! the plugin seam, and a drop (`ItemDropHandler`, 246 ITEM_DROP), which hands `DropObj` over once the player's walk
//! has ended; `fastrsc.server.player.ItemActions`.

use super::packets::Cx;
use super::{duels, items};
use crate::action::{actions, walk_to_action};
use crate::content::{Datum, Trigger, TriggerKind};
use crate::fault::Fault;
use crate::model::player::{Item, ItemRef};
use crate::model::{GameWorld, PlayerId};
use crate::protocol::inbound;

/// `ItemId.NOTHING`.
const NOTHING: i32 = -1;

/// ITEM_DROP: the slot, the amount on a drop-X world (else 1), the worn item's id for slot -1.
pub fn drop(world: &mut GameWorld, p: PlayerId, c: &inbound::ItemCommand, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let drop_x = world.config.custom.want_drop_x;
    let respect = drop_x && world.player(p).profile.drop_x;
    drop_at(world, p, c.index, if drop_x { c.amount } else { 0 }, c.real_index, respect)
}

/// `ItemDropHandler.process` (handlers/ItemDropHandler.java:14-111).
fn drop_at(
    world: &mut GameWorld,
    p: PlayerId,
    inventory_slot: i32,
    requested: i32,
    real_index: i32,
    respect_drop_x: bool,
) -> Result<(), Fault> {
    if world.player(p).mob.in_combat() {
        items::message(world, p, "You can't do that whilst you are fighting")?;
        return actions::reset_path(world, p);
    }
    // In a duel past the confirm screen nothing else is done (ItemDropHandler.java:21-23).
    if duels::dueling(world, p) {
        return Ok(());
    }
    if world.player(p).mob.busy {
        return actions::reset_path(world, p);
    }
    // Nothing dropped behind a trade's or a duel's screens (ItemDropHandler.java:30-33).
    let player = world.player(p);
    if player.trade.active || (player.duel.active && !player.mob.in_combat()) {
        return Ok(());
    }
    actions::reset_all(world, p)?;
    let mut amount = if respect_drop_x { requested } else { 0 };
    let player = world.player(p);
    if inventory_slot < -1 || inventory_slot >= player.inventory.len() as i32 {
        let name = world.player_name(p);
        world.log(&format!(
            "player {name} suspicious for item drop item inventorySlot < -1 or inventorySlot >= inv size"
        ));
        return Ok(());
    }
    let mut tempitem: Option<ItemRef> = None;
    if inventory_slot == -1 && player.profile.equipment_tab && world.config.custom.want_equipment_tab {
        let slot = items::equipment_slot_of(player, real_index);
        if slot != -1 {
            tempitem = player.equipment[slot as usize].clone();
        }
    } else if inventory_slot != -1 {
        tempitem = Some(player.inventory.get(inventory_slot as usize)?.clone());
    }
    let Some(tempitem) = tempitem else { return Ok(()) };
    if !respect_drop_x {
        amount = tempitem.amount();
    }
    if tempitem.id() == NOTHING {
        return Ok(());
    }
    if amount <= 0 {
        return Ok(());
    }
    if tempitem.noted() && !world.config.bank.want_bank_notes {
        items::message(world, p, "Notes have been disabled; you cannot drop them anymore.")?;
        return items::message(world, p, "You may either deposit it in the bank or sell to a shop instead.");
    }
    if tempitem.id() > player.profile.max_item_id {
        items::message(world, p, "You don't even know what that is...!")?;
        return items::message(world, p, "Definitely update your client before trying to drop that item.");
    }
    if inventory_slot != -1 {
        amount = amount.min(items::count_id(player, tempitem.id(), tempitem.noted()));
    }
    // The amount the drop goes for, which the plugin checks again.
    let item = Item::new(tempitem.id(), amount, tempitem.noted(), false);
    let player = world.player_mut(p);
    player.drop_item_index = inventory_slot;
    player.drop_item_event = Some(item);
    if player.walk_queue.is_empty() {
        run_drop_event(world, p, inventory_slot != -1)?;
    }
    Ok(())
}

/// `Mob.runDropEvent` (Mob.java:1228-1237): the waiting drop handed to `DropObj` and forgotten. A drop run by the
/// walk's reset counts as from the inventory whatever its source.
pub fn run_drop_event(world: &mut GameWorld, p: PlayerId, from_inventory: bool) -> Result<(), Fault> {
    let player = world.player_mut(p);
    let item = player.drop_item_event.take();
    let index = std::mem::replace(&mut player.drop_item_index, -1);
    let Some(item) = item else { return Ok(()) };
    let data = [Datum::Int(index), Datum::Item(item), Datum::Bool(from_inventory)];
    world.dispatch(&Trigger { kind: TriggerKind::DropObj, player: p, data: &data })?;
    Ok(())
}

/// `ItemActionHandler.process` (handlers/ItemActionHandler.java:21-94): the slot, the amount, the worn item's id for
/// slot -1, the command's index. Only a custom client's slot -1 names a worn item (:45); any other's finds nothing
/// in the inventory (Inventory.java:564-566).
pub fn command(world: &mut GameWorld, p: PlayerId, c: &inbound::ItemCommand, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    let (mut idx, amount, real_index, command_index) = (c.index, c.amount, c.real_index, c.command_index);
    let player = world.player(p);
    if idx < -1 {
        let name = world.player_name(p);
        world.log(&format!("player {name} suspicious for item idx < -1"));
        return Ok(());
    }
    if idx >= player.inventory.len() as i32 {
        return Ok(());
    }
    if idx == -1 && !player.profile.equipment_tab {
        return Ok(());
    }
    let tempitem: Option<ItemRef> = if idx == -1 {
        // The item a worn one's id names (Equipment.searchEquipmentForItem).
        idx = real_index;
        let slot = items::equipment_slot_of(player, idx);
        if slot != -1 { player.equipment[slot as usize].clone() } else { None }
    } else {
        Some(player.inventory.get(idx as usize)?.clone())
    };
    let Some(tempitem) = tempitem.filter(|t| t.id() != NOTHING) else { return Ok(()) };
    let item = if amount > 1 { Item::new(tempitem.id(), amount, false, false) } else { tempitem.clone() };
    let def = items::def(world, item.id());
    let command = def
        .and_then(|d| d.command.as_ref())
        .and_then(|commands| usize::try_from(command_index).ok().and_then(|i| commands.get(i)))
        .cloned();
    let (Some(def), Some(command)) = (def, command) else {
        let name = world.player_name(p);
        world.log(&format!("player {name} suspicious for item action item null or null item def"));
        return Ok(());
    };
    if def.is_members_only && !world.config.game.member_world {
        return items::message(world, p, "You need to be a member to use this object");
    }
    if player.mob.in_combat() {
        return items::message(world, p, "You can't do that whilst you are fighting");
    }
    if player.mob.busy {
        return Ok(());
    }
    actions::reset_all_but(world, p, false, false)?;
    // The walk goes on, but its action no longer runs on arrival.
    if let Some(id) = world.player(p).walk_to_action.as_ref().map(|a| a.id()) {
        walk_to_action::finish_execution(world, p, id);
        world.set_walk_to_action(p, None);
    }
    // A note's option is refused as a use of a note is, a deliberate deviation (design §2, D-noted-inventory-option).
    if tempitem.noted() {
        return items::message(world, p, "Nothing interesting happens");
    }
    let data = [Datum::Int(idx), Datum::Item(item), Datum::Text(command)];
    world.dispatch(&Trigger { kind: TriggerKind::OpInv, player: p, data: &data })?;
    Ok(())
}
