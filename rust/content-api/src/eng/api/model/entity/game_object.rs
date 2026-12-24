//! `GameObject` (model/entity/GameObject.java): a scenery or a boundary of the world's, or one content made and
//! the world has yet to register.

// What the facade's bodies not yet written name is kept with what those written do.
#![allow(dead_code)]

use crate::api::external::door_def::DoorDef;
use crate::api::external::game_object_def::GameObjectDef;
use crate::api::external::game_object_loc::GameObjectLoc;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
use crate::api::server_configuration::ServerConfiguration;
use crate::cx::Cx;
use crate::eng::api::external::game_object_loc;
use crate::eng::api::model::entity::entity;
use crate::eng::api::model::point;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::handle::{FromObj, Obj};
use fastrsc_server::model::ObjectId;
use fastrsc_server::model::mob::Attributes;
use fastrsc_world::spawn::SceneryLoc;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// An object content made (GameObject.java:38-51): its `GameObjectLoc`, and the world's object once registered.
pub(crate) struct MadeObject {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub direction: i32,
    pub r#type: i32,
    /// `GameObjectLoc.perm_id` and its owner (GameObjectLoc.java:9, :14).
    pub perm_id: i32,
    pub owner: Option<String>,
    pub registered: Cell<Option<ObjectId>>,
    /// Its attributes until the world has an object for it, which keeps them from then on.
    attributes: RefCell<Attributes>,
}

enum Which {
    Engine(ObjectId),
    Made(Rc<MadeObject>),
}

fn which(cx: &Cx, this: GameObject) -> Result<Which> {
    match handles::object_id(this) {
        Some(o) => Ok(Which::Engine(o)),
        None => Ok(Which::Made(cx.content().heap.get::<MadeObject>(this.0)?)),
    }
}

/// `GameObject.registered` (GameObject.java:60-63): the world's object of one content made, which
/// `World.registerGameObject` sets.
pub(crate) fn registered(cx: &Cx, this: GameObject, o: ObjectId) -> Result<()> {
    if let Which::Made(made) = which(cx, this)? {
        let held = match made.registered.replace(Some(o)) {
            Some(before) => world(cx, |w| std::mem::take(&mut w.scenery_changes.get_mut(before).attributes)),
            None => made.attributes.take(),
        };
        world(cx, |w| w.scenery_changes.get_mut(o).attributes = held);
    }
    Ok(())
}

/// `GameObject.getLoc`'s fields (GameObject.java:20-26): a made object's own, the world's object's otherwise.
pub(crate) fn loc(cx: &Cx, this: GameObject) -> Result<SceneryLoc> {
    Ok(match which(cx, this)? {
        Which::Engine(o) => world(cx, |w| w.scenery_changes.get(o).loc),
        Which::Made(made) => {
            SceneryLoc { id: made.id, x: made.x, y: made.y, direction: made.direction, r#type: made.r#type }
        }
    })
}

/// The world's object of a handle; none for one content made and not registered.
pub(crate) fn engine_object(cx: &Cx, this: GameObject) -> Result<Option<ObjectId>> {
    Ok(match which(cx, this)? {
        Which::Engine(o) => Some(o),
        Which::Made(made) => made.registered.get(),
    })
}

/// The world's object of a handle as it is when asked, for an event that runs later.
pub(crate) fn engine_object_later(cx: &Cx, this: GameObject) -> Result<impl Fn() -> Option<ObjectId> + 'static> {
    let which = which(cx, this)?;
    Ok(move || match &which {
        Which::Engine(o) => Some(*o),
        Which::Made(made) => made.registered.get(),
    })
}

/// `GameObject.getLocation` (GameObject.java:70-73): the world's object's tile, none before it is registered.
pub(crate) fn place(cx: &Cx, this: GameObject) -> Result<Option<(i32, i32)>> {
    Ok(engine_object(cx, this)?.map(|o| world(cx, |w| (w.scenery_changes.get(o).x(), w.scenery_changes.get(o).y()))))
}

