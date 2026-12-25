//! `Entity` (model/entity/Entity.java): what its subclasses share.

use crate::api::model::entity::entity::Entity;
use crate::api::model::point::Point;
use crate::cx::Cx;
use crate::eng::api::model::entity::game_object;
use crate::eng::api::model::point;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result, Throwable};
use crate::handle::{FromObj, Handle, Obj};
use fastrsc_server::model::mob::Attribute;
use fastrsc_server::model::{GameWorld, MobRef};
use std::rc::Rc;

/// `Entity.getLocation` of any entity: none for an object content made and has not registered.
pub(crate) fn location(cx: &Cx, e: Handle) -> Result<Option<(i32, i32)>> {
    if handles::is(e, Tag::Player) {
        let p = handles::player_id(e)?;
        Ok(Some(world(cx, |w| (w.player(p).mob.x, w.player(p).mob.y))))
    } else if handles::is(e, Tag::Npc) {
        let n = handles::npc_id(e)?;
        Ok(Some(world(cx, |w| (w.npc(n).mob.x, w.npc(n).mob.y))))
    } else if let Some(g) = handles::ground_item_id(e) {
        Ok(Some(world(cx, |w| (w.ground.get(g).x, w.ground.get(g).y))))
    } else if e == Handle::UNSET {
        Err(Fault::null())
    } else if handles::is(e, Tag::Object) || handles::is(e, Tag::Heap) {
        game_object::place(cx, crate::api::model::entity::game_object::GameObject(e))
    } else {
        Err(Fault::new(Throwable::ClassCastException))
    }
}

/// `Entity.withinRange(Point, radius)` (Entity.java:55-59): within the square of that radius.
pub(crate) fn within_range_point(cx: &Cx, this: Handle, point: Option<Point>, radius: i32) -> Result<bool> {
    let (x, y) = location(cx, this)?.ok_or_else(Fault::null)?;
    let (px, py) = point::xy(point.ok_or_else(Fault::null)?)?;
    Ok(x.wrapping_sub(px).wrapping_abs() <= radius && y.wrapping_sub(py).wrapping_abs() <= radius)
}

/// `Entity.withinRange(Entity, radius)` (Entity.java:61-63).
pub(crate) fn within_range_entity(cx: &Cx, this: Handle, e: Option<Entity>, radius: i32) -> Result<bool> {
    let at = location(cx, e.ok_or_else(Fault::null)?.0)?.map(|(x, y)| point::of(x, y));
    within_range_point(cx, this, at, radius)
}

/// `Entity.withinRange90Deg(Entity, radius)` (Entity.java:111-119): along one axis.
pub(crate) fn within_range_90_deg(cx: &Cx, this: Handle, e: Entity, radius: i32) -> Result<bool> {
    let (ex, ey) = location(cx, e.0)?.ok_or_else(Fault::null)?;
    let (x, y) = location(cx, this)?.ok_or_else(Fault::null)?;
    let (dx, dy) = (x.wrapping_sub(ex).wrapping_abs(), y.wrapping_sub(ey).wrapping_abs());
    Ok(dx <= radius && dy == 0 || dx == 0 && dy <= radius)
}

/// `Mob.withinRange(Entity)` (Mob.java:367-372): within the view range by distance; false for none.
pub(crate) fn within_view_range(cx: &Cx, this: Handle, e: Option<Entity>) -> Result<bool> {
    let Some(e) = e else { return Ok(false) };
    let (x, y) = location(cx, this)?.ok_or_else(Fault::null)?;
    let (ex, ey) = location(cx, e.0)?.ok_or_else(Fault::null)?;
    let radius = world(cx, |w: &mut fastrsc_server::model::GameWorld| w.config.client.view_distance * 8 - 1);
    Ok(point::distance(x, y, ex, ey) <= radius)
}

/// `Mob.face(Entity)` (Mob.java:401-412): the tile to face; none for no entity or one with no place.
pub(crate) fn facing(cx: &Cx, entity: Option<Entity>) -> Result<Option<(i32, i32)>> {
    match entity {
        None => Ok(None),
        Some(e) => location(cx, e.0),
    }
}

