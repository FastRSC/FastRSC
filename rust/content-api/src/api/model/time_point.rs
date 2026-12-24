use crate::api::model::point::Point;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.TimePoint`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TimePoint(pub Handle);
handle!(TimePoint);
impl TimePoint {
    pub fn get_location(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::time_point::time_point_get_location(cx, self)
    }
    pub fn get_timestamp(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::model::time_point::time_point_get_timestamp(cx, self)
    }
    pub fn new(cx: &Cx, _x: i32, _y: i32, _timestamp: i64) -> Result<TimePoint> {
        crate::eng::api::model::time_point::time_point_new(cx, _x, _y, _timestamp)
    }
}
