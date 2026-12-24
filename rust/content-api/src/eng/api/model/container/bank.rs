//! `Bank` (model/container/Bank.java): a player's bank, the engine's list.

use crate::api::model::container::bank::Bank;
use crate::api::model::container::item::Item;
use crate::cx::Cx;
use crate::eng::objects;
use crate::eng::{handles, world};
use crate::fault::Result;

/// `Bank.countId` (Bank.java:285-296): of the id, capped at `Integer.MAX_VALUE`.
pub fn bank_count_id(cx: &Cx, this: Bank, catalog_id: i32) -> Result<i32> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| {
        let mut total: i32 = 0;
        for i in w.player(p).bank.iter().filter(|i| i.id() == catalog_id) {
            if i.amount() > i32::MAX - total {
                return i32::MAX;
            }
            total += i.amount();
        }
        total
    }))
}

/// `Bank.hasItemId` (Bank.java:331-338).
pub fn bank_has_item_id(cx: &Cx, this: Bank, id: i32) -> Result<bool> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| w.player(p).bank.iter().any(|i| i.id() == id)))
}

pub fn bank_size(cx: &Cx, this: Bank) -> Result<i32> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| w.player(p).bank.len() as i32))
}

/// `Bank.get`: none for a slot past the bank's.
pub fn bank_get(cx: &Cx, this: Bank, index: i32) -> Result<Option<Item>> {
    let p = handles::part_owner(this.0);
    let item = world(cx, |w| usize::try_from(index).ok().and_then(|i| w.player(p).bank.iter().nth(i).cloned()));
    Ok(item.map(|i| objects::item_of(cx, &i)))
}

/// Whether the bank's player is the one the world has by that name (Bank.java:33-35).
fn online(w: &fastrsc_server::model::GameWorld, p: fastrsc_server::model::PlayerId) -> bool {
    w.first_online_by_index(w.player(p).username_hash).is_some()
}

pub fn bank_add(cx: &Cx, this: Bank, item_to_add: Item) -> Result<bool> {
    bank_add_item_bool(cx, this, item_to_add, true)
}

/// `Bank.add(item, updateClient)` (Bank.java:32-37), the engine's.
pub fn bank_add_item_bool(cx: &Cx, this: Bank, item_to_add: Item, update_client: bool) -> Result<bool> {
    let p = handles::part_owner(this.0);
    let (id, amount) = (item_to_add.get_catalog_id(cx)?, item_to_add.get_amount(cx)?);
    crate::eng::engine(cx, |w| {
        if !online(w, p) {
            return Ok(false);
        }
        fastrsc_server::player::items::bank_add(w, p, id, amount, update_client)
    })
}

pub fn bank_remove_item(cx: &Cx, this: Bank, item: Item) -> Result<bool> {
    bank_remove_item_bool(cx, this, Some(item), true)
}

pub fn bank_remove_item_bool(cx: &Cx, this: Bank, item: Option<Item>, update_client: bool) -> Result<bool> {
    let item = item.ok_or_else(crate::fault::Fault::null)?;
    bank_remove(cx, this, item.get_catalog_id(cx)?, item.get_amount(cx)?, update_client)
}

pub fn bank_remove_i32_i32(cx: &Cx, this: Bank, catalog_id: i32, amount: i32) -> Result<bool> {
    bank_remove(cx, this, catalog_id, amount, true)
}

/// `Bank.remove(catalogID, amount, updateClient)`: none for a player not in the world; else the whole amount, off the
/// last stack of the id first and then the stacks before it, each stack's removal the engine's,
/// a deliberate deviation (design §2, U181).
pub fn bank_remove(cx: &Cx, this: Bank, catalog_id: i32, amount: i32, update_client: bool) -> Result<bool> {
    let p = handles::part_owner(this.0);
    crate::eng::engine(cx, |w| {
        if !online(w, p) {
            return Ok(false);
        }
        let mut took = false;
        let mut left = amount;
        let mut i = w.player(p).bank.len() as i64 - 1;
        while left > 0 && i >= 0 {
            let stack = w.player(p).bank.iter().nth(i as usize).cloned();
            i -= 1;
            let Some(stack) = stack.filter(|s| s.id() == catalog_id) else { continue };
            let take = left.min(stack.amount());
            fastrsc_server::player::items::bank_remove(w, p, catalog_id, take, update_client)?;
            took = true;
            left -= take;
        }
        Ok(took)
    })
}

