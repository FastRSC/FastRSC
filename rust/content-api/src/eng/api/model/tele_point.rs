//! `TelePoint` (model/TelePoint.java): where an object's command takes a player, a point with that command.

use crate::api::model::tele_point::TelePoint;
use crate::cx::Cx;
use crate::fault::Result;
use std::rc::Rc;

pub(crate) struct TelePointObj {
    pub x: i32,
    pub y: i32,
    #[allow(dead_code)]
    pub command: Option<String>,
}

/// `new TelePoint(x, y, command)` (TelePoint.java:8-11): each coordinate through `short`, as a point's
/// (Point.java:31-37).
pub(crate) fn made(cx: &Cx, x: i32, y: i32, command: Option<String>) -> TelePoint {
    cx.content().heap.alloc(TelePointObj { x: i32::from(x as i16), y: i32::from(y as i16), command })
}

fn get(cx: &Cx, this: TelePoint) -> Result<Rc<TelePointObj>> {
    cx.content().heap.get::<TelePointObj>(this.0)
}

pub fn tele_point_get_x(cx: &Cx, this: TelePoint) -> Result<i32> {
    Ok(get(cx, this)?.x)
}

pub fn tele_point_get_y(cx: &Cx, this: TelePoint) -> Result<i32> {
    Ok(get(cx, this)?.y)
}
