//! `orsc.graphics.three.CollisionFlag`: the bits of a tile's collision flags.

pub const WALL_NORTH: i32 = 1;
pub const WALL_EAST: i32 = 1 << 1;
pub const WALL_SOUTH: i32 = 1 << 2;
pub const WALL_WEST: i32 = 1 << 3;
pub const FULL_BLOCK_A: i32 = 1 << 4;
pub const FULL_BLOCK_B: i32 = 1 << 5;
pub const FULL_BLOCK_C: i32 = 1 << 6;
pub const OBJECT: i32 = 1 << 7;
