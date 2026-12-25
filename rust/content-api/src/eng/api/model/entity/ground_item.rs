//! `GroundItem` (model/entity/GroundItem.java): an item lying in the world, the engine's.

use crate::api::external::item_definition::ItemDefinition;
use crate::api::external::item_loc::ItemLoc;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::external::item_loc;
use crate::eng::api::model::entity::entity;
use crate::eng::api::model::point;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_server::model::ItemId;
use fastrsc_server::player::items;

fn id(this: GroundItem) -> Result<ItemId> {
    handles::ground_item_id(this).ok_or_else(Fault::null)
}

pub fn ground_item_get_id(cx: &Cx, this: GroundItem) -> Result<i32> {
    let g = id(this)?;
    Ok(world(cx, |w| w.ground.get(g).id))
}

pub fn ground_item_get_x(cx: &Cx, this: GroundItem) -> Result<i32> {
    let g = id(this)?;
    Ok(world(cx, |w| w.ground.get(g).x))
}

pub fn ground_item_get_y(cx: &Cx, this: GroundItem) -> Result<i32> {
    let g = id(this)?;
    Ok(world(cx, |w| w.ground.get(g).y))
}

pub fn ground_item_get_location(cx: &Cx, this: GroundItem) -> Result<Option<Point>> {
    let g = id(this)?;
    Ok(Some(world(cx, |w| point::of(w.ground.get(g).x, w.ground.get(g).y))))
}

pub fn ground_item_get_amount(cx: &Cx, this: GroundItem) -> Result<i32> {
    let g = id(this)?;
    Ok(world(cx, |w| w.ground.get(g).amount))
}

pub fn ground_item_is_removed(cx: &Cx, this: GroundItem) -> Result<bool> {
    let g = id(this)?;
    Ok(world(cx, |w| w.ground.get(g).removed))
}

/// `GroundItem.getDef` (GroundItem.java:103-105): none for an id the world does not define.
pub fn ground_item_get_def(cx: &Cx, this: GroundItem) -> Result<Option<ItemDefinition>> {
    let g = id(this)?;
    Ok(world(cx, |w| {
        let id = w.ground.get(g).id;
        items::def(w, id).map(|_| ItemDefinition(handles::make(Tag::ItemDef, id as u64)))
    }))
}

pub fn ground_item_new(
    cx: &Cx,
    world: World,
    id: i32,
    x: i32,
    y: i32,
    amount: i32,
    owner: Option<Player>,
) -> Result<GroundItem> {
    ground_item_new_world_i32_i32_i32_i32_player_bool(cx, world, id, x, y, amount, owner, false)
}

/// `new GroundItem(world, id, x, y, amount, owner, noted)` (GroundItem.java:56-74), the engine's `placeItem`: one
/// of an item that neither stacks nor is noted, none of an id the world does not define; what a script lays is its
/// player's to have left.
#[allow(clippy::too_many_arguments)]
pub fn ground_item_new_world_i32_i32_i32_i32_player_bool(
    cx: &Cx,
    _world: World,
    id: i32,
    x: i32,
    y: i32,
    amount: i32,
    owner: Option<Player>,
    noted: bool,
) -> Result<GroundItem> {
    let owner = owner.map(handles::player_id).transpose()?;
    let acting = crate::eng::rt::detached::acting(cx);
    Ok(handles::ground_item(world(cx, |w| {
        let laid = match items::def(w, id) {
            None => 0,
            Some(d) if d.is_stackable || noted => amount,
            Some(_) => 1,
        };
        let g = w.place_item(id, laid, noted, owner, x, y);
        match acting {
            Some(from) => w.left(g, from, fastrsc_server::audit::audit_log::LAID),
            None => g,
        }
    })))
}

/// `GroundItem.remove` (GroundItem.java:132-145), the engine's `unregisterItem`. Taken away by a script that acts
/// for a player, it is that player's take, linked to the player it left as the engine's take is;
/// a deliberate deviation (design §2, D-handovers-saved-together).
pub fn ground_item_remove(cx: &Cx, this: GroundItem) -> Result<()> {
    let g = id(this)?;
    let acting = crate::eng::rt::detached::acting(cx);
    world(cx, |w| {
        let lying = !w.ground.get(g).removed;
        w.unregister_item(g);
        if lying
            && w.ground.get(g).removed
            && let Some(acting) = acting
        {
            w.took(acting, g);
        }
    });
    Ok(())
}

/// `Entity.getAttribute(string, fail)` (Entity.java:83-90), of the item's own attributes.
pub fn ground_item_get_attribute<T: crate::handle::FromObj>(
    cx: &Cx,
    this: GroundItem,
    string: &str,
    fail: Option<T>,
) -> Result<Option<T>> {
    let g = id(this)?;
    entity::attribute_as(world(cx, |w| w.ground.get(g).attributes.0.get(string).cloned()), fail)
}

/// `Entity.setAttribute` (Entity.java:96-98).
pub fn ground_item_set_attribute(cx: &Cx, this: GroundItem, string: &str, object: crate::handle::Obj) -> Result<()> {
    let g = id(this)?;
    world(cx, |w| {
        w.ground.get_mut(g).attributes.0.insert(string.to_string(), entity::attribute_of(object));
    });
    Ok(())
}

/// `GroundItem.getLoc` (GroundItem.java:177-179): the world spawn it stands for, none for a drop.
pub fn ground_item_get_loc(cx: &Cx, this: GroundItem) -> Result<Option<ItemLoc>> {
    let g = id(this)?;
    Ok(world(cx, |w| w.ground.get(g).loc).map(|loc| item_loc::made(cx, loc)))
}

/// `new GroundItem(world, loc)` (GroundItem.java:76-82), the engine's `placeSpawn`.
pub fn ground_item_new_world_item_loc(cx: &Cx, _world: World, loc: ItemLoc) -> Result<GroundItem> {
    let loc = item_loc::get(cx, loc)?.loc;
    Ok(handles::ground_item(world(cx, |w| w.place_spawn(loc))))
}
