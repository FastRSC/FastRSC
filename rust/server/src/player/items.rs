//! A player's inventory, bank and equipment as upstream's containers change them, each change with the packets it
//! sends (model/container/Inventory.java, Bank.java, Equipment.java); `fastrsc.server.player.Items`. Item identity
//! is object identity, as upstream's unique item ids make it.
//!
//! Each change writes its line in the audit log, where the world logs movements; the game log's rows of a change are
//! the store's, which this engine keeps none of.

use super::wield;
use crate::audit::audit_log::{self, BANK, EQUIPMENT, INVENTORY};
use crate::content::ItemSource;
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::player::player::{EQUIPMENT_SLOTS, INVENTORY_SIZE};
use crate::model::player::{Item, ItemList, ItemRef};
use crate::model::{GameWorld, ItemId, Player, PlayerId};
use crate::not_built;
use crate::protocol::outbound::{self, Outbound};
use fastrsc_world::config::ServerConfig;
use fastrsc_world::defs::ItemDef;
use std::rc::Rc;

/// `ItemId.maxCustom`, the bank size of a members world with custom banks (ItemId.java:1661).
const MAX_CUSTOM: i32 = 1592;
/// `AppearanceId.SLOT_MORPHING_RING`.
const MORPHING_RING: i32 = 13;

/// `ItemDefinition.isNoteable` (ItemDefinition.java:470).
pub fn noteable(d: &ItemDef) -> bool {
    !d.is_stackable && (!d.is_untradable || d.is_noteable)
}

/// Whether the item `id`, of definition `d`, is one a container may be given: defined, within `restrict_item_id`
/// (-1 for none) and within `max_item_id`, the items the player's client knows.
pub fn known(d: Option<&ItemDef>, id: i32, restrict_item_id: i32, max_item_id: i32) -> bool {
    d.is_some() && (restrict_item_id < 0 || id <= restrict_item_id) && id <= max_item_id
}

fn tab(world: &GameWorld) -> bool {
    world.config.custom.want_equipment_tab
}

pub fn def(world: &GameWorld, id: i32) -> Option<&ItemDef> {
    world.image.definitions.item(id)
}

/// A definition dereferenced: a null for an id outside the list.
pub fn def_of(world: &GameWorld, id: i32) -> Result<&ItemDef, Fault> {
    def(world, id).ok_or_else(Fault::null_pointer)
}

fn name_of(world: &GameWorld, id: i32) -> Result<String, Fault> {
    def_of(world, id)?.name.clone().ok_or_else(Fault::null_pointer)
}

/// `def.name()` in a string concatenation: "null" for none.
pub fn name(d: &ItemDef) -> &str {
    d.name.as_deref().unwrap_or("null")
}

/// Whether two handles are one item object.
pub fn same(a: &ItemRef, b: &ItemRef) -> bool {
    Rc::ptr_eq(a, b)
}

/// `Player.send`.
pub fn send(world: &mut GameWorld, p: PlayerId, packet: impl Into<Outbound>) -> Result<(), Fault> {
    world.player_mut(p).send(&packet.into())
}

/// `Player.message`: a QUEST-less game message, type 0 (Player.java).
pub fn message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    send(world, p, outbound::ServerMessage { icon: 0, r#type: 0, message: text.to_string() })
}

/// `playerServerMessage(MessageType.QUEST, text)`: type 3. A client of 204 or below is sent "@que@" before it
/// (ActionSender.java:1255-1259), which is its generator's.
pub fn quest_message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    send(world, p, outbound::ServerMessage { icon: 0, r#type: 3, message: text.to_string() })
}

/// `ActionSender.sendSound`: members worlds only (ActionSender.java:1343-1352).
pub fn play_sound(world: &mut GameWorld, p: PlayerId, sound: &str) -> Result<(), Fault> {
    if world.config.game.member_world {
        send(world, p, outbound::PlaySound { name: sound.to_string() })?;
    }
    Ok(())
}

/// The swap at the head of `equipItem` (Equipment.java:300-322): a man puts on a chain top as its body, a woman a
/// body as its top, the one swapped for the other in the inventory or the bank first. The item to equip, or none
/// when the swap could not take it out. Only tab worlds are modelled.
fn form_fit(world: &mut GameWorld, p: PlayerId, item: ItemRef, from: ItemSource) -> Result<Option<ItemRef>, Fault> {
    let swapped = wield::form_fit_swap(world, item.id(), world.player(p).male);
    if swapped < 0 {
        return Ok(Some(item));
    }
    if !tab(world) {
        return Err(not_built::unreachable(
            "form_fitting_chainmail without want_equipment_tab is refused at a live boot (UnsupportedSettings)",
        ));
    }
    if from == ItemSource::Bank {
        // A swap the bank has no room for is refused before anything is taken, with the line for a bank too full,
        // a deliberate deviation (design §2, U176).
        if !bank_takes_swap(world, p, item.id(), swapped) {
            message(world, p, "You need more bank space to equip that.")?;
            return Ok(None);
        }
        if !bank_remove(world, p, item.id(), 1, true)? {
            return Ok(None);
        }
        if !bank_add(world, p, swapped, 1, true)? {
            return Err(not_built::unreachable(
                "the bank's room for the swapped chainmail was counted before the swap",
            ));
        }
    } else if from == ItemSource::Inventory && world.player(p).inventory.index_of(&item).is_some() {
        inventory_remove_whole(world, p, &item, true)?;
        // Into the slot the whole item taken out has left.
        let _ = inventory_add(world, p, swapped, 1, false, true)?;
    } else {
        return Ok(None);
    }
    Ok(Some(Item::new(swapped, 1, false, false)))
}

/// Whether the bank can take one `swapped` once one `taken` has gone ([`bank_remove`]: from the last stack of it):
/// a slot free, a stack of it with room, or a last stack of one, whose slot its removal frees.
fn bank_takes_swap(world: &GameWorld, p: PlayerId, taken: i32, swapped: i32) -> bool {
    let bank = &world.player(p).bank;
    if (bank.len() as i32) < max_bank_size(&world.config) {
        return true;
    }
    if bank.iter().any(|b| b.id() == swapped && b.amount() != i32::MAX) {
        return true;
    }
    bank.iter().rev().find(|b| b.id() == taken).is_some_and(|b| b.amount() == 1)
}

/// `Player.isEvent` (Player.java:2018-2020): the event group, a moderator, a developer or an admin.
fn event_rank(p: &Player) -> bool {
    p.group_id == 7 || p.is_mod() || p.group_id == 5
}

/// The item dropped at the player's feet, theirs for `ticks`, as one that left its pack for `cause`.
fn overflow(world: &mut GameWorld, p: PlayerId, id: i32, amount: i32, noted: bool, ticks: i64, cause: &'static str) {
    let (x, y) = (world.player(p).mob.x, world.player(p).mob.y);
    let g = world.drop_item(id, amount, noted, Some(p), x, y, false, ticks);
    world.left(g, p, cause);
}

/// Whom an item [`inventory_add_as`] drops for want of room has left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dropped {
    /// The player it was meant for, as an overflow (Items.java:172, :192).
    Overflow,
    /// A script's add: the player the script acts for, if any, as laid (content-api's GroundItem.java:80-86).
    Laid(Option<PlayerId>),
}

/// What [`inventory_add_as`] did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Added {
    /// Nothing: refused, or dropped to the ground.
    No,
    /// Into a new slot, or onto a stack.
    Yes,
    /// A stack filled and the rest given a slot of its own (true) or dropped (false): [`inventory_add_overflow`].
    Overflow(bool),
}

