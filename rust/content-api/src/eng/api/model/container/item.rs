//! `Item` (model/container/Item.java): a view over an engine item, or one content made.

use crate::api::external::item_definition::ItemDefinition;
use crate::api::model::container::item::Item;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::objects::{self, ItemObj};
use crate::eng::world;
use crate::fault::Result;
use crate::handle::Obj;

pub fn item_new(cx: &Cx, catalog_id: i32) -> Result<Item> {
    Ok(objects::item_made(cx, catalog_id, 1, false))
}

pub fn item_new_i32_i32(cx: &Cx, catalog_id: i32, amount: i32) -> Result<Item> {
    Ok(objects::item_made(cx, catalog_id, amount, false))
}

pub fn item_new_i32_i32_bool(cx: &Cx, catalog_id: i32, amount: i32, noted: bool) -> Result<Item> {
    Ok(objects::item_made(cx, catalog_id, amount, noted))
}

pub fn item_get_catalog_id(cx: &Cx, this: Item) -> Result<i32> {
    Ok(objects::item(cx, this)?.item.id())
}

/// `Item.getAmount`: a slot's item named with an amount of its own has that amount.
pub fn item_get_amount(cx: &Cx, this: Item) -> Result<i32> {
    let o = objects::item(cx, this)?;
    Ok(o.amount.unwrap_or_else(|| o.item.amount()))
}

pub fn item_get_noted(cx: &Cx, this: Item) -> Result<bool> {
    Ok(objects::item(cx, this)?.item.noted())
}

pub fn item_is_wielded(cx: &Cx, this: Item) -> Result<bool> {
    Ok(objects::item(cx, this)?.item.wielded())
}

pub fn item_set_wielded(cx: &Cx, this: Item, wielded: bool) -> Result<()> {
    objects::item(cx, this)?.item.set_wielded(wielded);
    Ok(())
}

/// `Item.equals`: the same catalog id and notedness.
pub fn item_equals(cx: &Cx, this: Item, o: Obj) -> Result<bool> {
    let me = objects::item(cx, this)?;
    let Obj::Handle(h) = o else { return Ok(false) };
    let Some(other) = cx.content().heap.try_get::<ItemObj>(h) else { return Ok(false) };
    Ok(other.item.id() == me.item.id() && other.item.noted() == me.item.noted())
}

/// `Item.getDef` (Item.java:176-178): none for an id the world does not define.
pub fn item_get_def(cx: &Cx, this: Item, _world: World) -> Result<Option<ItemDefinition>> {
    let id = objects::item(cx, this)?.item.id();
    Ok(world(cx, |w| {
        fastrsc_server::player::items::def(w, id).map(|_| ItemDefinition(handles::make(Tag::ItemDef, id as u64)))
    }))
}

/// `Item.getItemStatus` (Item.java:145-147): the item's own state, the same item.
pub fn item_get_item_status(cx: &Cx, this: Item) -> Result<crate::api::model::container::item_status::ItemStatus> {
    objects::item(cx, this)?;
    Ok(crate::api::model::container::item_status::ItemStatus(this.0))
}

/// `Item.setCatalogId` (Item.java:214-216).
pub fn item_set_catalog_id(cx: &Cx, this: Item, newid: i32) -> Result<()> {
    objects::item(cx, this)?.item.set_id(newid);
    Ok(())
}

/// `EntityHandler.getItemEdibleHeals` of the item's id (Item.java:181-183).
fn heals(cx: &Cx, this: Item, _world: World) -> Result<i32> {
    let id = objects::item(cx, this)?.item.id();
    Ok(crate::eng::world(cx, |w| w.image.definitions.item_edible_heals.get(&id).copied().unwrap_or(0)))
}

/// `Item.isEdible` (Item.java:181-183).
pub fn item_is_edible(cx: &Cx, this: Item, world: World) -> Result<bool> {
    Ok(heals(cx, this, world)? > 0)
}

/// `Item.eatingHeals` (Item.java:186-191).
pub fn item_eating_heals(cx: &Cx, this: Item, world: World) -> Result<i32> {
    Ok(heals(cx, this, world)?.max(0))
}

/// `Item.canLevelDependentHeal` (Item.java:194-202): cooked meat, bread and every pie, where the world has it so.
pub fn item_can_level_dependent_heal(cx: &Cx, this: Item, world_: World) -> Result<bool> {
    if !item_is_edible(cx, this, world_)? {
        return Ok(false);
    }
    let id = objects::item(cx, this)?.item.id();
    if !world(cx, |w| w.config.retro.meat_heal_level_dependent) {
        return Ok(false);
    }
    if id == crate::api::constants::item_id::ItemId::COOKEDMEAT.id()
        || id == crate::api::constants::item_id::ItemId::BREAD.id()
    {
        return Ok(true);
    }
    let name = world(cx, |w| fastrsc_server::player::items::def(w, id).and_then(|d| d.name.clone()))
        .ok_or_else(crate::fault::Fault::null)?;
    Ok(fastrsc_java::string::to_lower_case(&name).contains("pie"))
}

