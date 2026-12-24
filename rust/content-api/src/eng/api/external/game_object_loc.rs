//! `GameObjectLoc` (external/GameObjectLoc.java): where an object stands and what it is, made by content or read
//! off an object.

use crate::api::external::game_object_loc::GameObjectLoc;
use crate::api::model::point::Point;
use crate::cx::Cx;
use crate::eng::api::model::point;
use crate::fault::Result;
use fastrsc_world::spawn::SceneryLoc;
use std::rc::Rc;

pub(crate) struct LocObj {
    pub loc: SceneryLoc,
    /// `perm_id`: the id of the object this one stands in for.
    pub perm_id: i32,
    /// `owner` (GameObjectLoc.java:14): none unless its maker named one.
    pub owner: Option<String>,
}

/// A location content holds.
pub(crate) fn made(cx: &Cx, loc: SceneryLoc, perm_id: i32) -> GameObjectLoc {
    owned(cx, loc, perm_id, None)
}

/// A location content holds, with the owner its maker named.
pub(crate) fn owned(cx: &Cx, loc: SceneryLoc, perm_id: i32, owner: Option<String>) -> GameObjectLoc {
    cx.content().heap.alloc(LocObj { loc, perm_id, owner })
}

pub(crate) fn get(cx: &Cx, this: GameObjectLoc) -> Result<Rc<LocObj>> {
    cx.content().heap.get::<LocObj>(this.0)
}

/// `new GameObjectLoc(id, location, direction, type)` (GameObjectLoc.java:16-18): the id its own `perm_id`.
pub fn game_object_loc_new(cx: &Cx, id: i32, location: Point, direction: i32, r#type: i32) -> Result<GameObjectLoc> {
    let (x, y) = point::xy(location)?;
    Ok(made(cx, SceneryLoc { id, x, y, direction, r#type }, id))
}

pub fn game_object_loc_get_location(cx: &Cx, this: GameObjectLoc) -> Result<Option<Point>> {
    let l = get(cx, this)?;
    Ok(Some(point::of(l.loc.x, l.loc.y)))
}

pub fn game_object_loc_get_x(cx: &Cx, this: GameObjectLoc) -> Result<i32> {
    Ok(get(cx, this)?.loc.x)
}

pub fn game_object_loc_get_y(cx: &Cx, this: GameObjectLoc) -> Result<i32> {
    Ok(get(cx, this)?.loc.y)
}