/// `Inventory.add`: onto a stack of the same id and notedness, else a new slot. An item with no definition, or past
/// `restrict_item_id`, is refused, and an event-rank player told why (Inventory.java:94-110); one past the client's
/// items, or one with no slot to take, drops at the player's feet, theirs for 150 ticks (:115-122, :154-164).
pub fn inventory_add(
    world: &mut GameWorld,
    p: PlayerId,
    id: i32,
    amount: i32,
    noted: bool,
    send: bool,
) -> Result<bool, Fault> {
    Ok(matches!(
        inventory_add_as(world, p, id, amount, noted, send, Dropped::Overflow)?,
        Added::Yes | Added::Overflow(true)
    ))
}

/// [`inventory_add`], what it drops having left whom `dropped` names, and what it did.
pub fn inventory_add_as(
    world: &mut GameWorld,
    p: PlayerId,
    id: i32,
    amount: i32,
    noted: bool,
    send: bool,
    dropped: Dropped,
) -> Result<Added, Fault> {
    if amount <= 0 {
        return Ok(Added::No);
    }
    let Some(d) = def(world, id) else {
        // The notice names the item's database id, ITEM_ID_UNASSIGNED for an item this adds anew (Item.java:21);
        // only a new item can lack a definition, one already held having had one.
        if event_rank(world.player(p)) {
            message(world, p, "Item def doesn't exist for item -1")?;
        }
        return Ok(Added::No);
    };
    let (stackable, name) = (d.is_stackable, d.name.clone());
    let restrict = world.config.game.restrict_item_id;
    if restrict >= 0 && restrict < id {
        if event_rank(world.player(p)) {
            message(world, p, &format!("World doesn't allow itemid {id}; only allows up to {restrict}"))?;
        }
        return Ok(Added::No);
    }
    let name = || name.clone().ok_or_else(Fault::null_pointer);
    if world.player(p).profile.max_item_id < id {
        message(world, p, &format!("Your client could not receive {}, it drops to the ground!", name()?))?;
        dropped_at_feet(world, p, id, amount, noted, dropped);
        return Ok(Added::No);
    }
    let mut stack: Option<(usize, ItemRef)> = None;
    if stackable || noted {
        stack = world
            .player(p)
            .inventory
            .iter()
            .enumerate()
            .find(|(_, i)| i.id() == id && i.noted() == noted && i.amount() != i32::MAX)
            .map(|(index, i)| (index, i.clone()));
    }
    let Some((index, stack)) = stack else {
        if world.player(p).inventory.len() >= INVENTORY_SIZE {
            // Inventory.java:154-164: to the player's tile, theirs for 150 ticks.
            if world.config.custom.message_full_inventory {
                message(world, p, &format!("Your Inventory is full, the {} drops to the ground!", name()?))?;
            }
            dropped_at_feet(world, p, id, amount, noted, dropped);
            return Ok(Added::No);
        }
        world.player_mut(p).inventory.push(Item::new(id, amount, noted, false));
        world.audit_moved(p, INVENTORY, id, noted, i64::from(amount));
        if send {
            let last = world.player(p).inventory.len() - 1;
            send_inventory_update_item(world, p, last)?;
        }
        return Ok(Added::Yes);
    };
    if i32::MAX - stack.amount() >= amount {
        stack.set_amount(stack.amount() + amount);
        world.audit_moved(p, INVENTORY, id, noted, i64::from(amount));
        if send {
            send_inventory_update_item(world, p, index)?;
        }
        return Ok(Added::Yes);
    }
    Ok(Added::Overflow(inventory_add_overflow(world, p, index, amount)?))
}

/// What [`inventory_add_as`] has no room for, at the player's feet for 150 ticks.
fn dropped_at_feet(world: &mut GameWorld, p: PlayerId, id: i32, amount: i32, noted: bool, dropped: Dropped) {
    match dropped {
        Dropped::Overflow => overflow(world, p, id, amount, noted, 150, audit_log::OVERFLOW),
        Dropped::Laid(acting) => {
            let (x, y) = (world.player(p).mob.x, world.player(p).mob.y);
            let g = world.drop_item(id, amount, noted, Some(p), x, y, false, 150);
            if let Some(acting) = acting {
                world.left(g, acting, audit_log::LAID);
            }
        }
    }
}

/// The stack at `index` cannot take all of `amount`, so it is filled and a second stack opened with the rest, both
/// slots sent whether or not the add sends. With no slot for the second stack the rest drops at the player's feet,
/// theirs for 150 ticks, noted as the stack is, and the add answers false; the stack is filled either way,
/// a deliberate deviation (design §2, U164).
pub fn inventory_add_overflow(world: &mut GameWorld, p: PlayerId, index: usize, amount: i32) -> Result<bool, Fault> {
    let stack = world.player(p).inventory.get(index)?.clone();
    let rest = amount - (i32::MAX - stack.amount());
    world.audit_moved(p, INVENTORY, stack.id(), stack.noted(), i64::from(i32::MAX) - i64::from(stack.amount()));
    stack.set_amount(i32::MAX);
    if world.player(p).inventory.len() >= INVENTORY_SIZE {
        send_inventory_update_item(world, p, index)?;
        if world.config.custom.message_full_inventory {
            let name = name_of(world, stack.id())?;
            message(world, p, &format!("Your Inventory is full, the {name} drops to the ground!"))?;
        }
        overflow(world, p, stack.id(), rest, stack.noted(), 150, audit_log::OVERFLOW);
        return Ok(false);
    }
    world.player_mut(p).inventory.push(Item::new(stack.id(), rest, stack.noted(), false));
    world.audit_moved(p, INVENTORY, stack.id(), stack.noted(), i64::from(rest));
    send_inventory_update_item(world, p, index)?;
    let last = world.player(p).inventory.len() - 1;
    send_inventory_update_item(world, p, last)?;
    Ok(true)
}

/// `Player.groundItemTake` (Player.java:3864-3884): into the inventory if it has room and the item is still there.
/// The `npcdrop` mark the taken item gets is read off no inventory item.
pub fn ground_item_take(world: &mut GameWorld, p: PlayerId, g: ItemId) -> Result<bool, Fault> {
    let item = world.ground.get(g);
    let (id, amount, noted, removed) = (item.id, item.amount, item.noted, item.removed);
    let free = INVENTORY_SIZE as i32 - world.player(p).inventory.len() as i32;
    if free < required_inventory_slots(world, p, id, amount, noted) {
        return Ok(false);
    }
    if removed {
        return Ok(false);
    }
    world.unregister_item(g);
    play_sound(world, p, "takeobject")?;
    let _ = inventory_add(world, p, id, amount, noted, true)?;
    world.took(p, g);
    // The game log's line names the item, so one with no definition throws here.
    let name = name(def_of(world, id)?).to_string();
    let player = world.player(p);
    let line = format!("{} picked up {name} x{amount} at ({}, {})", player.username, player.mob.x, player.mob.y);
    world.game_log(crate::persist::game_log_row::Table::GenericLogs, Some(p), None, &[&line]);
    Ok(true)
}

