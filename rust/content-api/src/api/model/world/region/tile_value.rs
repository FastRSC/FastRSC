#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.world.region.TileValue`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TileValue(pub Handle);
handle!(TileValue);
impl TileValue {
    pub fn diag_wall_val(self, cx: &Cx) -> Result<i16> {
        crate::eng::api::model::world::region::tile_value::tile_value_diag_wall_val(cx, self)
    }
    pub fn horizontal_wall_val(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::model::world::region::tile_value::tile_value_horizontal_wall_val(cx, self)
    }
    pub fn original_projectile_allowed(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::world::region::tile_value::tile_value_original_projectile_allowed(cx, self)
    }
    pub fn overlay(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::model::world::region::tile_value::tile_value_overlay(cx, self)
    }
    pub fn projectile_allowed(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::world::region::tile_value::tile_value_projectile_allowed(cx, self)
    }
    pub fn traversal_mask(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::model::world::region::tile_value::tile_value_traversal_mask(cx, self)
    }
    pub fn vertical_wall_val(self, cx: &Cx) -> Result<i8> {
        crate::eng::api::model::world::region::tile_value::tile_value_vertical_wall_val(cx, self)
    }
}