/// `Bank.canHold` (Bank.java:179-181, :187-198): a slot is needed unless a stack of the id has the room.
pub fn bank_can_hold(cx: &Cx, this: Bank, item: Item) -> Result<bool> {
    let p = handles::part_owner(this.0);
    let (id, amount) = (item.get_catalog_id(cx)?, item.get_amount(cx)?);
    Ok(world(cx, |w| {
        let bank = &w.player(p).bank;
        let required = match bank.iter().find(|b| b.id() == id && b.amount() != i32::MAX) {
            Some(b) => i32::from(i32::MAX - b.amount() < amount),
            None => 1,
        };
        fastrsc_server::player::items::max_bank_size(&w.config) - bank.len() as i32 >= required
    }))
}

/// `Bank.contains` (Bank.java:77-87): an item of the same id and notedness.
pub fn bank_contains(cx: &Cx, this: Bank, i: Option<Item>) -> Result<bool> {
    let p = handles::part_owner(this.0);
    let Some(i) = i else { return Ok(false) };
    let (id, noted) = (i.get_catalog_id(cx)?, i.get_noted(cx)?);
    Ok(world(cx, |w| w.player(p).bank.iter().any(|b| b.id() == id && b.noted() == noted)))
}

/// `Bank.getItems` (Bank.java:116-131): the bank's items as they are now.
pub fn bank_get_items(cx: &Cx, this: Bank) -> Result<Option<crate::lang::List<Item>>> {
    let p = handles::part_owner(this.0);
    let items: Vec<_> = world(cx, |w| w.player(p).bank.iter().cloned().collect());
    Ok(Some(crate::lang::List::from_vec(items.iter().map(|i| objects::item_of(cx, i)).collect())))
}

/// `Bank.quickFeature` (Bank.java:150-170): the bank opened where a banker, a chest or `::b` offers it, or the
/// auction house's collection, past the bank PIN; never for an ultimate ironman, nor amid a batch with the bar on.
pub async fn bank_quick_feature(
    cx: &Cx,
    _this: Bank,
    npc: Option<crate::api::model::entity::npc::npc::Npc>,
    player: crate::api::model::entity::player::player::Player,
    auction: bool,
) -> Result<()> {
    // IronmanMode.Ultimate (IronmanMode.java:6).
    if player.is_iron_man(cx, 2)? {
        player.message(cx, Some("As an Ultimate Ironman, you cannot use the bank."))?;
        return Ok(());
    }
    if crate::api::plugins::functions::validatebankpin(cx, player, npc).await? {
        if auction {
            let market = player.get_world(cx)?.get_market(cx)?.ok_or_else(crate::fault::Fault::null)?;
            market.add_player_collect_items_task(cx, player)?;
        } else {
            if player.get_config(cx)?.batch_progression(cx)? && batch_progress_bar(cx, player)? {
                player.message(cx, Some("Please finish what you're doing to access your bank."))?;
                return Ok(());
            }
            player.set_accessing_bank(cx, true)?;
            crate::api::net::rsc::action_sender::show_bank(cx, player)?;
        }
    }
    Ok(())
}

/// `Player.getBatchProgressBar` (Player.java:296-305): the player's setting where the world batches, else none.
fn batch_progress_bar(cx: &Cx, player: crate::api::model::entity::player::player::Player) -> Result<bool> {
    if !world(cx, |w| w.config.custom.batch_progression) {
        return Ok(false);
    }
    let cache = handles::part(player, crate::eng::handles::Tag::Cache);
    if crate::eng::api::model::cache::cache_has_key(cx, cache, Some("setting_batch_progressbar"))? {
        return crate::eng::api::model::cache::cache_get_boolean(cx, cache, Some("setting_batch_progressbar"));
    }
    Ok(true)
}
