//! `RegionManager` (model/world/region/RegionManager.java): the world's regions by tile.

use crate::api::model::point::Point;
use crate::api::model::world::region::region::Region;
use crate::api::model::world::region::region_manager::RegionManager;
use crate::cx::Cx;
use crate::eng::api::model::point;
use crate::eng::api::model::world::region::region;
use crate::fault::{Fault, Result};

/// `RegionManager.getRegion(x, y)` (RegionManager.java:17-19).
pub fn region_manager_get_region_i32_i32(cx: &Cx, _this: RegionManager, x: i32, y: i32) -> Result<Region> {
    Ok(region::of(cx, x, y))
}

pub fn region_manager_get_region(cx: &Cx, this: RegionManager, object_coordinates: Option<Point>) -> Result<Region> {
    let (x, y) = point::xy(object_coordinates.ok_or_else(Fault::null)?)?;
    region_manager_get_region_i32_i32(cx, this, x, y)
}