/// `DropObject.batchDrop`'s first pass (DropObject.java:18-96), what `Default.onDropObj` runs: the inventory item at
/// the slot if it is still the dropped one, else the last of its id and notedness; one of it, or as much of a stack
/// as is dropped, taken off and laid on the player's tile for 300 ticks, owned by the player. From the equipment
/// tab, the whole worn item. False when more is left to drop, which upstream drops a tick at a time
/// (DropObject.java:97-101).
pub fn drop_object(
    world: &mut GameWorld,
    p: PlayerId,
    inv_index: i32,
    item: &ItemRef,
    from_inventory: bool,
) -> Result<bool, Fault> {
    if !from_inventory {
        let slot = equipment_slot_of(world.player(p), item.id());
        if slot == -1 {
            message(world, p, "You don't have the entered amount to drop")?;
            return Ok(true);
        }
        let worn = world.player(p).equipment[slot as usize].clone().ok_or_else(Fault::null_pointer)?;
        let removing = worn.amount();
        // The whole of the item just found worn, as DropObject.java:66 takes it.
        let _ = equipment_remove(world, p, &worn, removing, true)?;
        world_entry::send_equipment_stats(world, p)?;
        let d = def_of(world, worn.id())?;
        let (pos, appearance, name) = (d.worn_item_index, d.appearance_id, d.name.clone());
        if pos < 12 || pos == MORPHING_RING && known_appearance(appearance) {
            let sprite = sprite(world.player(p), pos);
            update_worn_items(world, p, pos, sprite, 0, false)?;
        }
        player_drop(world, p, worn.id(), removing, worn.noted());
        play_sound(world, p, "dropobject")?;
        if world.config.custom.batch_progression && item.amount() > 1 && removing == 1 {
            let name = name.ok_or_else(Fault::null_pointer)?;
            message(world, p, &format!("Dropping {}/{} {name}", item.amount(), item.amount()))?;
        }
        return Ok(true);
    }
    let mut amount_to_drop = item.amount();
    let total_to_drop = item.amount();
    let mut found: Option<ItemRef> = None;
    let inventory = &world.player(p).inventory;
    if inv_index >= 0 && (inv_index as usize) < inventory.len() {
        let at = inventory.get(inv_index as usize)?;
        if at.id() == item.id() && at.noted() == item.noted() {
            found = Some(at.clone());
        }
    }
    if found.is_none() {
        let last = last_index_by_id(world.player(p), item.id(), item.noted());
        if last != -1 {
            found = Some(inventory.get(last as usize)?.clone());
        }
    }
    let Some(found) = found else {
        message(world, p, "You don't have the entered amount to drop")?;
        return Ok(true);
    };
    let removing = if found.amount() > 1 { amount_to_drop.min(found.amount()) } else { 1 };
    // CarriedItems.remove of this very item (its item id): the whole of it, or part of its stack.
    if found.amount() > removing {
        found.set_amount(found.amount() - removing);
        world.audit_moved(p, INVENTORY, found.id(), found.noted(), -i64::from(removing));
        let index = index_of(&world.player(p).inventory, &found)?;
        send_inventory_update_item(world, p, index)?;
    } else {
        inventory_remove_whole(world, p, &found, true)?;
    }
    amount_to_drop -= removing;
    player_drop(world, p, found.id(), removing, found.noted());
    play_sound(world, p, "dropobject")?;
    if world.config.custom.batch_progression && total_to_drop > 1 && removing == 1 {
        let name = name_of(world, found.id())?;
        message(world, p, &format!("Dropping {}/{total_to_drop} {name}", total_to_drop - amount_to_drop))?;
    }
    Ok(amount_to_drop <= 0)
}

/// A player's drop: on its tile for 300 ticks, its own.
fn player_drop(world: &mut GameWorld, p: PlayerId, id: i32, amount: i32, noted: bool) {
    overflow(world, p, id, amount, noted, 300, audit_log::DROP);
}

/// `item` put back at `index` of an inventory with a slot for it, the whole inventory sent: what an auction house
/// operation held aside, returned to where it was.
pub fn inventory_put(world: &mut GameWorld, p: PlayerId, index: usize, item: ItemRef) -> Result<(), Fault> {
    let (id, noted, amount) = (item.id(), item.noted(), item.amount());
    world.player_mut(p).inventory.add(index, item)?;
    world.audit_moved(p, INVENTORY, id, noted, i64::from(amount));
    world_entry::send_inventory(world, p)
}

/// `Inventory.getRequiredSlots` (Inventory.java:720-747).
pub fn required_inventory_slots(world: &GameWorld, p: PlayerId, id: i32, amount: i32, noted: bool) -> i32 {
    let max_stack = i32::MAX;
    let Some(d) = def(world, id) else { return max_stack };
    if !d.is_stackable && !noted {
        return amount;
    }
    for i in world.player(p).inventory.iter() {
        if i.id() == id && i.noted() == noted && i.amount() != max_stack {
            return i32::from(amount > max_stack - i.amount());
        }
    }
    1
}

/// `ActionSender.sendInventoryUpdateItem` (ActionSender.java:1825-1847): the whole inventory to a client with no
/// slot updates.
pub fn send_inventory_update_item(world: &mut GameWorld, p: PlayerId, slot: usize) -> Result<(), Fault> {
    let player = world.player(p);
    if !player.profile.inventory_slot_updates {
        return world_entry::send_inventory(world, p);
    }
    let item = world_entry::shown(world, player, player.inventory.get(slot)?)?;
    send(world, p, outbound::InventoryUpdateItem { slot: slot as i32, item })
}

/// `ActionSender.sendRemoveItem` (ActionSender.java:1329-1338): the whole inventory to a client with no slot
/// updates.
pub fn send_remove_item(world: &mut GameWorld, p: PlayerId, slot: usize) -> Result<(), Fault> {
    if !world.player(p).profile.inventory_slot_updates {
        return world_entry::send_inventory(world, p);
    }
    send(world, p, outbound::InventoryRemoveItem { slot: slot as i32 })
}

/// `Inventory.remove(item, send)` for one inventory item, the whole of it: a worn item is taken off first
/// (Inventory.java:234-341).
pub fn inventory_remove_whole(world: &mut GameWorld, p: PlayerId, item: &ItemRef, send: bool) -> Result<(), Fault> {
    let index = index_of(&world.player(p).inventory, item)?;
    let d = def_of(world, item.id())?;
    if !(d.is_stackable || item.noted()) && item.wielded() {
        // Inventory.java:315 goes on whatever the unequip answers.
        let _ = unequip(world, p, item, ItemSource::Inventory, true, false)?;
    }
    world.player_mut(p).inventory.remove(index)?;
    world.audit_moved(p, INVENTORY, item.id(), item.noted(), -i64::from(item.amount()));
    if send {
        send_remove_item(world, p, index)?;
    }
    Ok(())
}

