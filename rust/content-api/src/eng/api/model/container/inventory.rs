//! `Inventory` (model/container/Inventory.java): a player's inventory, the engine's list.

use crate::api::model::container::inventory::Inventory;
use crate::api::model::container::item::Item;
use crate::cx::Cx;
use crate::eng::objects;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result};
use fastrsc_server::audit::audit_log;
use fastrsc_server::model::player::ItemRef;
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::player::items::{self, Added, Dropped};

pub(crate) fn count(w: &GameWorld, p: PlayerId, id: i32, noted: Option<bool>) -> i32 {
    let mut total: i32 = 0;
    for i in w.player(p).inventory.iter() {
        if i.id() == id && noted.is_none_or(|n| i.noted() == n) {
            if i.amount() > i32::MAX - total {
                return i32::MAX;
            }
            total += i.amount();
        }
    }
    total
}

/// `Inventory.hasCatalogID`: in the inventory, or in the equipment tab's slots where the world has them.
pub(crate) fn has(w: &GameWorld, p: PlayerId, id: i32, noted: Option<bool>) -> bool {
    let player = w.player(p);
    player.inventory.iter().any(|i| i.id() == id && noted.is_none_or(|n| i.noted() == n))
        || (w.config.custom.want_equipment_tab && items::equipment_slot_of(player, id) != -1)
}

pub fn inventory_size(cx: &Cx, this: Inventory) -> Result<i32> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| w.player(p).inventory.len() as i32))
}

pub fn inventory_get(cx: &Cx, this: Inventory, index: i32) -> Result<Option<Item>> {
    let p = handles::part_owner(this.0);
    let item = world(cx, |w| usize::try_from(index).ok().and_then(|i| w.player(p).inventory.iter().nth(i).cloned()));
    Ok(item.map(|i| objects::item_of(cx, &i)))
}

pub fn inventory_count_id_i32(cx: &Cx, this: Inventory, id: i32) -> Result<i32> {
    inventory_count_id(cx, this, id, Some(false))
}

pub fn inventory_count_id(cx: &Cx, this: Inventory, id: i32, noted: Option<bool>) -> Result<i32> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| count(w, p, id, noted)))
}

pub fn inventory_get_last_index_by_id(cx: &Cx, this: Inventory, id: i32, want_noted: Option<bool>) -> Result<i32> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| {
        let list = &w.player(p).inventory;
        list.iter()
            .enumerate()
            .rfind(|(_, i)| i.id() == id && want_noted.is_none_or(|n| i.noted() == n))
            .map_or(-1, |(index, _)| index as i32)
    }))
}

pub fn inventory_has_catalog_id(cx: &Cx, this: Inventory, id: i32) -> Result<bool> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| has(w, p, id, None)))
}

pub fn inventory_has_catalog_id_i32_bool(cx: &Cx, this: Inventory, id: i32, noted: bool) -> Result<bool> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| has(w, p, id, Some(noted))))
}

pub fn inventory_add(cx: &Cx, this: Inventory, item: Option<Item>) -> Result<bool> {
    inventory_add_item_bool(cx, this, item, true)
}

/// `Inventory.add` (Inventory.java:94-181), the engine's own.
pub fn inventory_add_item_bool(cx: &Cx, this: Inventory, item: Option<Item>, send: bool) -> Result<bool> {
    let p = handles::part_owner(this.0);
    let Some(item) = item else {
        // The hand-over is made before the item is read (Inventory.java:147).
        hand_over(cx, p);
        return Err(Fault::null());
    };
    add(cx, p, item, send)
}

/// `Inventory.handOver` (Inventory.java:107-112): a change to `p`'s pack by a script that acts for another player
/// links the two, so their saves commit together; a deliberate deviation (design §2, D-handovers-saved-together).
pub(crate) fn hand_over(cx: &Cx, p: PlayerId) {
    if let Some(acting) = crate::eng::rt::detached::acting(cx).filter(|a| *a != p) {
        world(cx, |w: &mut GameWorld| w.link(p, acting));
    }
}

/// The other player a change to `p`'s pack is a hand-over with, and its cause: when the script, or the event a script
/// made, acts for another player, a command's the staff's (Inventory.java:122-128).
fn handed_with(cx: &Cx, p: PlayerId) -> Option<(PlayerId, &'static str)> {
    let acting = crate::eng::rt::detached::acting(cx).filter(|a| *a != p)?;
    let command = cx.context().is_ok_and(|c| c.name.ends_with(".onCommand"));
    Some((acting, if command { audit_log::STAFF } else { audit_log::USE_ON_PLAYER }))
}

