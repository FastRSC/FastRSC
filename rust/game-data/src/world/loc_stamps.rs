//! `LocStamps`: the collision a static loc contributes, tile by tile, as the server stamps it when it registers the loc.

use super::collision_map::{
    FULL_BLOCK_A, FULL_BLOCK_B, FULL_BLOCK_C, WALL_EAST, WALL_NORTH, WALL_SOUTH, WALL_WEST, in_bounds,
};
use crate::defs::{DoorDefs, ObjectDefs, boundary_locs, scenery_locs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Result {
    NotBlocking,
    FreeDoor,
    Stamped,
}

/// A scenery's contributions: a solid one fills its footprint, a wall-like one (type 2) walls each footprint tile's
/// side its direction names and the neighbour's facing side. A generic free door stamps nothing unless `free_doors`.
pub fn enumerate_scenery(
    loc: &scenery_locs::Loc,
    defs: &ObjectDefs,
    free_doors: bool,
    out: &mut impl FnMut(i32, i32, i32),
) -> Result {
    let Some(def) = defs.get(loc.id) else { return Result::NotBlocking };
    let typ = def.typ;
    if typ != 1 && typ != 2 {
        return Result::NotBlocking;
    }
    let dir = loc.direction;
    let (dx, dy) = (loc.pos.x, loc.pos.y);
    if typ == 2 && !free_doors && defs.is_generic_free_door(loc.id) {
        return Result::FreeDoor;
    }
    let (w, h) = if dir != 0 && dir != 4 { (def.height, def.width) } else { (def.width, def.height) };
    let mut emitted = false;
    for x in dx..dx.wrapping_add(w) {
        for y in dy..dy.wrapping_add(h) {
            if !in_bounds(x, y) {
                continue;
            }
            if typ == 1 {
                out(x, y, FULL_BLOCK_C);
                emitted = true;
                continue;
            }
            let (own, nx, ny, theirs) = match dir {
                0 => (WALL_EAST, x - 1, y, WALL_WEST),
                2 => (WALL_SOUTH, x, y + 1, WALL_NORTH),
                4 => (WALL_WEST, x + 1, y, WALL_EAST),
                6 => (WALL_NORTH, x, y - 1, WALL_SOUTH),
                _ => continue,
            };
            out(x, y, own);
            if in_bounds(nx, ny) {
                out(nx, ny, theirs);
            }
            emitted = true;
        }
    }
    if emitted { Result::Stamped } else { Result::NotBlocking }
}

/// A boundary's contributions: a door type 1 walls its tile's north (dir 0) or east (dir 1) side and the neighbour's
/// facing side, or blocks its tile on a diagonal (dir 2, 3).
pub fn enumerate_boundary(
    b: &boundary_locs::Loc,
    door_defs: &DoorDefs,
    free_doors: bool,
    out: &mut impl FnMut(i32, i32, i32),
) -> Result {
    let id = b.id;
    if door_defs.door_type(id) != 1 {
        return Result::NotBlocking;
    }
    let (x, y) = (b.pos.x, b.pos.y);
    if !in_bounds(x, y) {
        return Result::NotBlocking;
    }
    if !free_doors && door_defs.is_generic_free_door(id) {
        return Result::FreeDoor;
    }
    match b.direction {
        0 => {
            out(x, y, WALL_NORTH);
            if in_bounds(x, y - 1) {
                out(x, y - 1, WALL_SOUTH);
            }
        }
        1 => {
            out(x, y, WALL_EAST);
            if in_bounds(x - 1, y) {
                out(x - 1, y, WALL_WEST);
            }
        }
        2 => out(x, y, FULL_BLOCK_A),
        3 => out(x, y, FULL_BLOCK_B),
        _ => return Result::NotBlocking,
    }
    Result::Stamped
}
