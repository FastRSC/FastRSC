//! The bank's packets (`fastrsc.server.player.BankPackets`), `BankHandler` (handlers/BankHandler.java) for the
//! custom client: 212 close, 22 withdraw, 23 deposit, 24 deposit the inventory, 26 deposit the equipment, 27 save a
//! preset, 28 load one; and the `Bank` operations they run (model/container/Bank.java:402-710).

use super::items::{self, message, quest_message};
use super::packets::Cx;
use crate::action::actions;
use crate::content::ItemSource;
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::player::item::{Item, ItemRef};
use crate::model::player::player::{BANK_PRESETS, EQUIPMENT_SLOTS, INVENTORY_SIZE};
use crate::model::{GameWorld, Player, PlayerId};
use crate::protocol::inbound::{self, Op};
use crate::protocol::outbound::{InventoryAfterWithdraw, ServerMessage};
use std::any::Any;

/// `MessageType.QUEST`'s id.
const QUEST: i32 = 3;

/// `BankHandler.process` (BankHandler.java:17-176).
pub fn handle(world: &mut GameWorld, p: PlayerId, b: &inbound::Bank, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if world.config.retro.short_max_stacks {
        return Err(Fault::not_built("short_max_stacks is not modelled"));
    }
    if !pass_bank_check(world, p)? {
        return Ok(());
    }
    let items = world.image.definitions.items.len() as i32;
    match b.op {
        Op::BankClose => actions::reset_bank(world, p),
        Op::BankWithdraw => {
            if b.catalog_id < 0 || b.catalog_id >= items || b.amount <= 0 {
                return Ok(());
            }
            let mut wants_notes = false;
            if world.config.bank.want_bank_notes {
                wants_notes = b.noted;
                if world.player(p).cache.contains_key("qol_optout") && wants_notes {
                    for line in [
                        "Sorry, but you may not withdraw bank notes, as your account is opted out of QoL features.",
                        "Consider using an original RSC client so that you don't see the option.",
                    ] {
                        items::send(world, p, ServerMessage { icon: 0, r#type: QUEST, message: line.to_string() })?;
                    }
                    wants_notes = false;
                }
            }
            withdraw(world, p, b.catalog_id, b.amount, wants_notes, true, cx)
        }
        Op::BankDeposit => {
            if b.catalog_id < 0 || b.catalog_id >= items {
                return Ok(());
            }
            deposit(world, p, b.catalog_id, b.amount, true)
        }
        Op::BankDepositAllFromInventory => {
            if !world.config.bank.want_custom_banks {
                return Ok(());
            }
            // Bank.java:402-415: from the last slot back.
            let mut i = world.player(p).inventory.len();
            while i > 0 {
                i -= 1;
                let item = world.player(p).inventory.get(i)?.clone();
                deposit(world, p, item.id(), item.amount(), true)?;
            }
            Ok(())
        }
        Op::BankDepositAllFromEquipment => {
            if !world.config.custom.want_equipment_tab || !world.config.bank.want_custom_banks {
                return Ok(());
            }
            deposit_all_from_equipment(world, p)
        }
        Op::BankSavePreset => {
            if !presets(world) {
                return Ok(());
            }
            if b.preset_slot < 0 || b.preset_slot >= BANK_PRESETS as i32 {
                return Ok(());
            }
            save_preset(world.player_mut(p), b.preset_slot as usize);
            Ok(())
        }
        Op::BankLoadPreset => {
            if !presets(world) {
                return Ok(());
            }
            // Unscaled, unlike the logout cool-down (BankHandler.java:123).
            if world.game_time() - world.player(p).last_exchange_time < 2000 {
                return message(world, p, "You are acting too quickly, please wait 2 seconds between actions");
            }
            if b.preset_slot < 0 || b.preset_slot >= BANK_PRESETS as i32 {
                return Ok(());
            }
            world.player_mut(p).last_exchange_time = world.game_time();
            load_preset(world, p, b.preset_slot as usize, cx)
        }
        _ => Ok(()),
    }
}

/// Whether the world has the bank's presets.
fn presets(world: &GameWorld) -> bool {
    let config = &world.config;
    config.custom.want_equipment_tab && config.custom.want_bank_presets && config.bank.want_custom_banks
}

/// `BankHandler`'s tests before any of its opcodes (BankHandler.java:19-38): no Ultimate Ironman, nothing busy, the
/// bank open. A banker opens it only past the PIN (`Bankers.java:79-87`), so an open bank is also a PIN entered.
/// The bank is closed on a refusal.
pub fn pass_bank_check(world: &mut GameWorld, p: PlayerId) -> Result<bool, Fault> {
    let player = world.player(p);
    if player.iron_man == 2 {
        // IronmanMode.Ultimate (IronmanMode.java:6).
        message(world, p, "As an Ultimate Ironman, you cannot use the bank.")?;
        actions::reset_bank(world, p)?;
        return Ok(false);
    }
    if player.mob.busy || player.ranging() || player.trade.active || player.duel.active || player.mob.in_combat() {
        actions::reset_bank(world, p)?;
        return Ok(false);
    }
    if !player.accessing_bank {
        actions::reset_bank(world, p)?;
        return Ok(false);
    }
    Ok(true)
}

/// `Bank.withdrawItemToInventory` (Bank.java:452-529): from the last stack of the id, as much as fits; for a custom
/// client the bank first, then the inventory slot by slot or all at once, for any other the inventory first
/// (:509-527).
fn withdraw(
    world: &mut GameWorld,
    p: PlayerId,
    catalog_id: i32,
    requested_amount: i32,
    wants_notes: bool,
    update: bool,
    _cx: &mut Cx<'_>,
) -> Result<(), Fault> {
    let player = world.player(p);
    let Some(bank_item) = player.bank.iter().rev().find(|b| b.id() == catalog_id).cloned() else {
        return Ok(());
    };
    let id = bank_item.id();
    let mut amount_to_withdraw = requested_amount.min(bank_item.amount());
    let Some(d) = items::def(world, id) else { return Ok(()) };
    let stackable = d.is_stackable;
    let withdraw_noted = wants_notes && items::noteable(d);
    let required = items::required_inventory_slots(world, p, id, amount_to_withdraw, withdraw_noted);
    let free = INVENTORY_SIZE as i32 - player.inventory.len() as i32;
    let mut limited_slots = false;
    if required > free {
        if stackable || withdraw_noted {
            return message(world, p, "You don't have room to hold everything!");
        }
        amount_to_withdraw = free;
        limited_slots = true;
    }
    if !player.profile.bank_withdraw_inventory_first {
        if !items::bank_remove(world, p, id, amount_to_withdraw, update)? {
            return Ok(());
        }
        add_to_inventory(world, p, id, withdraw_noted, stackable, amount_to_withdraw, update)?;
        if limited_slots && requested_amount > amount_to_withdraw {
            message(world, p, "You don't have room to hold everything!")?;
        }
        return Ok(());
    }
    add_to_inventory(world, p, id, withdraw_noted, stackable, amount_to_withdraw, update)?;
    if limited_slots && requested_amount > amount_to_withdraw {
        message(world, p, "You don't have room to hold everything!")?;
    }
    // The stack was found above and adding to the inventory only ever puts back into the bank.
    if !items::bank_remove(world, p, id, amount_to_withdraw, update)? {
        return Err(Fault::illegal_state(format!(
            "the bank stack of item {id}, found above, is gone before its removal"
        )));
    }
    Ok(())
}

/// `Bank.addToInventory` (Bank.java:589-630), then the whole inventory, which only the custom client is sent
/// (:627-629).
fn add_to_inventory(
    world: &mut GameWorld,
    p: PlayerId,
    id: i32,
    noted: bool,
    stackable: bool,
    amount: i32,
    update: bool,
) -> Result<(), Fault> {
    let room = |world: &GameWorld, amount: i32| {
        let player = world.player(p);
        INVENTORY_SIZE as i32 - player.inventory.len() as i32
            >= items::required_inventory_slots(world, p, id, amount, noted)
    };
    if stackable || noted {
        if !room(world, amount) {
            return message(world, p, "You don't have room to hold everything!");
        }
        if !items::inventory_add(world, p, id, amount, noted, update)? {
            if world.player(p).profile.max_item_id < id {
                return Ok(());
            }
            // Back into the bank, without reading the answer, as Bank.java:606.
            let _ = items::bank_add(world, p, id, amount, true)?;
        }
    } else {
        for _ in 1..=amount {
            if !room(world, 1) {
                return message(world, p, "You don't have room to hold everything!");
            }
            if !items::inventory_add(world, p, id, 1, noted, update)? {
                if world.player(p).profile.max_item_id < id {
                    break;
                }
                // As Bank.java:621.
                let _ = items::bank_add(world, p, id, 1, true)?;
                break;
            }
        }
    }
    if update {
        let inventory = world_entry::inventory(world, world.player(p))?;
        items::send(world, p, InventoryAfterWithdraw { inventory })?;
    }
    Ok(())
}

/// `Bank.depositItemFromInventory` (Bank.java:533-586): as much as the inventory holds, from its last slot of the
/// id; a certificate as its five items where the player asked for that.
fn deposit(
    world: &mut GameWorld,
    p: PlayerId,
    catalog_id: i32,
    requested_amount: i32,
    update: bool,
) -> Result<(), Fault> {
    let player = world.player(p);
    let mut held: i32 = 0;
    for i in player.inventory.iter() {
        if i.id() == catalog_id {
            held = if held > i32::MAX - i.amount() { i32::MAX } else { held + i.amount() };
        }
    }
    let requested_amount = requested_amount.min(held);
    if requested_amount <= 0 {
        // An authentic client is shown a note as a desert pass (WorldEntry.safeItemId) and deposits it as one
        // (Bank.java:541-543).
        if !player.profile.noted_items && catalog_id == 1030 {
            quest_message(world, p, "Try using the note on the Banker instead.")?;
        }
        return Ok(());
    }
    let Some(deposit_item) = last_by_id(player, catalog_id) else { return Ok(()) };
    let mut add_id = deposit_item.id();
    let mut add_amount = requested_amount;
    let swap = player
        .mob
        .attributes
        .get(&"swap_cert".to_string())
        .is_some_and(|v| (&**v as &dyn Any).downcast_ref::<bool>() == Some(&true));
    if world.config.bank.want_cert_deposit && swap {
        add_id = uncerted(add_id);
        if add_id != deposit_item.id() {
            add_amount = add_amount.wrapping_mul(5);
        }
    }
    if !bank_can_hold(world, player, add_id, add_amount) {
        return message(world, p, "You don't have room for that in your bank");
    }
    if !items::bank_add(world, p, add_id, add_amount, update)? {
        return Ok(());
    }
    let Some(d) = items::def(world, deposit_item.id()) else { return Ok(()) };
    let stackable = d.is_stackable;
    remove_from_inventory(world, p, deposit_item, stackable, requested_amount, update)
}

fn last_by_id(p: &Player, id: i32) -> Option<ItemRef> {
    p.inventory.iter().rev().find(|i| i.id() == id).cloned()
}

/// `Bank.canHold` with `getRequiredSlots` (Bank.java:198-202, 269-289).
fn bank_can_hold(world: &GameWorld, p: &Player, id: i32, amount: i32) -> bool {
    let mut required = 1;
    for b in p.bank.iter() {
        if b.id() == id && b.amount() != i32::MAX {
            required = i32::from(i32::MAX - b.amount() < amount);
            break;
        }
    }
    items::max_bank_size(&world.config) - p.bank.len() as i32 >= required
}

/// `Bank.removeFromInventory` (Bank.java:633-651): the last slot first, a stack by the amount asked, one item
/// otherwise, on through the next last slot of the id.
fn remove_from_inventory(
    world: &mut GameWorld,
    p: PlayerId,
    mut item: ItemRef,
    stackable: bool,
    mut requested_amount: i32,
    update: bool,
) -> Result<(), Fault> {
    loop {
        let mut slot_amount = 1;
        if stackable || item.noted() {
            slot_amount = requested_amount.min(item.amount());
        }
        if !remove_from_slot(world, p, &item, slot_amount, update)? {
            return Ok(());
        }
        if slot_amount >= requested_amount {
            return Ok(());
        }
        let id = item.id();
        item = last_by_id(world.player(p), id).ok_or_else(|| {
            Fault::illegal_state(format!("a deposit capped to what is held runs past the inventory's last item {id}"))
        })?;
        requested_amount -= slot_amount;
    }
}

/// `Inventory.remove(item, true)` of `amount` from one slot's item (Inventory.java:234-341).
fn remove_from_slot(
    world: &mut GameWorld,
    p: PlayerId,
    item: &ItemRef,
    amount: i32,
    update: bool,
) -> Result<bool, Fault> {
    let Some(index) = world.player(p).inventory.index_of(item) else { return Ok(false) };
    let stacks = items::def_of(world, item.id())?.is_stackable || item.noted();
    if stacks && item.amount() > amount {
        item.set_amount(item.amount() - amount);
        world.audit_moved(p, crate::audit::audit_log::INVENTORY, item.id(), item.noted(), -i64::from(amount));
        if update {
            items::send_inventory_update_item(world, p, index)?;
        }
        return Ok(true);
    }
    if stacks && item.amount() < amount {
        return Err(Fault::illegal_state(format!(
            "a removal of {amount} capped to the slot's amount exceeds the {} the slot holds",
            item.amount()
        )));
    }
    items::inventory_remove_whole(world, p, item, update)?;
    Ok(true)
}

/// `Bank.depositAllFromEquipment` (Bank.java:417-437): each worn slot to the bank, no sound.
fn deposit_all_from_equipment(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    for slot in 0..EQUIPMENT_SLOTS {
        let Some(item) = world.player(p).equipment[slot].clone().filter(|i| i.id() != -1) else { continue };
        if !items::unequip(world, p, &item, ItemSource::Bank, true, false)? {
            let line = format!("Failed to bank: {}", items::name(items::def_of(world, item.id())?));
            return message(world, p, &line);
        }
    }
    Ok(())
}

/// `BankHandler`'s preset save (BankHandler.java:135-171): copies, empty slots as nothing.
fn save_preset(p: &mut Player, slot: usize) {
    for k in 0..INVENTORY_SIZE {
        let copy = p.inventory.iter().nth(k).map(|i| Item::new(i.id(), i.amount(), i.noted(), false));
        p.preset_inventory[slot][k] = copy;
    }
    for k in 0..EQUIPMENT_SLOTS {
        let copy = p.equipment[k].as_ref().map(|e| Item::new(e.id(), e.amount(), false, false));
        p.preset_equipment[slot][k] = copy;
    }
}

/// `BankPreset.attemptPresetLoadout` (BankPreset.java:97-209): the inventory into the bank, each worn slot that
/// differs swapped for the preset's piece, the preset's inventory withdrawn, all without client updates; then the
/// inventory, the equipment and its stats sent whole, the bank closed and a save queued. A preset slot never saved
/// is empty, as upstream's NOTHING items are.
fn load_preset(world: &mut GameWorld, p: PlayerId, slot: usize, cx: &mut Cx<'_>) -> Result<(), Fault> {
    let player = world.player(p);
    let inventory = player.preset_inventory[slot].clone();
    let equipment = player.preset_equipment[slot].clone();
    let mut slots_needed = 0;
    for (held, preset) in player.equipment.iter().zip(&equipment) {
        let Some(held) = held else { continue };
        let needed = preset.as_ref().map_or(-1, |e| e.id());
        if !items::has_equipped(world, p, needed) && count_in_bank(player, held.id()) == 0 {
            slots_needed += 1;
        }
    }
    // The deposit list keeps one entry per slot, a repeated id counted for space once (BankPreset.java:117-128).
    let mut held: Vec<i32> = Vec::new();
    for item in player.inventory.iter().take(INVENTORY_SIZE) {
        let id = item.id();
        if count_in_bank(player, id) == 0 && !held.contains(&id) {
            slots_needed += 1;
        }
        held.push(id);
    }
    if slots_needed + player.bank.len() as i32 > items::max_bank_size(&world.config) {
        return message(world, p, "Not enough room in your bank to deposit your inventory.");
    }
    for id in held {
        if let Some(item) = last_by_id(world.player(p), id) {
            deposit(world, p, item.id(), item.amount(), false)?;
        }
    }
    for (k, needed) in equipment.iter().enumerate() {
        let worn = world.player(p).equipment[k].clone();
        let needed_id = needed.as_ref().map_or(-1, |n| n.id());
        let held_id = worn.as_ref().map_or(-1, |w| w.id());
        if held_id == needed_id {
            continue;
        }
        if let Some(worn) = &worn
            && !items::unequip(world, p, worn, ItemSource::Bank, false, false)?
        {
            let line = format!("Could not deposit item: {}", items::name(items::def_of(world, worn.id())?));
            return message(world, p, &line);
        }
        let Some(needed) = needed else { continue };
        if count_in_bank(world.player(p), needed_id) == 0 {
            could_not_withdraw(world, p, needed_id)?;
            continue;
        }
        // A preset equips what it can (BankPreset.java:180).
        let _ = items::equip(world, p, needed, ItemSource::Bank, false, false)?;
    }
    for needed in inventory.iter().flatten() {
        if count_in_bank(world.player(p), needed.id()) == 0 {
            could_not_withdraw(world, p, needed.id())?;
            continue;
        }
        withdraw(world, p, needed.id(), needed.amount(), needed.noted(), false, cx)?;
    }
    world_entry::send_inventory(world, p)?;
    world_entry::send_equipment(world, p)?;
    world_entry::send_equipment_stats(world, p)?;
    actions::reset_bank(world, p)?;
    cx.seams.save(world, p)
}

fn could_not_withdraw(world: &mut GameWorld, p: PlayerId, id: i32) -> Result<(), Fault> {
    let line = format!("Could not withdraw item: {}", items::name(items::def_of(world, id)?));
    message(world, p, &line)
}

/// `Bank.countId` (Bank.java:210-223).
fn count_in_bank(p: &Player, id: i32) -> i32 {
    let mut n: i32 = 0;
    for b in p.bank.iter() {
        if b.id() == id {
            if b.amount() > i32::MAX - n {
                return i32::MAX;
            }
            n += b.amount();
        }
    }
    n
}

/// `Bank.uncertedID` (Bank.java:653-710): a certificate's item, else the id itself.
fn uncerted(id: i32) -> i32 {
    match id {
        517 => 151,
        518 => 155,
        519 => 153,
        520 => 383,
        521 => 152,
        528 => 170,
        529 => 171,
        530 => 173,
        531 => 384,
        532 => 172,
        533 => 373,
        534 => 372,
        535 => 370,
        536 => 369,
        628 => 555,
        629 => 554,
        630 => 546,
        631 => 545,
        711 => 635,
        712 => 634,
        713 => 633,
        1270 => 814,
        1271 => 220,
        1272 => 483,
        1273 => 486,
        1274 => 495,
        1275 => 492,
        _ => id,
    }
}