/// `new GameObject(world, location, id, direction, type)` (GameObject.java:43-45): not yet of the world.
pub fn game_object_new(
    cx: &Cx,
    _world: World,
    location: Option<Point>,
    id: i32,
    direction: i32,
    r#type: i32,
) -> Result<GameObject> {
    let (x, y) = point::xy(location.ok_or_else(Fault::null)?)?;
    Ok(make(cx, SceneryLoc { id, x, y, direction, r#type }, id, None))
}

fn make(cx: &Cx, loc: SceneryLoc, perm_id: i32, owner: Option<String>) -> GameObject {
    cx.content().heap.alloc(MadeObject {
        id: loc.id,
        x: loc.x,
        y: loc.y,
        direction: loc.direction,
        r#type: loc.r#type,
        perm_id,
        owner,
        registered: Cell::new(None),
        attributes: RefCell::default(),
    })
}

/// `new GameObject(world, loc)` (GameObject.java:27-34): not yet of the world.
pub fn game_object_new_world_game_object_loc(cx: &Cx, _world: World, loc: GameObjectLoc) -> Result<GameObject> {
    let l = game_object_loc::get(cx, loc)?;
    Ok(make(cx, l.loc, l.perm_id, l.owner.clone()))
}

/// `new GameObject(world, location, id, direction, type, owner)` (GameObject.java:44-46).
pub fn game_object_new_world_point_i32_i32_i32_str(
    cx: &Cx,
    _world: World,
    location: Option<Point>,
    id: i32,
    direction: i32,
    r#type: i32,
    owner: Option<&str>,
) -> Result<GameObject> {
    let (x, y) = point::xy(location.ok_or_else(Fault::null)?)?;
    Ok(make(cx, SceneryLoc { id, x, y, direction, r#type }, id, owner.map(str::to_string)))
}

/// `GameObjectLoc.perm_id` of an object to register: a made object's own; the world's object's, which content
/// registered it with, else its id, as its view's location has it (GameObject.java:20-26).
pub(crate) fn perm_id(cx: &Cx, this: GameObject) -> Result<i32> {
    Ok(match which(cx, this)? {
        Which::Engine(o) => world(cx, |w| w.scenery_changes.get(o).perm_id),
        Which::Made(made) => made.perm_id,
    })
}

/// `GameObject.getLoc` (GameObject.java:205-207): a made object's own location; a view's is the world's object's,
/// with the id it stands in for and the owner content registered it with: the made object's, which upstream's
/// world keeps as the object (World.java:498-582), else its own id and nobody's (GameObject.java:20-26).
pub fn game_object_get_loc(cx: &Cx, this: GameObject) -> Result<GameObjectLoc> {
    Ok(match which(cx, this)? {
        Which::Engine(o) => {
            let (loc, perm_id, owner) = world(cx, |w| {
                let o = w.scenery_changes.get(o);
                (o.loc, o.perm_id, o.owner.clone())
            });
            game_object_loc::owned(cx, loc, perm_id, owner)
        }
        Which::Made(made) => {
            let loc = SceneryLoc { id: made.id, x: made.x, y: made.y, direction: made.direction, r#type: made.r#type };
            game_object_loc::owned(cx, loc, made.perm_id, made.owner.clone())
        }
    })
}

/// `GameObject.getOwner` (GameObject.java:185-187): of a view, the owner content registered the world's object with.
pub fn game_object_get_owner(cx: &Cx, this: GameObject) -> Result<Option<String>> {
    Ok(match which(cx, this)? {
        Which::Engine(o) => world(cx, |w| w.scenery_changes.get(o).owner.clone()),
        Which::Made(made) => made.owner.clone(),
    })
}

/// `GameObject.getGameObjectDef` (GameObject.java:201-203): the scenery of the object's id, a boundary's too.
pub fn game_object_get_game_object_def(cx: &Cx, this: GameObject) -> Result<Option<GameObjectDef>> {
    let id = game_object_get_id(cx, this)?;
    Ok(world(cx, |w| w.image.definitions.scenery(id).is_some())
        .then(|| GameObjectDef(handles::make(Tag::SceneryDef, id as u64))))
}

/// `GameObject.getDoorDef` (GameObject.java:197-199): the boundary of the object's id, a scenery's too.
pub fn game_object_get_door_def(cx: &Cx, this: GameObject) -> Result<Option<DoorDef>> {
    let id = game_object_get_id(cx, this)?;
    Ok(world(cx, |w| w.image.definitions.boundary(id).is_some())
        .then(|| DoorDef(handles::make(Tag::BoundaryDef, id as u64))))
}

/// Runs `f` on the object's attributes (Entity.java:24): the world's object's once there is one.
fn attributes<R>(cx: &Cx, this: GameObject, f: impl FnOnce(&mut Attributes) -> R) -> Result<R> {
    let o = match which(cx, this)? {
        Which::Engine(o) => o,
        Which::Made(made) => match made.registered.get() {
            Some(o) => o,
            None => return Ok(f(&mut made.attributes.borrow_mut())),
        },
    };
    Ok(world(cx, |w| f(&mut w.scenery_changes.get_mut(o).attributes)))
}

/// `Entity.getAttribute(string, fail)` (Entity.java:83-90).
pub fn game_object_get_attribute<T: FromObj>(
    cx: &Cx,
    this: GameObject,
    string: &str,
    fail: Option<T>,
) -> Result<Option<T>> {
    entity::attribute_as(attributes(cx, this, |a| a.0.get(string).cloned())?, fail)
}

/// `Entity.setAttribute` (Entity.java:96-98).
pub fn game_object_set_attribute(cx: &Cx, this: GameObject, string: &str, object: Obj) -> Result<()> {
    attributes(cx, this, |a| {
        a.0.insert(string.to_string(), entity::attribute_of(object));
    })
}

/// `Entity.removeAttribute` (Entity.java:92-94).
pub fn game_object_remove_attribute(cx: &Cx, this: GameObject, string: &str) -> Result<()> {
    attributes(cx, this, |a| {
        a.0.remove(string);
    })
}

pub fn game_object_get_id(cx: &Cx, this: GameObject) -> Result<i32> {
    Ok(match which(cx, this)? {
        Which::Engine(o) => world(cx, |w| w.scenery_changes.get(o).id()),
        Which::Made(made) => made.id,
    })
}

pub fn game_object_get_x(cx: &Cx, this: GameObject) -> Result<i32> {
    Ok(place(cx, this)?.ok_or_else(Fault::null)?.0)
}

pub fn game_object_get_y(cx: &Cx, this: GameObject) -> Result<i32> {
    Ok(place(cx, this)?.ok_or_else(Fault::null)?.1)
}

pub fn game_object_get_location(cx: &Cx, this: GameObject) -> Result<Option<Point>> {
    Ok(place(cx, this)?.map(|(x, y)| point::of(x, y)))
}

pub fn game_object_get_direction(cx: &Cx, this: GameObject) -> Result<i32> {
    Ok(match which(cx, this)? {
        Which::Engine(o) => world(cx, |w| w.scenery_changes.get(o).direction()),
        Which::Made(made) => made.direction,
    })
}

pub fn game_object_get_type(cx: &Cx, this: GameObject) -> Result<i32> {
    Ok(match which(cx, this)? {
        Which::Engine(o) => world(cx, |w| w.scenery_changes.get(o).r#type()),
        Which::Made(made) => made.r#type,
    })
}

/// `GameObject.isRemoved` (GameObject.java:229-231): false before it is registered.
pub fn game_object_is_removed(cx: &Cx, this: GameObject) -> Result<bool> {
    Ok(engine_object(cx, this)?.is_some_and(|o| world(cx, |w| w.scenery_changes.get(o).removed())))
}

pub fn game_object_get_world(cx: &Cx, this: GameObject) -> Result<World> {
    which(cx, this)?;
    Ok(World(handles::make(Tag::World, 0)))
}

pub fn game_object_get_config(cx: &Cx, this: GameObject) -> Result<ServerConfiguration> {
    which(cx, this)?;
    Ok(ServerConfiguration(handles::make(Tag::Config, 0)))
}