/// `Inventory.remove` of that very item (its item id), `amount` of it, sent (Inventory.java:234-341): part of a
/// stack updated, else the whole item gone, a worn one taken off first.
pub fn remove_inventory_item(world: &mut GameWorld, p: PlayerId, item: &ItemRef, amount: i32) -> Result<(), Fault> {
    let d = def_of(world, item.id())?;
    if (d.is_stackable || item.noted()) && item.amount() > amount {
        item.set_amount(item.amount() - amount);
        world.audit_moved(p, INVENTORY, item.id(), item.noted(), -i64::from(amount));
        let index = index_of(&world.player(p).inventory, item)?;
        send_inventory_update_item(world, p, index)
    } else {
        inventory_remove_whole(world, p, item, true)
    }
}

/// `Inventory.remove(item, send)` (Inventory.java:234-340): from the last slot back to the one holding that very
/// item, then on through the earlier slots of its id and notedness while the amount is not met; a whole stack or
/// item sent as removed, a part as updated (when `send`), a single item taken off first if worn. One more than the
/// last slot it took from, which callers only compare with -1; -1, with what it took on the way gone, when the item
/// is not there or the slots run out. `taken` is told each slot's loss once its line is in the audit log: the id, the
/// notedness, the amount.
pub fn inventory_remove(
    world: &mut GameWorld,
    p: PlayerId,
    item: &ItemRef,
    amount: i32,
    send: bool,
    taken: &mut dyn FnMut(&mut GameWorld, i32, bool, i32),
) -> Result<i64, Fault> {
    let (id, noted) = (item.id(), item.noted());
    let mut going = false;
    let mut left = amount;
    let mut index = world.player(p).inventory.len();
    while index > 0 {
        index -= 1;
        let at = world.player(p).inventory.get(index)?.clone();
        if if going { at.id() != id || at.noted() != noted } else { !Rc::ptr_eq(&at, item) } {
            continue;
        }
        let Some(d) = def(world, at.id()) else { continue };
        if (d.is_stackable || at.noted()) && at.amount() > left {
            at.set_amount(at.amount().wrapping_sub(left));
            world.audit_moved(p, INVENTORY, at.id(), at.noted(), -i64::from(left));
            taken(world, at.id(), at.noted(), left);
            left = 0;
            if send {
                send_inventory_update_item(world, p, index)?;
            }
            going = false;
        } else {
            left = left.wrapping_sub(at.amount());
            inventory_remove_whole(world, p, &at, send)?;
            taken(world, at.id(), at.noted(), at.amount());
            going = left > 0;
        }
        if !going {
            return Ok(index as i64 + 1);
        }
    }
    Ok(-1)
}

/// `CarriedItems.remove(item, send)` for one item (CarriedItems.java:98-124): the last inventory slot of the id with
/// that notedness while the inventory holds enough of it, else the first equipment slot of the id; false, and
/// nothing taken, when neither holds enough. The inventory's `Inventory.remove` (Inventory.java:234-341) takes it
/// from that slot and then the earlier ones of the id, a whole stack or item sent as removed, a part as updated
/// (when `send`); a single item taken off first if worn. The equipment's sends either way.
pub fn carried_remove(
    world: &mut GameWorld,
    p: PlayerId,
    id: i32,
    amount: i32,
    noted: bool,
    send: bool,
) -> Result<bool, Fault> {
    let idx = last_index_by_id(world.player(p), id, noted);
    if idx != -1 && count_id(world.player(p), id, noted) >= amount {
        let inv = world.player(p).inventory.get(idx as usize)?.clone();
        if def(world, inv.id()).is_none() {
            return Ok(false);
        }
        return Ok(inventory_remove(world, p, &inv, amount, send, &mut |_, _, _, _| {})? != -1);
    }
    if !tab(world) {
        return Ok(false);
    }
    let slot = equipment_slot_of(world.player(p), id);
    if slot == -1 {
        return Ok(false);
    }
    let worn = world.player(p).equipment[slot as usize].clone().ok_or_else(Fault::null_pointer)?;
    match def(world, worn.id()) {
        None => return Ok(false),
        Some(d) if d.is_stackable && worn.amount() < amount => return Ok(false),
        Some(_) => {}
    }
    // More than 1 of a worn item that does not stack is refused (CarriedItems.java:118-121, Equipment.java:127-128).
    Ok(equipment_remove(world, p, &worn, amount, true)? != -1)
}

/// `Equipment.searchEquipmentForItem` (Equipment.java:565-575): the first slot holding the id, -1 for none.
pub fn equipment_slot_of(p: &Player, id: i32) -> i32 {
    (0..EQUIPMENT_SLOTS).find(|&slot| p.equipment[slot].as_ref().is_some_and(|i| i.id() == id)).map_or(-1, |s| s as i32)
}

fn index_of(l: &ItemList, item: &ItemRef) -> Result<usize, Fault> {
    l.index_of(item).ok_or_else(|| Fault::illegal_state("item not in the container"))
}

/// `CertUtil.isCert`'s certificates (CertUtil.java:7-23): ores, bars, fish, logs, and the bone, root and potion
/// ones.
pub fn is_cert(id: i32) -> bool {
    (517..=521).contains(&id)
        || (528..=536).contains(&id)
        || (628..=631).contains(&id)
        || (711..=713).contains(&id)
        || (1270..=1275).contains(&id)
}

/// `Inventory.countId(id, Optional.of(noted))` (Inventory.java:593-606), capped at `Integer.MAX_VALUE`.
pub fn count_id(p: &Player, id: i32, noted: bool) -> i32 {
    let mut total = 0i32;
    for i in p.inventory.iter() {
        if i.id() == id && i.noted() == noted {
            if i.amount() > i32::MAX - total {
                return i32::MAX;
            }
            total += i.amount();
        }
    }
    total
}

/// `Inventory.getLastIndexById(id, Optional.of(noted))` (Inventory.java:628-638).
pub fn last_index_by_id(p: &Player, id: i32, noted: bool) -> i32 {
    p.inventory.iter().rposition(|i| i.id() == id && i.noted() == noted).map_or(-1, |i| i as i32)
}

/// `World.maxBankSize` (World.java:147).
pub fn max_bank_size(config: &ServerConfig) -> i32 {
    if config.game.member_world { if config.bank.want_custom_banks { MAX_CUSTOM } else { 192 } } else { 48 }
}