/// `Inventory.changed` (Inventory.java:119-134) after the engine's change wrote its line in the audit log: `p`'s pack
/// changed by `amount` of the item, a hand-over with `with`, from that player for a gain and to it for a loss.
fn changed(w: &mut GameWorld, p: PlayerId, with: Option<(PlayerId, &'static str)>, id: i32, noted: bool, amount: i64) {
    let Some((acting, cause)) = with else { return };
    let pair = w.audit_number();
    if amount > 0 {
        w.passed(acting, p, id, noted, amount, cause, pair);
    } else {
        w.passed(p, acting, id, noted, amount.wrapping_neg(), cause, pair);
    }
}

/// `Inventory.remove(item, send)` (Inventory.java:234-340), the engine's, each slot's loss a change of the pack.
pub(crate) fn remove(cx: &Cx, p: PlayerId, held: &ItemRef, amount: i32, send: bool) -> Result<i64> {
    hand_over(cx, p);
    let with = handed_with(cx, p);
    engine(cx, |w| {
        items::inventory_remove(w, p, held, amount, send, &mut |w, id, noted, lost| {
            changed(w, p, with, id, noted, i64::from(lost).wrapping_neg())
        })
    })
}

pub(crate) fn add(cx: &Cx, p: PlayerId, item: Item, send: bool) -> Result<bool> {
    hand_over(cx, p);
    let o = objects::item(cx, item)?;
    let (id, amount, noted) = (o.item.id(), o.amount.unwrap_or_else(|| o.item.amount()), o.item.noted());
    let acting = crate::eng::rt::detached::acting(cx);
    let added = engine(cx, |w| {
        if w.config.retro.short_max_stacks {
            return Err(fastrsc_server::fault::Fault::not_built("short_max_stacks is not modelled"));
        }
        // Inventory.java:164-166: nothing is added for a player the world no longer lists, once the amount, the
        // definition and the world's item limit have each had their say.
        let restrict = w.config.game.restrict_item_id;
        let listed = w.first_online_by_index(w.player(p).username_hash).is_some();
        if amount > 0 && items::def(w, id).is_some() && !(restrict >= 0 && restrict < id) && !listed {
            return Ok(Added::No);
        }
        // What has no room is laid as a script lays an item (Inventory.java:167-171, :190-196).
        items::inventory_add_as(w, p, id, amount, noted, send, Dropped::Laid(acting))
    })?;
    // A stack filled and the rest in a slot of its own, or dropped, is the engine's add's, which hands nothing over
    // (Inventory.java:210-216): the stack is filled before the rest drops and the rest of notes stays noted,
    // a deliberate deviation (design §2, U164).
    if added == Added::Yes {
        // The amount is read again: an item of this pack added to it has grown by then (Inventory.java:119-134).
        let amount = i64::from(o.amount.unwrap_or_else(|| o.item.amount()));
        let with = handed_with(cx, p);
        world(cx, |w: &mut GameWorld| changed(w, p, with, id, noted, amount));
    }
    Ok(matches!(added, Added::Yes | Added::Overflow(true)))
}

/// `Inventory.MAX_SIZE` (Inventory.java:30).
const MAX_SIZE: i32 = 30;

/// `Inventory.contains` (Inventory.java:582-587): any of the id, noted or not, else worn on a tab world.
pub fn inventory_contains(cx: &Cx, this: Inventory, i: Item) -> Result<bool> {
    let id = objects::item(cx, i)?.item.id();
    inventory_has_catalog_id(cx, this, id)
}

/// `Inventory.full` (Inventory.java:698-702).
pub fn inventory_full(cx: &Cx, this: Inventory) -> Result<bool> {
    Ok(inventory_size(cx, this)? >= MAX_SIZE)
}

/// `Inventory.getFreeSlots` (Inventory.java:763-765).
pub fn inventory_get_free_slots(cx: &Cx, this: Inventory) -> Result<i32> {
    Ok(MAX_SIZE - inventory_size(cx, this)?)
}

/// `Inventory.getLastIndexById(id)` (Inventory.java:624-626): noted or not.
pub fn inventory_get_last_index_by_id_i32(cx: &Cx, this: Inventory, id: i32) -> Result<i32> {
    inventory_get_last_index_by_id(cx, this, id, None)
}

/// `Inventory.hasInInventory` (Inventory.java:640-648): the inventory only, never the equipment tab.
pub fn inventory_has_in_inventory(cx: &Cx, this: Inventory, id: i32) -> Result<bool> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| w.player(p).inventory.iter().any(|i| i.id() == id)))
}

/// `Inventory.getItems`: a view of each slot's item, as the inventory stands.
pub fn inventory_get_items(cx: &Cx, this: Inventory) -> Result<crate::lang::List<Item>> {
    let p = handles::part_owner(this.0);
    let all: Vec<_> = world(cx, |w| w.player(p).inventory.iter().cloned().collect());
    Ok(crate::lang::List::from_vec(all.iter().map(|i| objects::item_of(cx, i)).collect()))
}
