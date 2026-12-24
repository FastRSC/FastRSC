//! `ItemEquip` and `ItemUnequip` (handlers/ItemEquip.java, ItemUnequip.java): the custom client's 169 and 172 (equip
//! from the inventory, from the bank) and 170, 168 and 173 (unequip in the inventory, from the equipment tab, from
//! the equipment tab to the bank). Each hands its request to the `WearObjTrigger` or `RemoveObjTrigger` plugins;
//! `fastrsc.server.player.Equip`.

use super::packets::Cx;
use super::{bank_packets, items};
use crate::action::actions;
use crate::content::{Datum, ItemSource, Trigger, TriggerKind};
use crate::fault::Fault;
use crate::model::player::ItemRef;
use crate::model::player::duel::NO_WEAPONS;
use crate::model::player::player::{EQUIPMENT_SLOTS, INVENTORY_SIZE};
use crate::model::{GameWorld, PlayerId};
use crate::protocol::inbound::{self, Op};

/// `ItemEquip.passCheck` (ItemEquip.java:84-93): not while busy out of combat, nor in a duel with no weapons.
fn pass_check(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let player = world.player(p);
    if player.mob.busy && !player.mob.in_combat() {
        return Ok(false);
    }
    if player.duel.active && player.duel.options[NO_WEAPONS] {
        items::message(world, p, "No extra items may be worn during this duel!")?;
        return Ok(false);
    }
    Ok(true)
}

/// The bank's own tests (`BankPackets.passBankCheck`) for 172 and 173, after `passCheck` and before anything else.
/// A deliberate deviation (design §2, D-equipment-bank-checks).
fn pass_bank_check(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    // With no bank open there is none to close: nothing is sent.
    if world.player(p).accessing_bank && bank_packets::pass_bank_check(world, p)? {
        return Ok(true);
    }
    let name = world.player_name(p);
    world.log(&format!("player {name} suspicious for equipment bank packet without the bank's access"));
    Ok(false)
}

fn wearable(world: &GameWorld, item: &Option<ItemRef>) -> Result<bool, Fault> {
    match item {
        None => Ok(false),
        Some(i) => Ok(items::def(world, i.id()).ok_or_else(Fault::null_pointer)?.is_wearable),
    }
}

/// `ItemEquip.process` (ItemEquip.java:12-81).
pub fn equip(world: &mut GameWorld, p: PlayerId, b: &inbound::Equip, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    if !pass_check(world, p)? {
        return Ok(());
    }
    let tab = world.config.custom.want_equipment_tab;
    if b.op == Op::ItemEquipFromBank && tab && !pass_bank_check(world, p)? {
        return Ok(());
    }
    let slot = b.slot_index;
    let (item, from, inventory_slot, bank_slot) = if b.op == Op::ItemEquipFromInventory {
        actions::reset_all_except_dueling(world, p)?;
        if slot < 0 || slot >= INVENTORY_SIZE as i32 {
            return Ok(());
        }
        (world.player(p).inventory.get(slot as usize).ok().cloned(), ItemSource::Inventory, slot, 0)
    } else {
        if !tab {
            return Ok(());
        }
        actions::reset_all_except_bank(world, p)?;
        if slot < 0 || slot >= items::max_bank_size(&world.config) {
            return Ok(());
        }
        (world.player(p).bank.get(slot as usize).ok().cloned(), ItemSource::Bank, 0, slot)
    };
    if !wearable(world, &item)? {
        return Ok(());
    }
    let item = item.ok_or_else(Fault::null_pointer)?;
    let members = items::def(world, item.id()).ok_or_else(Fault::null_pointer)?.is_members_only;
    if !world.config.game.member_world && members {
        return items::message(world, p, "You need to be a member to use this object");
    }
    if from == ItemSource::Inventory && item.wielded() {
        return Ok(());
    }
    let data = [Datum::Int(inventory_slot), Datum::Int(bank_slot), Datum::Item(item), Datum::Source(from)];
    world.dispatch(&Trigger { kind: TriggerKind::WearObj, player: p, data: &data })?;
    Ok(())
}

/// `ItemUnequip.process` (ItemUnequip.java:19-90), with `Equipment.correctIndex` for the tab's slots.
pub fn unequip(world: &mut GameWorld, p: PlayerId, b: &inbound::Equip, _cx: &mut Cx<'_>) -> Result<(), Fault> {
    if !pass_check(world, p)? {
        return Ok(());
    }
    let tab = world.config.custom.want_equipment_tab;
    if b.op == Op::ItemRemoveToBank && tab && !pass_bank_check(world, p)? {
        return Ok(());
    }
    let slot = b.slot_index;
    let (item, to, inventory_slot, equipment_slot) = if b.op == Op::ItemUnequipFromInventory {
        actions::reset_all_except_dueling(world, p)?;
        if slot < 0 || slot >= INVENTORY_SIZE as i32 {
            return Ok(());
        }
        (world.player(p).inventory.get(slot as usize).ok().cloned(), ItemSource::Inventory, slot, -1)
    } else {
        if !tab {
            return Ok(());
        }
        if b.op == Op::ItemUnequipFromEquipment {
            actions::reset_all_except_dueling(world, p)?;
        } else {
            actions::reset_all_except_bank(world, p)?;
        }
        if slot < 0 || slot >= EQUIPMENT_SLOTS as i32 {
            return Ok(());
        }
        let to = if b.op == Op::ItemUnequipFromEquipment { ItemSource::Equipment } else { ItemSource::Bank };
        (correct_index(world, p, slot as usize), to, 0, slot)
    };
    if !wearable(world, &item)? {
        return Ok(());
    }
    let item = item.ok_or_else(Fault::null_pointer)?;
    let data = [Datum::Int(inventory_slot), Datum::Int(equipment_slot), Datum::Item(item), Datum::Source(to)];
    world.dispatch(&Trigger { kind: TriggerKind::RemoveObj, player: p, data: &data })?;
    Ok(())
}

/// `Equipment.correctIndex` (Equipment.java:928-960): the client's helmet, body and legs slots stand for two server
/// slots each, and its slots past the weapon sit three further on.
fn correct_index(world: &GameWorld, p: PlayerId, slot: usize) -> Option<ItemRef> {
    let e = &world.player(p).equipment;
    match slot {
        0..=2 => e[slot].clone().or_else(|| e[slot + 5].clone()),
        3 | 4 => e[slot].clone(),
        _ if slot + 3 < EQUIPMENT_SLOTS => e[slot + 3].clone(),
        _ => None,
    }
}