/// `Bank.add`: onto the first stack of the id, notes never kept.
pub fn bank_add(world: &mut GameWorld, p: PlayerId, id: i32, amount: i32, send: bool) -> Result<bool, Fault> {
    if amount <= 0 {
        return Ok(false);
    }
    let stack = world
        .player(p)
        .bank
        .iter()
        .enumerate()
        .find(|(_, b)| b.id() == id && b.amount() != i32::MAX)
        .map(|(index, b)| (index, b.clone()));
    let Some((index, stack)) = stack else {
        if world.player(p).bank.len() as i32 >= max_bank_size(&world.config) {
            return Ok(false);
        }
        let added = Item::new(id, amount, false, false);
        world.player_mut(p).bank.push(added.clone());
        world.audit_moved(p, BANK, id, false, i64::from(amount));
        if send {
            let last = world.player(p).bank.len() - 1;
            update_bank_item(world, p, last, &added, amount)?;
        }
        return Ok(true);
    };
    if i32::MAX - stack.amount() >= amount {
        stack.set_amount(stack.amount() + amount);
        world.audit_moved(p, BANK, id, false, i64::from(amount));
        if send {
            update_bank_item(world, p, index, &stack, stack.amount())?;
        }
        return Ok(true);
    }
    // Bank.java:110-128: the stack filled and a second opened with the rest, whatever the bank's size.
    let rest = amount - (i32::MAX - stack.amount());
    world.audit_moved(p, BANK, id, false, i64::from(i32::MAX) - i64::from(stack.amount()));
    stack.set_amount(i32::MAX);
    let second = Item::new(id, rest, false, false);
    world.player_mut(p).bank.push(second.clone());
    world.audit_moved(p, BANK, id, false, i64::from(rest));
    if send {
        update_bank_item(world, p, index, &stack, i32::MAX)?;
        let last = world.player(p).bank.len() - 1;
        update_bank_item(world, p, last, &second, rest)?;
    }
    Ok(true)
}

/// `Bank.remove(id, amount, send)`: from the last stack of the id.
pub fn bank_remove(world: &mut GameWorld, p: PlayerId, id: i32, amount: i32, send: bool) -> Result<bool, Fault> {
    let Some(i) = world.player(p).bank.iter().rposition(|b| b.id() == id) else { return Ok(false) };
    bank_remove_at(world, p, i, amount, send)?;
    Ok(true)
}

/// `amount` of the bank's slot `slot` taken, as [`bank_remove`] takes it from the stack it finds: the stack
/// lowered, or the slot emptied.
pub fn bank_remove_at(world: &mut GameWorld, p: PlayerId, slot: usize, amount: i32, send: bool) -> Result<(), Fault> {
    let b = world.player(p).bank.get(slot)?.clone();
    let take = amount.min(b.amount());
    world.audit_moved(p, BANK, b.id(), false, -i64::from(take));
    if take == b.amount() {
        world.player_mut(p).bank.remove(slot)?;
        if send {
            update_bank_item(world, p, slot, &b, 0)?;
        }
    } else {
        b.set_amount(b.amount() - take);
        if send {
            update_bank_item(world, p, slot, &b, b.amount())?;
        }
    }
    Ok(())
}

/// Whether the bank can take `id` as [`bank_add`] would: a stack of it with room, or a free slot.
pub fn bank_takes(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    let bank = &world.player(p).bank;
    bank.iter().any(|b| b.id() == id && b.amount() != i32::MAX) || (bank.len() as i32) < max_bank_size(&world.config)
}

/// Whether the inventory takes `amount` of `id` as [`inventory_add`] would, leaving nothing on the ground and
/// refusing nothing: a known item within `restrict_item_id` and the client's items, and its slots free.
pub fn inventory_takes(world: &GameWorld, p: PlayerId, id: i32, amount: i32, noted: bool) -> bool {
    let player = world.player(p);
    if !known(def(world, id), id, world.config.game.restrict_item_id, player.profile.max_item_id) {
        return false;
    }
    INVENTORY_SIZE as i32 - player.inventory.len() as i32 >= required_inventory_slots(world, p, id, amount, noted)
}

/// `ActionSender.updateBankItem` (ActionSender.java:1996-2011), the whole bank after it on a custom-bank world.
fn update_bank_item(world: &mut GameWorld, p: PlayerId, slot: usize, item: &ItemRef, amount: i32) -> Result<(), Fault> {
    let shown = world.player(p).profile.max_bank_shown();
    if slot as i64 >= i64::from(shown) {
        return Ok(());
    }
    send(world, p, outbound::BankUpdate { slot: slot as i32, id: item.id(), amount })?;
    shown_after_removal(world, p, shown, amount)?;
    if world.config.bank.want_custom_banks && world.player(p).profile.whole_bank_after_update {
        show_bank(world, p)?;
    }
    Ok(())
}

/// A client shown its bank's first `shown` items is told of none past them, and when a removal from among them brings
/// the first one past them into its slots, it is told of that one, so each slot it shows holds the item the bank
/// holds there. A deliberate deviation (design §2, U258).
fn shown_after_removal(world: &mut GameWorld, p: PlayerId, shown: i32, amount: i32) -> Result<(), Fault> {
    if amount == 0 && world.player(p).bank.len() as i64 >= i64::from(shown) {
        let at = shown as usize - 1;
        let next = world.player(p).bank.get(at)?.clone();
        send(world, p, outbound::BankUpdate { slot: shown - 1, id: next.id(), amount: next.amount() })?;
    }
    Ok(())
}

/// `handleBankSwap` (InterfaceOptionHandler.java:100-110): `Bank.swap`, and both slots shown again.
pub fn bank_swap(world: &mut GameWorld, p: PlayerId, slot: i32, to: i32) -> Result<(), Fault> {
    if swap(&mut world.player_mut(p).bank, slot, to)? {
        for at in [slot as usize, to as usize] {
            let item = world.player(p).bank.get(at)?.clone();
            update_bank_item(world, p, at, &item, item.amount())?;
        }
    }
    Ok(())
}

/// `handleBankInsert` (InterfaceOptionHandler.java:112-118): `Bank.insert`, and the bank shown again.
pub fn bank_insert(world: &mut GameWorld, p: PlayerId, slot: i32, to: i32) -> Result<(), Fault> {
    if insert(&mut world.player_mut(p).bank, slot, to)? {
        show_bank(world, p)?;
    }
    Ok(())
}

/// `Inventory.swap` (Inventory.java:347-369), the inventory sent when it swapped. The custom client's inventory
/// insert option runs this one (InterfaceOptionHandler.java:120-125).
pub fn inventory_swap(world: &mut GameWorld, p: PlayerId, slot: i32, to: i32) -> Result<(), Fault> {
    if swap(&mut world.player_mut(p).inventory, slot, to)? {
        world_entry::send_inventory(world, p)?;
    }
    Ok(())
}

/// `Inventory.insert` (Inventory.java:372-421), then the inventory sent either way: what the custom client's
/// inventory swap option runs (InterfaceOptionHandler.java:127-133).
pub fn inventory_insert(world: &mut GameWorld, p: PlayerId, slot: i32, to: i32) -> Result<(), Fault> {
    let _ = insert(&mut world.player_mut(p).inventory, slot, to)?;
    world_entry::send_inventory(world, p)
}

fn in_range(list: &ItemList, slot: i32, to: i32) -> bool {
    !(slot < 0 || to < 0 || slot == to || slot as usize >= list.len() || to as usize >= list.len())
}

/// `Bank.swap` and `Inventory.swap`: two distinct slots in range trade places.
pub fn swap(list: &mut ItemList, slot: i32, to: i32) -> Result<bool, Fault> {
    if !in_range(list, slot, to) {
        return Ok(false);
    }
    let a = list.get(slot as usize)?.clone();
    let b = list.get(to as usize)?.clone();
    list.set(slot as usize, b)?;
    list.set(to as usize, a)?;
    Ok(true)
}

