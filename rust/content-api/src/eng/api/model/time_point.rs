//! `TimePoint` (model/TimePoint.java): a tile and when, the tile through a short as a `Point`'s.

use crate::api::model::point::Point;
use crate::api::model::time_point::TimePoint;
use crate::cx::Cx;
use crate::eng::api::model::point;
use crate::fault::Result;

struct At {
    location: Point,
    timestamp: i64,
}

pub fn time_point_new(cx: &Cx, x: i32, y: i32, timestamp: i64) -> Result<TimePoint> {
    let location = point::location(cx, i32::from(x as i16), i32::from(y as i16))?;
    Ok(cx.content().heap.alloc(At { location, timestamp }))
}

pub fn time_point_get_location(cx: &Cx, this: TimePoint) -> Result<Option<Point>> {
    Ok(Some(cx.content().heap.get::<At>(this.0)?.location))
}

pub fn time_point_get_timestamp(cx: &Cx, this: TimePoint) -> Result<i64> {
    Ok(cx.content().heap.get::<At>(this.0)?.timestamp)
}
