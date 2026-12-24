//! `CarriedItems` (model/container/CarriedItems.java): a player's inventory and equipment.

use crate::api::model::container::carried_items::CarriedItems;
use crate::api::model::container::equipment::Equipment;
use crate::api::model::container::inventory::Inventory;
use crate::api::model::container::item::Item;
use crate::cx::Cx;
use crate::eng::api::model::container::inventory::{self, has};
use crate::eng::handles::{self, Tag};
use crate::eng::objects;
use crate::eng::{engine, world};
use crate::fault::{Fault, Result};
use fastrsc_server::model::player::ItemRef;
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::player::items;

pub fn carried_items_get_inventory(_cx: &Cx, this: CarriedItems) -> Result<Inventory> {
    Ok(handles::part(handles::player(handles::part_owner(this.0)), Tag::Inventory))
}

pub fn carried_items_get_equipment(_cx: &Cx, this: CarriedItems) -> Result<Equipment> {
    Ok(handles::part(handles::player(handles::part_owner(this.0)), Tag::Equipment))
}

pub fn carried_items_has_catalog_id_i32(cx: &Cx, this: CarriedItems, catalog_id: i32) -> Result<bool> {
    carried_items_has_catalog_id(cx, this, catalog_id, Some(false))
}

/// `CarriedItems.hasCatalogID` (CarriedItems.java:40-51): the inventory, then the equipment whatever the world.
pub fn carried_items_has_catalog_id(cx: &Cx, this: CarriedItems, catalog_id: i32, noted: Option<bool>) -> Result<bool> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| has(w, p, catalog_id, noted) || items::equipment_slot_of(w.player(p), catalog_id) != -1))
}

pub fn carried_items_remove(cx: &Cx, this: CarriedItems, item: Option<Item>) -> Result<i64> {
    carried_items_remove_item_bool(cx, this, item, true)
}

/// `CarriedItems.remove(item, updateClient)` (CarriedItems.java:98-124): an item content made stands for the
/// inventory's last slot of its id and notedness; the inventory while it holds enough, else what is worn.
pub fn carried_items_remove_item_bool(
    cx: &Cx,
    this: CarriedItems,
    item: Option<Item>,
    update_client: bool,
) -> Result<i64> {
    let p = handles::part_owner(this.0);
    let o = objects::item(cx, item.ok_or_else(Fault::null)?)?;
    let (id, noted, amount) = (o.item.id(), o.item.noted(), o.amount.unwrap_or_else(|| o.item.amount()));
    let held = engine(cx, |w| {
        let held = if o.assigned {
            Some(o.item.clone())
        } else {
            let last = items::last_index_by_id(w.player(p), id, noted);
            usize::try_from(last).ok().map(|i| w.player(p).inventory.get(i).cloned()).transpose()?
        };
        Ok(held.filter(|held| items::count_id(w.player(p), held.id(), held.noted()) >= amount))
    })?;
    if let Some(held) = held {
        return inventory::remove(cx, p, &held, amount, update_client);
    }
    engine(cx, |w| match worn(w, p, id) {
        Some(worn) if worn.amount() >= amount => Ok(i64::from(items::equipment_remove(w, p, &worn, amount, true)?)),
        _ => Ok(-1),
    })
}

/// `Equipment.get(Equipment.searchEquipmentForItem(id))`: the first worn item of the id.
fn worn(w: &GameWorld, p: PlayerId, id: i32) -> Option<ItemRef> {
    let slot = items::equipment_slot_of(w.player(p), id);
    usize::try_from(slot).ok().and_then(|s| w.player(p).equipment[s].clone())
}

/// `CarriedItems.remove(Item...)` (CarriedItems.java:126-237): every item found before any is removed, each in the
/// inventory's last slot of its id and notedness (a stack holding enough), else, with the equipment tab, worn;
/// then the inventory's removals in order, then the equipment's. Two of one unstacked item both name the same last
/// slot.
pub fn carried_items_remove_items(cx: &Cx, this: CarriedItems, wanted: &[Item]) -> Result<bool> {
    let p = handles::part_owner(this.0);
    if wanted.is_empty() {
        return Ok(false);
    }
    // Each item is read as the search comes to it: one that is no item fails there, past what was found before it.
    let all: Vec<_> = wanted
        .iter()
        .map(|item| {
            let o = objects::item(cx, *item)?;
            Ok::<_, Fault>((o.item.id(), o.item.noted(), o.amount.unwrap_or_else(|| o.item.amount())))
        })
        .collect();
    let found = engine(cx, |w| {
        let tab = w.config.custom.want_equipment_tab;
        let mut from_inventory = Vec::new();
        let mut from_equipment = Vec::new();
        for entry in all {
            let (id, noted, amount) = entry.map_err(|f| f.to_engine())?;
            let last = items::last_index_by_id(w.player(p), id, noted);
            if let Ok(last) = usize::try_from(last) {
                let held = w.player(p).inventory.get(last)?.clone();
                let Some(d) = items::def(w, held.id()) else { return Ok(None) };
                if (d.is_stackable || held.noted()) && held.amount() < amount {
                    return Ok(None);
                }
                from_inventory.push((held, amount));
                continue;
            }
            if !tab {
                return Ok(None);
            }
            let Some(worn) = worn(w, p, id) else { return Ok(None) };
            let Some(d) = items::def(w, worn.id()) else { return Ok(None) };
            if d.is_stackable && worn.amount() < amount {
                return Ok(None);
            }
            from_equipment.push((worn, amount));
        }
        Ok(Some((from_inventory, from_equipment)))
    })?;
    let Some((from_inventory, from_equipment)) = found else { return Ok(false) };
    // Each was found above, and upstream drops these answers too (CarriedItems.java:223, :230).
    for (held, amount) in from_inventory {
        let _ = inventory::remove(cx, p, &held, amount, true)?;
    }
    engine(cx, |w| {
        for (worn, amount) in from_equipment {
            let _ = items::equipment_remove(w, p, &worn, amount, true)?;
        }
        Ok(true)
    })
}

/// `CarriedItems.shatter` (CarriedItems.java:72-86): the worn one on a tab world, one of it, else the inventory's
/// last of the id, whole; none found says nothing. The facade's own, of its members: the engine's `crowns::shatter`
/// refuses a stack or a note, which this removes.
pub fn carried_items_shatter(cx: &Cx, this: CarriedItems, item: Item) -> Result<()> {
    let p = handles::part_owner(this.0);
    let id = objects::item(cx, item)?.item.id();
    let equipment = carried_items_get_equipment(cx, this)?;
    let inventory = carried_items_get_inventory(cx, this)?;
    let worn = equipment.get(cx, equipment.search_equipment_for_item(cx, id)?)?;
    let shattered = match worn {
        Some(worn) if world(cx, |w| w.config.custom.want_equipment_tab) => {
            let _ = equipment.remove(cx, Some(worn), 1)?;
            worn
        }
        _ => {
            let Some(last) = inventory.get(cx, inventory.get_last_index_by_id_i32(cx, id)?)? else { return Ok(()) };
            let _ = carried_items_remove(cx, this, Some(last))?;
            last
        }
    };
    let shattered = objects::item(cx, shattered)?.item.id();
    let name = world(cx, |w| items::def(w, shattered).map(|d| d.name.clone())).ok_or_else(Fault::null)?;
    let line = format!("Your {} shatters", name.as_deref().unwrap_or("null"));
    engine(cx, |w| items::message(w, p, &line))
}