/// `Bank.insert` and `Inventory.insert` (Bank.java:339-393): the item taken out of its slot and put in at `to`, the
/// items between shifting one towards the hole it left; then every slot set from the new order.
pub fn insert(list: &mut ItemList, slot: i32, to: i32) -> Result<bool, Fault> {
    if !in_range(list, slot, to) {
        return Ok(false);
    }
    let mut order: Vec<ItemRef> = list.iter().cloned().collect();
    let item = order.remove(slot as usize);
    order.insert(to as usize, item);
    for (i, item) in order.into_iter().enumerate() {
        list.set(i, item)?;
    }
    Ok(true)
}

/// `ActionSender.showBank` (ActionSender.java:1884-1911): a client with pages is warned of a bank past them, and
/// each id is sent as `getSafeItemId` gives it.
pub fn show_bank(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let bank: Vec<ItemRef> = world.player(p).bank.iter().cloned().collect();
    show_bank_of(world, p, &bank)
}

/// `ActionSender.showBankOther` (ActionSender.java:1913-1941): `showBank`'s screen over the items given.
pub fn show_bank_of(world: &mut GameWorld, p: PlayerId, bank: &[ItemRef]) -> Result<(), Fault> {
    let stored = bank.len();
    if world.player(p).profile.bank_display_limit {
        let members = world.config.game.member_world;
        if members && stored > 192 || !members && stored > 48 {
            message(world, p, "Warning: Unable to display all items in bank!")?;
        }
        if stored > 192 - 48 && max_bank_size(&world.config) > 192 {
            message(
                world,
                p,
                "Warning: Bank is unauthentically large. Deposited items may not be visible to be withdrawn!",
            )?;
        }
    }
    let open = bank_open(world, p, bank)?;
    send(world, p, open)
}

/// [`show_bank_of`]'s packet: the first of the items the client can be shown (design §2, U258).
pub fn bank_open(world: &GameWorld, p: PlayerId, bank: &[ItemRef]) -> Result<outbound::BankOpen, Fault> {
    let player = world.player(p);
    let shown = bank.len().min(usize::try_from(player.profile.max_bank_shown()).unwrap_or(usize::MAX));
    let mut items = Vec::with_capacity(shown);
    for b in &bank[..shown] {
        items.push(vec![world_entry::safe_item_id(world, player, b.id(), b.noted())?, b.amount()]);
    }
    Ok(outbound::BankOpen { max_bank_size: max_bank_size(&world.config), items })
}

/// `Equipment.hasEquipped` (Equipment.java:599-611).
pub fn has_equipped(world: &GameWorld, p: PlayerId, id: i32) -> bool {
    let player = world.player(p);
    if tab(world) {
        return player.equipment.iter().flatten().any(|i| i.id() == id);
    }
    player.inventory.iter().any(|i| i.id() == id && i.wielded())
}

/// `Player.getMagicPoints` (Player.java:1640-1643).
pub fn magic_points(world: &GameWorld, p: PlayerId) -> Result<i32, Fault> {
    Ok(world_entry::equipment_stats(world, world.player(p))?.magic)
}

/// `Equipment.equipItem(request, update)` (Equipment.java:294-359) from the inventory or, on tab worlds, the bank;
/// the click when `sound`.
pub fn equip(
    world: &mut GameWorld,
    p: PlayerId,
    item: &ItemRef,
    from: ItemSource,
    update: bool,
    sound: bool,
) -> Result<bool, Fault> {
    equip_skipping(world, p, item, from, update, sound, false)
}

/// As [`equip`], the quest requirements passed when `skip_quests`.
pub fn equip_skipping(
    world: &mut GameWorld,
    p: PlayerId,
    item: &ItemRef,
    from: ItemSource,
    update: bool,
    sound: bool,
    skip_quests: bool,
) -> Result<bool, Fault> {
    if item.noted() {
        return Ok(false);
    }
    let Some(item) = form_fit(world, p, item.clone(), from)? else { return Ok(false) };
    if !able_to_equip(world, p, &item, skip_quests)? {
        return Ok(false);
    }
    let done = match from {
        ItemSource::Inventory => equip_item_from_inventory(world, p, &item, update)?,
        ItemSource::Bank => equip_item_from_bank(world, p, &item, update)?,
        ItemSource::Equipment => false,
    };
    if !done {
        return Ok(false);
    }
    if sound {
        play_sound(world, p, "click")?;
    }
    let d = def_of(world, item.id())?;
    let (pos, appearance, wearable) = (d.worn_item_index, d.appearance_id, d.wearable_id);
    // morphAllowsUpdate (Equipment.java:361-377): a ring always; anything else unless a ring with an appearance is
    // worn.
    if pos == MORPHING_RING || ring_morph_allows(world, p)? {
        update_worn_items(world, p, pos, appearance, wearable, true)?;
    }
    if update {
        sent_equipment_change(world, p, pos)?;
    }
    Ok(true)
}

/// `sendEquipmentStats(player, slot)`: the stats, then on tab worlds the one slot (ActionSender.java:436-458); and
/// the appearance changed.
fn sent_equipment_change(world: &mut GameWorld, p: PlayerId, pos: i32) -> Result<(), Fault> {
    let stats = world_entry::equipment_stats(world, world.player(p))?;
    send(world, p, stats)?;
    if tab(world) {
        send_equipment_slot(world, p, pos)?;
    }
    world.player_mut(p).appearance_changed = true;
    Ok(())
}

/// `equipItemFromInventory` (Equipment.java:381-441), then the inventory sent.
fn equip_item_from_inventory(world: &mut GameWorld, p: PlayerId, item: &ItemRef, update: bool) -> Result<bool, Fault> {
    if tab(world) {
        let conflicting = conflicting(world, p, item)?;
        if (INVENTORY_SIZE as i32 - world.player(p).inventory.len() as i32 + 1) < conflicting.len() as i32 {
            message(world, p, "You need more inventory space to equip that.")?;
            return Ok(false);
        }
        let index = last_index_by_id(world.player(p), item.id(), false);
        if index < 0 {
            return Ok(false);
        }
        let to_equip = world.player(p).inventory.get(index as usize)?.clone();
        // Checked before anything moves: a slot the add would refuse is a programming bug in the item data, which
        // leaves the player as it was.
        let worn = worn_ids(world.player(p));
        let off = wield::conflicting(world, &worn, to_equip.id())?;
        if !wield::slot_takes(world, &worn, &off, to_equip.id())? {
            return Err(Fault::illegal_state(format!(
                "the slot of item {} holds an item putting it on does not take off",
                to_equip.id()
            )));
        }
        // None of these can fail: each conflicting item was read from the equipment above and comes off whole, the
        // inventory's room is counted, and the removals free the slot, two item types of one slot always
        // conflicting (ItemAffectedTypes.xml). Upstream reads none of the answers (Equipment.java:413-430).
        for worn in &conflicting {
            let _ = equipment_remove(world, p, worn, worn.amount(), update)?;
        }
        inventory_remove_whole(world, p, &to_equip, update)?;
        for worn in &conflicting {
            let id = wield::chain_body_of(world, worn.id());
            let _ = inventory_add(world, p, id, worn.amount(), false, update)?;
        }
        let copy = Item::new(to_equip.id(), to_equip.amount(), to_equip.noted(), false);
        if equipment_add(world, p, &copy)? < 0 {
            return Err(Fault::illegal_state(format!("the slot checked for item {} refused it", to_equip.id())));
        }
    } else {
        let held: Vec<ItemRef> = world.player(p).inventory.iter().cloned().collect();
        for other in held {
            if wield::affects(world, item.id(), other.id())? && other.wielded() {
                let _ = unequip(world, p, &other, ItemSource::Inventory, false, false)?;
            }
        }
        item.set_wielded(true);
    }
    if update {
        world_entry::send_inventory(world, p)?;
    }
    Ok(true)
}

