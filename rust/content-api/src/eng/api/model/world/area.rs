//! `Area` (model/world/Area.java): a rectangle of tiles content made.

use crate::api::model::point::Point;
use crate::api::model::world::area::Area;
use crate::cx::Cx;
use crate::eng::api::model::point;
use crate::fault::{Fault, Result};
use std::rc::Rc;

pub(crate) struct AreaObj {
    pub min_x: i32,
    pub max_x: i32,
    pub min_y: i32,
    pub max_y: i32,
}

fn get(cx: &Cx, this: Area) -> Result<Rc<AreaObj>> {
    cx.content().heap.get::<AreaObj>(this.0)
}

pub fn area_new(cx: &Cx, min_x: i32, max_x: i32, min_y: i32, max_y: i32) -> Result<Area> {
    Ok(cx.content().heap.alloc(AreaObj { min_x, max_x, min_y, max_y }))
}

pub fn area_get_min_x(cx: &Cx, this: Area) -> Result<i32> {
    Ok(get(cx, this)?.min_x)
}

pub fn area_get_max_x(cx: &Cx, this: Area) -> Result<i32> {
    Ok(get(cx, this)?.max_x)
}

pub fn area_get_min_y(cx: &Cx, this: Area) -> Result<i32> {
    Ok(get(cx, this)?.min_y)
}

pub fn area_get_max_y(cx: &Cx, this: Area) -> Result<i32> {
    Ok(get(cx, this)?.max_y)
}

/// `Area.inBounds` (Area.java:57-61): strictly inside, the edges out.
pub fn area_in_bounds(cx: &Cx, this: Area, p: Option<Point>) -> Result<bool> {
    let a = get(cx, this)?;
    let (x, y) = point::xy(p.ok_or_else(Fault::null)?)?;
    Ok(x > a.min_x && x < a.max_x && y > a.min_y && y < a.max_y)
}
