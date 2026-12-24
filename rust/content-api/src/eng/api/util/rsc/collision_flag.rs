//! `CollisionFlag` (util/rsc/CollisionFlag.java:3-24): a tile's traversal bits.

use crate::cx::Cx;
use crate::fault::Result;

const WALL_NORTH: i32 = 1;
const WALL_EAST: i32 = 1 << 1;
const WALL_SOUTH: i32 = 1 << 2;
const WALL_WEST: i32 = 1 << 3;
const FULL_BLOCK: i32 = (1 << 4) | (1 << 5) | (1 << 6);

pub fn full_block(_cx: &Cx) -> Result<i32> {
    Ok(FULL_BLOCK)
}

pub fn west_blocked(_cx: &Cx) -> Result<i32> {
    Ok(FULL_BLOCK | WALL_WEST)
}

pub fn south_blocked(_cx: &Cx) -> Result<i32> {
    Ok(FULL_BLOCK | WALL_SOUTH)
}

pub fn north_blocked(_cx: &Cx) -> Result<i32> {
    Ok(FULL_BLOCK | WALL_NORTH)
}

pub fn east_blocked(_cx: &Cx) -> Result<i32> {
    Ok(FULL_BLOCK | WALL_EAST)
}