/// `equipItemFromBank` (Equipment.java:445-525): conflicting gear goes to the bank, the item comes from the bank's
/// first stack of its id, then the bank is sent whole.
fn equip_item_from_bank(world: &mut GameWorld, p: PlayerId, item: &ItemRef, update: bool) -> Result<bool, Fault> {
    if !tab(world) {
        return Ok(false);
    }
    let stackable = def_of(world, item.id())?.is_stackable;
    let conflicting = conflicting(world, p, item)?;
    if max_bank_size(&world.config) - (world.player(p).bank.len() as i32) < conflicting.len() as i32 {
        message(world, p, "You need more bank space to equip that.")?;
        return Ok(false);
    }
    let Some(to_equip) = world.player(p).bank.iter().find(|b| b.id() == item.id()).cloned() else {
        return Ok(false);
    };
    // None of these can fail, as from the inventory: the stack to equip was found above and the bank's room counted
    // for what comes off (Equipment.java:481-516).
    for worn in &conflicting {
        let _ = equipment_remove(world, p, worn, worn.amount(), update)?;
    }
    if !stackable {
        let _ = bank_remove(world, p, to_equip.id(), 1, update)?;
        for worn in &conflicting {
            let id = wield::chain_body_of(world, worn.id());
            let _ = bank_add(world, p, id, worn.amount(), update)?;
        }
        // The stack found is read after the removal, which took from the last stack of the id.
        let put = if to_equip.amount() > 1 { Item::new(to_equip.id(), 1, false, false) } else { item.clone() };
        let _ = equipment_add(world, p, &put)?;
    } else {
        let amount = to_equip.amount().min(item.amount());
        let _ = bank_remove(world, p, to_equip.id(), amount, update)?;
        for worn in &conflicting {
            let _ = bank_add(world, p, worn.id(), worn.amount(), update)?;
        }
        let put = if amount != item.amount() { Item::new(item.id(), amount, false, false) } else { item.clone() };
        let _ = equipment_add(world, p, &put)?;
    }
    if update {
        show_bank(world, p)?;
    }
    Ok(true)
}

/// `gatherConflictingItems` (Equipment.java:527-541): a stack of the same id is no conflict.
fn conflicting(world: &GameWorld, p: PlayerId, item: &ItemRef) -> Result<Vec<ItemRef>, Fault> {
    let player = world.player(p);
    let mut out = Vec::new();
    for slot in wield::conflicting(world, &worn_ids(player), item.id())? {
        out.push(player.equipment[slot].clone().ok_or_else(Fault::null_pointer)?);
    }
    Ok(out)
}

/// The equipment tab's item ids by slot, -1 for an empty slot.
pub fn worn_ids(p: &Player) -> Vec<i32> {
    p.equipment.iter().map(|i| i.as_ref().map_or(-1, |i| i.id())).collect()
}

/// `Equipment.unequipItem(request, update)` (Equipment.java:161-290): to the inventory or, on tab worlds, from the
/// equipment tab to the inventory or the bank; the click when `sound`.
pub fn unequip(
    world: &mut GameWorld,
    p: PlayerId,
    item: &ItemRef,
    from: ItemSource,
    update: bool,
    sound: bool,
) -> Result<bool, Fault> {
    let d = def_of(world, item.id())?;
    let (wearable, pos, wearable_id) = (d.is_wearable, d.worn_item_index, d.wearable_id);
    if !wearable || !has_equipped(world, p, item.id()) {
        return Ok(false);
    }
    if from != ItemSource::Inventory && !tab(world) {
        return Ok(false);
    }
    match from {
        ItemSource::Inventory => {
            if wield::chain_body_of(world, item.id()) != item.id() {
                return Err(not_built::unreachable(
                    "form_fitting_chainmail without want_equipment_tab is refused at a live boot (UnsupportedSettings)",
                ));
            }
            item.set_wielded(false);
            let sprite = sprite(world.player(p), pos);
            update_worn_items(world, p, pos, sprite, wearable_id, false)?;
        }
        ItemSource::Equipment => {
            if world.player(p).inventory.len() >= INVENTORY_SIZE {
                message(world, p, "You need more inventory space to unequip that.")?;
                return Ok(false);
            }
            // The item asked for may no longer be the one worn: a remove request names the item worn when its
            // packet came, and an equip of another of the id may have run first. Nothing taken, nothing given
            // (Equipment.java:214).
            if equipment_remove(world, p, item, item.amount(), true)? == -1 {
                return Ok(false);
            }
            item.set_wielded(false);
            // A chain top comes off as its body (Equipment.java:218-226).
            let id = wield::chain_body_of(world, item.id());
            let _ = inventory_add(world, p, id, item.amount(), item.noted(), update)?;
        }
        ItemSource::Bank => {
            if world.player(p).bank.len() as i32 >= max_bank_size(&world.config) {
                message(world, p, "You need more bank space to unequip that.")?;
                return Ok(false);
            }
            // Equipment.java:241, as the inventory's.
            if equipment_remove(world, p, item, item.amount(), true)? == -1 {
                return Ok(false);
            }
            item.set_wielded(false);
            // The bank's room was checked above (Equipment.java:255).
            let id = wield::chain_body_of(world, item.id());
            let _ = bank_add(world, p, id, item.amount(), update)?;
            if update {
                show_bank(world, p)?;
            }
        }
    }
    if sound {
        play_sound(world, p, "click")?;
    }
    if update {
        sent_equipment_change(world, p, pos)?;
        world_entry::send_inventory(world, p)?;
    }
    Ok(true)
}

/// `Equipment.add` (Equipment.java:82-110): a copy of the item into its slot, or onto the stack there of the same
/// id; the slot, or -1 for an item that is not worn or a slot already taken. The sprite and the client are the
/// caller's.
pub fn equipment_add(world: &mut GameWorld, p: PlayerId, item: &ItemRef) -> Result<i32, Fault> {
    let d = def_of(world, item.id())?;
    let (slot, wearable, stackable) = (d.worn_item_index, d.is_wearable, d.is_stackable);
    if !wearable || slot < 0 || slot as usize >= EQUIPMENT_SLOTS {
        return Ok(-1);
    }
    let player = world.player_mut(p);
    match &player.equipment[slot as usize] {
        None => player.equipment[slot as usize] = Some(Item::new(item.id(), item.amount(), item.noted(), false)),
        Some(worn) if stackable && worn.id() == item.id() => worn.set_amount(worn.amount().wrapping_add(item.amount())),
        Some(_) => return Ok(-1),
    }
    world.audit_moved(p, EQUIPMENT, item.id(), item.noted(), i64::from(item.amount()));
    Ok(slot)
}

