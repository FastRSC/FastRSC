//! `TileValue` (model/world/region/TileValue.java): a tile as `World.getTile` read it.

use crate::api::model::world::region::tile_value::TileValue;
use crate::cx::Cx;
use crate::fault::Result;

/// The fields `getTile` sets; the others keep a new object's zeroes.
pub(crate) struct Tile {
    pub(crate) traversal_mask: i8,
    pub(crate) projectile_allowed: bool,
    pub(crate) overlay: i8,
}

pub fn tile_value_traversal_mask(cx: &Cx, this: TileValue) -> Result<i8> {
    Ok(cx.content().heap.get::<Tile>(this.0)?.traversal_mask)
}

pub fn tile_value_projectile_allowed(cx: &Cx, this: TileValue) -> Result<bool> {
    Ok(cx.content().heap.get::<Tile>(this.0)?.projectile_allowed)
}

pub fn tile_value_overlay(cx: &Cx, this: TileValue) -> Result<i8> {
    Ok(cx.content().heap.get::<Tile>(this.0)?.overlay)
}

pub fn tile_value_diag_wall_val(cx: &Cx, this: TileValue) -> Result<i16> {
    cx.content().heap.get::<Tile>(this.0).map(|_| 0)
}

pub fn tile_value_horizontal_wall_val(cx: &Cx, this: TileValue) -> Result<i8> {
    cx.content().heap.get::<Tile>(this.0).map(|_| 0)
}

pub fn tile_value_vertical_wall_val(cx: &Cx, this: TileValue) -> Result<i8> {
    cx.content().heap.get::<Tile>(this.0).map(|_| 0)
}

pub fn tile_value_original_projectile_allowed(cx: &Cx, this: TileValue) -> Result<bool> {
    cx.content().heap.get::<Tile>(this.0).map(|_| false)
}