/// An `Object` as the engine's attribute map keeps it: a boxed primitive or a string as itself, which the engine
/// reads too; anything else as content handed it, kept past the regions that made it.
pub(crate) fn attribute_of(x: Obj) -> Attribute {
    if matches!(x, Obj::Any(_) | Obj::Handle(_)) {
        crate::regions::escaped();
    }
    match x {
        Obj::Bool(x) => Rc::new(x),
        Obj::Char(x) => Rc::new(x),
        Obj::Int(x) => Rc::new(x),
        Obj::Long(x) => Rc::new(x),
        Obj::Double(x) => Rc::new(x),
        Obj::Str(x) => Rc::new(x),
        Obj::Any(x) => x,
        x @ (Obj::Null | Obj::Handle(_) | Obj::Enum(..)) => Rc::new(x),
    }
}

fn obj_of(a: &Attribute) -> Obj {
    if let Some(x) = a.downcast_ref::<bool>() {
        Obj::Bool(*x)
    } else if let Some(x) = a.downcast_ref::<char>() {
        Obj::Char(*x)
    } else if let Some(x) = a.downcast_ref::<i32>() {
        Obj::Int(*x)
    } else if let Some(x) = a.downcast_ref::<i64>() {
        Obj::Long(*x)
    } else if let Some(x) = a.downcast_ref::<f64>() {
        Obj::Double(*x)
    } else if let Some(x) = a.downcast_ref::<String>() {
        Obj::Str(x.clone())
    } else if let Some(x) = a.downcast_ref::<Obj>() {
        x.clone()
    } else {
        Obj::Any(a.clone())
    }
}

/// `Mob.getAttribute(string, fail)` (Mob.java:407-415, Entity.java:83-90): the mob's attribute, `fail` for none or
/// null; one of another class than the caller's is its cast's `ClassCastException`. The `poisonEvent` attribute is
/// the engine's running poison, none while none runs.
pub(crate) fn get_attribute<T: FromObj>(cx: &Cx, m: MobRef, key: &str, fail: Option<T>) -> Result<Option<T>> {
    if key == "poisonEvent" {
        return match world(cx, |w: &mut GameWorld| w.mob(m).poison_event) {
            None => Ok(fail),
            Some(_) => {
                let view = crate::eng::api::event::rsc::impl_::poison_event::view(cx, m);
                T::from_obj(Obj::Handle(view)).map(Some).ok_or_else(|| {
                    Fault::with(Throwable::ClassCastException, "the poisonEvent attribute is a PoisonEvent")
                })
            }
        };
    }
    attribute_as(world(cx, |w: &mut GameWorld| w.mob(m).attributes.get(&key.to_string()).cloned()), fail)
}

/// An attribute as its reader's class (Entity.java:83-90): `fail` for none or null; one of another class is its
/// cast's `ClassCastException`.
pub(crate) fn attribute_as<T: FromObj>(held: Option<Attribute>, fail: Option<T>) -> Result<Option<T>> {
    match held.as_ref().map(obj_of) {
        None | Some(Obj::Null) => Ok(fail),
        Some(x) => T::from_obj(x).map(Some).ok_or_else(|| Fault::new(Throwable::ClassCastException)),
    }
}

/// `Entity.setAttribute` (Entity.java:96-98).
pub(crate) fn set_attribute(cx: &Cx, m: MobRef, key: &str, x: Obj) {
    world(cx, |w: &mut GameWorld| {
        w.mob_mut(m).attributes.put(key.to_string(), attribute_of(x));
    });
}

/// `Entity.removeAttribute` (Entity.java:92-94).
pub(crate) fn remove_attribute(cx: &Cx, m: MobRef, key: &str) {
    world(cx, |w: &mut GameWorld| {
        w.mob_mut(m).attributes.remove(&key.to_string());
    });
}