/// `Equipment.remove(item, amount, update)` (Equipment.java:116-155): part of a worn stack, or the whole worn item
/// with its sprite cleared; the equipment stats sent either way when `update`. -1, and nothing taken, for more than
/// is worn.
pub fn equipment_remove(
    world: &mut GameWorld,
    p: PlayerId,
    item: &ItemRef,
    amount: i32,
    update: bool,
) -> Result<i32, Fault> {
    let found =
        (0..EQUIPMENT_SLOTS).find(|&s| world.player(p).equipment[s].as_ref().is_some_and(|w| Rc::ptr_eq(w, item)));
    let Some(slot) = found else { return Ok(-1) };
    let d = def_of(world, item.id())?;
    let (stackable, pos, wearable_id) = (d.is_stackable, d.worn_item_index, d.wearable_id);
    if !stackable && amount > 1 {
        return Ok(-1);
    }
    if item.amount() > amount {
        item.set_amount(item.amount() - amount);
        world.audit_moved(p, EQUIPMENT, item.id(), item.noted(), -i64::from(amount));
    } else if item.amount() < amount {
        return Ok(-1);
    } else {
        world.player_mut(p).equipment[slot] = None;
        world.audit_moved(p, EQUIPMENT, item.id(), item.noted(), -i64::from(amount));
        let appearance = if pos > 4 { 0 } else { sprite(world.player(p), pos) };
        update_worn_items(world, p, pos, appearance, wearable_id, false)?;
    }
    if update {
        world_entry::send_equipment_stats(world, p)?;
    }
    Ok(slot as i32)
}

/// `updateEquipmentSlot` (ActionSender.java:1088-1105): tab worlds only.
pub fn send_equipment_slot(world: &mut GameWorld, p: PlayerId, slot: i32) -> Result<(), Fault> {
    if !tab(world) {
        return Ok(());
    }
    let worn = usize::try_from(slot).ok().and_then(|s| world.player(p).equipment.get(s)).ok_or_else(|| {
        Fault::index_out_of_bounds(format!("Index {slot} out of bounds for length {EQUIPMENT_SLOTS}"))
    })?;
    let update = match worn {
        None => outbound::EquipmentUpdate { slot, id: 0xFFFF, amount: 0 },
        Some(i) => {
            let amount = if def_of(world, i.id())?.is_stackable { i.amount() } else { 0 };
            outbound::EquipmentUpdate { slot, id: i.id(), amount }
        }
    };
    send(world, p, update)
}

/// `PlayerAppearance.getSprite` (PlayerAppearance.java:91-105).
pub fn sprite(p: &Player, pos: i32) -> i32 {
    match pos {
        0 => p.head_sprite,
        1 => p.body_sprite,
        2 => 3,
        _ => 0,
    }
}

/// `Player.updateWornItems` (Player.java:3016-3043): a metal skirt's trousers on custom-sprite worlds; a shown slot
/// only while no ring with an appearance is worn (`ringMorphAllows`, Player.java:3045-3056); the ring slot enters a
/// morph for a ring of a morph's appearance, and any other ring put on or taken off leaves one.
pub fn update_worn_items(
    world: &mut GameWorld,
    p: PlayerId,
    pos: i32,
    appearance_id: i32,
    wearable_id: i32,
    equipped: bool,
) -> Result<(), Fault> {
    if world.config.custom.want_custom_sprites && wearable_id == 640 {
        world.player_mut(p).worn_items[2] = if equipped { 0 } else { 3 };
    }
    if pos <= 11 {
        if ring_morph_allows(world, p)? {
            let player = world.player_mut(p);
            let slot = usize::try_from(pos).map_err(|_| {
                Fault::index_out_of_bounds(format!("Index {pos} out of bounds for length {}", player.worn_items.len()))
            })?;
            player.worn_items[slot] = appearance_id;
            player.appearance_changed = true;
        }
    } else if pos == MORPHING_RING {
        if known_appearance(appearance_id) {
            // Player.enterMorph (Player.java:4053-4059): every shown slot cleared, the morph as the body.
            let player = world.player_mut(p);
            player.worn_items.fill(0);
            player.worn_items[1] = appearance_id;
            player.appearance_changed = true;
        } else {
            exit_morph(world, p)?;
        }
    }
    Ok(())
}

/// `ringMorphAllows` (Player.java:3045-3056): no ring worn, or one without an appearance.
fn ring_morph_allows(world: &GameWorld, p: PlayerId) -> Result<bool, Fault> {
    match &world.player(p).equipment[MORPHING_RING as usize] {
        None => Ok(true),
        Some(ring) => Ok(def_of(world, ring.id())?.appearance_id == 0),
    }
}

/// `AppearanceId.getById(id) != NOTHING` (AppearanceId.java:303-305): an id the enum names, 0 aside
/// (AppearanceId.java:10-287).
pub fn known_appearance(id: i32) -> bool {
    (1..=229).contains(&id)
        || (473..=476).contains(&id)
        || (484..=502).contains(&id)
        || (512..=531).contains(&id)
        || id == 542
}

/// An appearance whose slot is the morphing ring's: `BUNNY_MORPH`, `EGG_MORPH` and `SKELETON_MORPH`
/// (AppearanceId.java:242-243, :287).
pub fn morph_appearance(id: i32) -> bool {
    id == 475 || id == 476 || id == 542
}

/// `Player.exitMorph` (Player.java:4061-4087): the base sprites back in the shown slots, then what is worn there,
/// from the equipment tab in slot order or the inventory's wielded items in order.
fn exit_morph(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    // A recursion that would spend the stack fails the plugin here, before a pass has changed anything.
    crate::stack::check();
    for i in 0..12 {
        let sprite = sprite(world.player(p), i);
        update_worn_items(world, p, i, sprite, 0, false)?;
    }
    let worn: Vec<ItemRef> = if tab(world) {
        world.player(p).equipment.iter().flatten().cloned().collect()
    } else {
        world.player(p).inventory.iter().filter(|i| i.wielded()).cloned().collect()
    };
    for item in worn {
        let d = def_of(world, item.id())?;
        let (pos, appearance, wearable) = (d.worn_item_index, d.appearance_id, d.wearable_id);
        // The ring's own slot is skipped in the inventory's pass as in the tab's, so a wielded ring whose appearance
        // is no morph's leaves the morph once, a deliberate deviation (design §2, U253).
        if pos < 12 {
            update_worn_items(world, p, pos, appearance, wearable, true)?;
        }
    }
    world.player_mut(p).appearance_changed = true;
    Ok(())
}

/// `Equipment.ableToEquip` (Equipment.java:614-771), sending upstream's refusal lines.
pub fn able_to_equip(world: &mut GameWorld, p: PlayerId, item: &ItemRef, skip_quests: bool) -> Result<bool, Fault> {
    let no = wield::refusal(world, p, item.id(), skip_quests)?;
    for line in &no {
        message(world, p, line)?;
    }
    Ok(no.is_empty())
}
