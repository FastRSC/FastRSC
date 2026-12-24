use crate::api::model::point::Point;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.world.Area`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Area(pub Handle);
handle!(Area);
impl Area {
    pub fn get_max_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::area::area_get_max_x(cx, self)
    }
    pub fn get_max_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::area::area_get_max_y(cx, self)
    }
    pub fn get_min_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::area::area_get_min_x(cx, self)
    }
    pub fn get_min_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::world::area::area_get_min_y(cx, self)
    }
    pub fn in_bounds(self, cx: &Cx, _p: Option<Point>) -> Result<bool> {
        crate::eng::api::model::world::area::area_in_bounds(cx, self, _p)
    }
    pub fn new(cx: &Cx, _min_x: i32, _max_x: i32, _min_y: i32, _max_y: i32) -> Result<Area> {
        crate::eng::api::model::world::area::area_new(cx, _min_x, _max_x, _min_y, _max_y)
    }
}
