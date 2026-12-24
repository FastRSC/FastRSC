//! `Equipment` (model/container/Equipment.java): what a player wears, the engine's slots.

use crate::api::model::container::equipment::Equipment;
use crate::api::model::container::item::Item;
use crate::cx::Cx;
use crate::eng::objects;
use crate::eng::{engine, handles, world};
use crate::fault::{Fault, Result};
use fastrsc_server::player::items;

/// `Equipment.hasEquipped` (Equipment.java:599-611), the engine's.
pub fn equipment_has_equipped(cx: &Cx, this: Equipment, id: i32) -> Result<bool> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| items::has_equipped(w, p, id)))
}

/// `Equipment.searchEquipmentForItem` (Equipment.java:565-575), the engine's.
pub fn equipment_search_equipment_for_item(cx: &Cx, this: Equipment, id: i32) -> Result<i32> {
    let p = handles::part_owner(this.0);
    Ok(world(cx, |w| items::equipment_slot_of(w.player(p), id)))
}

/// `Equipment.hasCatalogID` (Equipment.java:577-579).
pub fn equipment_has_catalog_id(cx: &Cx, this: Equipment, catalog_id: i32) -> Result<bool> {
    Ok(equipment_search_equipment_for_item(cx, this, catalog_id)? != -1)
}

/// `Equipment.get` (Equipment.java:78-83): none for a slot outside the equipment's.
pub fn equipment_get(cx: &Cx, this: Equipment, slot_id: i32) -> Result<Option<Item>> {
    let p = handles::part_owner(this.0);
    let worn =
        world(cx, |w| usize::try_from(slot_id).ok().and_then(|s| w.player(p).equipment.get(s).cloned().flatten()));
    Ok(worn.map(|i| objects::item_of(cx, &i)))
}

/// `Equipment.remove(item, amount)` (Equipment.java:116-155), the engine's, sent.
pub fn equipment_remove(cx: &Cx, this: Equipment, item: Option<Item>, amount: i32) -> Result<i32> {
    let p = handles::part_owner(this.0);
    let o = objects::item(cx, item.ok_or_else(Fault::null)?)?;
    engine(cx, |w| items::equipment_remove(w, p, &o.item, amount, true))
}

/// `EquipmentSlot.getIndex` (Equipment.java:206-228): the slots in their order.
pub fn equipment_slot_get_index(_cx: &Cx, this: crate::api::model::container::equipment::EquipmentSlot) -> Result<i32> {
    use crate::api::model::container::equipment::EquipmentSlot as S;
    Ok(match this {
        S::SLOT_LARGE_HELMET => 0,
        S::SLOT_PLATE_BODY => 1,
        S::SLOT_PLATE_LEGS => 2,
        S::SLOT_OFFHAND => 3,
        S::SLOT_MAINHAND => 4,
        S::SLOT_MEDIUM_HELMET => 5,
        S::SLOT_CHAIN_BODY => 6,
        S::SLOT_SKIRT => 7,
        S::SLOT_GLOVES => 8,
        S::SLOT_BOOTS => 9,
        S::SLOT_NECK => 10,
        S::SLOT_CAPE => 11,
        S::SLOT_AMMO => 12,
        S::SLOT_RING => 13,
    })
}

/// `Equipment.getNeckItem` (Equipment.java:74-76).
pub fn equipment_get_neck_item(cx: &Cx, this: Equipment) -> Result<Option<Item>> {
    equipment_get(cx, this, 10)
}

/// `Equipment.add` (Equipment.java:103-105), the engine's.
pub fn equipment_add(cx: &Cx, this: Equipment, item: Item) -> Result<i32> {
    let p = handles::part_owner(this.0);
    let item = objects::item(cx, item)?;
    crate::eng::engine(cx, |w| fastrsc_server::player::items::equipment_add(w, p, &item.item))
}

pub fn equipment_unequip_item_unequip_request(
    cx: &Cx,
    this: Equipment,
    request: crate::api::model::struct_::unequip_request::UnequipRequest,
) -> Result<bool> {
    equipment_unequip_item(cx, this, request, true)
}

/// `Equipment.unequipItem(request, updateClient)` (Equipment.java:174-185), the engine's; false for no item.
pub fn equipment_unequip_item(
    cx: &Cx,
    this: Equipment,
    request: crate::api::model::struct_::unequip_request::UnequipRequest,
    update_client: bool,
) -> Result<bool> {
    use fastrsc_server::content::ItemSource;
    let p = handles::part_owner(this.0);
    let request = cx.content().heap.get::<objects::WearRequest>(request.0)?;
    let Some(item) = request.item else { return Ok(false) };
    let from = match request.request_type {
        0 => ItemSource::Inventory,
        1 => ItemSource::Equipment,
        2 => ItemSource::Bank,
        _ => {
            return Err(crate::fault::Fault::with(
                crate::fault::Throwable::IllegalStateException,
                "an unequip request names its source once made",
            ));
        }
    };
    let item = objects::item(cx, item)?;
    let sound = request.sound.get();
    crate::eng::engine(cx, |w| fastrsc_server::player::items::unequip(w, p, &item.item, from, update_client, sound))
}

/// `Equipment.equipItem(request)` (Equipment.java:189-198), the engine's.
pub fn equipment_equip_item(
    cx: &Cx,
    this: Equipment,
    request: crate::api::model::struct_::equip_request::EquipRequest,
) -> Result<bool> {
    use fastrsc_server::content::ItemSource;
    let p = handles::part_owner(this.0);
    let request = cx.content().heap.get::<objects::WearRequest>(request.0)?;
    let from = if request.request_type == 1 { ItemSource::Bank } else { ItemSource::Inventory };
    let item = objects::item(cx, request.item.ok_or_else(crate::fault::Fault::null)?)?;
    let sound = request.sound.get();
    crate::eng::engine(cx, |w| fastrsc_server::player::items::equip(w, p, &item.item, from, true, sound))
}