/// `Item.getCookingDef` (Item.java:224-226).
pub fn item_get_cooking_def(
    cx: &Cx,
    this: Item,
    world: World,
) -> Result<Option<crate::api::external::item_cooking_def::ItemCookingDef>> {
    let id = objects::item(cx, this)?.item.id();
    let handler = world.get_server(cx)?.get_entity_handler(cx)?;
    crate::eng::api::external::entity_handler::entity_handler_get_item_cooking_def(cx, handler, id)
}

/// `Item.getUnIdentHerbDef` (Item.java:229-231).
pub fn item_get_un_ident_herb_def(
    cx: &Cx,
    this: Item,
    world: World,
) -> Result<Option<crate::api::external::item_un_ident_herb_def::ItemUnIdentHerbDef>> {
    let id = objects::item(cx, this)?.item.id();
    let handler = world.get_server(cx)?.get_entity_handler(cx)?;
    crate::eng::api::external::entity_handler::entity_handler_get_item_un_ident_herb_def(cx, handler, id)
}

/// `Item.Ids` (Item.java:71-116): the world's ids of the container items content has asked the id of, from 1 in the
/// order asked; an id names its item for as long as a container holds it.
struct Ids {
    next: std::cell::Cell<i64>,
    ids: std::cell::RefCell<std::collections::HashMap<*const fastrsc_server::model::player::Item, i64>>,
    items: std::cell::RefCell<std::collections::HashMap<i64, std::rc::Weak<fastrsc_server::model::player::Item>>>,
}

impl crate::cx::Statics for Ids {
    fn init(_cx: &Cx) -> Result<Ids> {
        Ok(Ids { next: std::cell::Cell::new(1), ids: Default::default(), items: Default::default() })
    }
}

impl Ids {
    fn id(&self, item: &fastrsc_server::model::player::ItemRef) -> i64 {
        let at = std::rc::Rc::as_ptr(item);
        let mut items = self.items.borrow_mut();
        let mut ids = self.ids.borrow_mut();
        if let Some(id) = ids.get(&at).copied() {
            // An address names the item an id was given, or one made since where that one was.
            if items.get(&id).and_then(std::rc::Weak::upgrade).is_some() {
                return id;
            }
            items.remove(&id);
        }
        let id = self.next.get();
        self.next.set(id + 1);
        ids.insert(at, id);
        items.insert(id, std::rc::Rc::downgrade(item));
        id
    }

    fn item(&self, id: i64) -> Option<fastrsc_server::model::player::ItemRef> {
        self.items.borrow().get(&id).and_then(std::rc::Weak::upgrade)
    }
}

/// `Item.ITEM_ID_UNASSIGNED` (Item.java:17).
const ITEM_ID_UNASSIGNED: i64 = -1;

/// `Item.getItemId` (Item.java:219-221): the world's id of a container's item; unassigned for one content made.
pub fn item_get_item_id(cx: &Cx, this: Item) -> Result<i64> {
    let o = objects::item(cx, this)?;
    if !o.assigned {
        return Ok(ITEM_ID_UNASSIGNED);
    }
    Ok(cx.statics::<Ids>()?.id(&o.item))
}

/// `new Item(catalogId, amount, noted, itemId)` (Item.java:44-63): an item id names the container's item that
/// `getItemId` gave it, the item made being that item at this amount.
pub fn item_new_i32_i32_bool_i64(cx: &Cx, catalog_id: i32, amount: i32, noted: bool, item_id: i64) -> Result<Item> {
    if item_id == ITEM_ID_UNASSIGNED {
        return item_new_i32_i32_bool(cx, catalog_id, amount, noted);
    }
    // The id is the running script's world's: none names an item off a script.
    let held = if cx.context().is_ok() { cx.statics::<Ids>()?.item(item_id) } else { None };
    match held.filter(|held| held.id() == catalog_id && held.noted() == noted) {
        Some(item) => Ok(cx.content().heap.alloc(ItemObj { item, assigned: true, amount: Some(amount) })),
        None => Err(fastrsc_server::not_built::unreachable(
            "content makes an Item by item id only in a plugin, from one it has just read off the same container (Item.java:61-68)",
        )
        .into()),
    }
}
