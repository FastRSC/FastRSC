use crate::api::model::point::Point;
use crate::api::model::world::region::region::Region;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.world.region.RegionManager`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RegionManager(pub Handle);
handle!(RegionManager);
impl RegionManager {
    pub fn get_region(self, cx: &Cx, _object_coordinates: Option<Point>) -> Result<Region> {
        crate::eng::api::model::world::region::region_manager::region_manager_get_region(cx, self, _object_coordinates)
    }
    pub fn get_region_i32_i32(self, cx: &Cx, _x: i32, _y: i32) -> Result<Region> {
        crate::eng::api::model::world::region::region_manager::region_manager_get_region_i32_i32(cx, self, _x, _y)
    }
}
