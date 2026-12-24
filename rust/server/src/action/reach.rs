//! The reach tests the interactions use, as upstream writes them: `PathValidation.checkAdjacentDistance` and
//! `checkPath` (PathValidation.java:35-282), which read walls and the projectile flag but no mob, and `Mob.atObject`
//! (Mob.java:197-282).

use crate::fault::{Fault, Kind};
use crate::model::{GameWorld, WorldObject};

const WALL_NORTH: i32 = 1;
const WALL_EAST: i32 = 1 << 1;
const WALL_SOUTH: i32 = 1 << 2;
const WALL_WEST: i32 = 1 << 3;
const FULL_BLOCK_A: i32 = 1 << 4;
const FULL_BLOCK_B: i32 = 1 << 5;
const FULL_BLOCK_C: i32 = 1 << 6;

/// `checkAdjacentDistance(world, cur, next, ignoreProjectileAllowed)`: the diagonal walls checked.
pub fn adjacent_distance_checked(
    world: &GameWorld,
    start_x: i32,
    start_y: i32,
    dest_x: i32,
    dest_y: i32,
    ignore_projectile_allowed: bool,
) -> Result<bool, Fault> {
    adjacent_distance(world, start_x, start_y, dest_x, dest_y, ignore_projectile_allowed, true)
}

/// `PathValidation.checkAdjacentDistance` (PathValidation.java:118-260).
pub fn adjacent_distance(
    world: &GameWorld,
    start_x: i32,
    start_y: i32,
    dest_x: i32,
    dest_y: i32,
    ignore_projectile_allowed: bool,
    want_diag_check: bool,
) -> Result<bool, Fault> {
    let mut cx = start_x;
    let mut cy = start_y;
    let mut my_x_blocked = false;
    let mut my_y_blocked = false;
    let mut new_x_blocked = false;
    let mut new_y_blocked = false;
    let ipa = ignore_projectile_allowed;
    if start_x > dest_x {
        my_x_blocked = blocking(world, start_x, start_y, WALL_EAST, true, ipa)?;
        new_x_blocked = blocking(world, start_x.wrapping_sub(1), start_y, WALL_WEST, false, ipa)?;
        cx = start_x.wrapping_sub(1);
    } else if start_x < dest_x {
        my_x_blocked = blocking(world, start_x, start_y, WALL_WEST, true, ipa)?;
        new_x_blocked = blocking(world, start_x.wrapping_add(1), start_y, WALL_EAST, false, ipa)?;
        cx = start_x.wrapping_add(1);
    }
    if start_y > dest_y {
        my_y_blocked = blocking(world, start_x, start_y, WALL_NORTH, true, ipa)?;
        new_y_blocked = blocking(world, start_x, start_y.wrapping_sub(1), WALL_SOUTH, false, ipa)?;
        cy = start_y.wrapping_sub(1);
    } else if start_y < dest_y {
        my_y_blocked = blocking(world, start_x, start_y, WALL_SOUTH, true, ipa)?;
        new_y_blocked = blocking(world, start_x, start_y.wrapping_add(1), WALL_NORTH, false, ipa)?;
        cy = start_y.wrapping_add(1);
    }
    if my_x_blocked && my_y_blocked {
        return Ok(false);
    }
    if my_x_blocked && start_y == dest_y {
        return Ok(false);
    }
    if my_y_blocked && start_x == dest_x {
        return Ok(false);
    }
    if new_x_blocked && new_y_blocked {
        return Ok(false);
    }
    if cx > start_x {
        new_x_blocked = blocking(world, cx, cy, WALL_EAST, false, ipa)?;
    } else if cx < start_x {
        new_x_blocked = blocking(world, cx, cy, WALL_WEST, false, ipa)?;
    }
    if cy > start_y {
        new_y_blocked = blocking(world, cx, cy, WALL_NORTH, false, ipa)?;
    } else if cy < start_y {
        new_y_blocked = blocking(world, cx, cy, WALL_SOUTH, false, ipa)?;
    }
    if new_x_blocked && new_y_blocked {
        return Ok(false);
    }
    if new_x_blocked && start_y == cy {
        return Ok(false);
    }
    if new_y_blocked && start_x == cx {
        return Ok(false);
    }
    if my_x_blocked && new_x_blocked {
        return Ok(false);
    }
    if my_y_blocked && new_y_blocked {
        return Ok(false);
    }
    let mut diagonal_blocked = false;
    if start_x.wrapping_add(1) == dest_x && start_y.wrapping_add(1) == dest_y {
        let bit = if want_diag_check { WALL_NORTH + WALL_EAST } else { -1 };
        diagonal_blocked = blocking(world, start_x.wrapping_add(1), start_y.wrapping_add(1), bit, false, ipa)?;
    } else if start_x.wrapping_add(1) == dest_x && start_y.wrapping_sub(1) == dest_y {
        let bit = if want_diag_check { WALL_SOUTH + WALL_EAST } else { -1 };
        diagonal_blocked = blocking(world, start_x.wrapping_add(1), start_y.wrapping_sub(1), bit, false, ipa)?;
    } else if start_x.wrapping_sub(1) == dest_x && start_y.wrapping_add(1) == dest_y {
        let bit = if want_diag_check { WALL_NORTH + WALL_WEST } else { -1 };
        diagonal_blocked = blocking(world, start_x.wrapping_sub(1), start_y.wrapping_add(1), bit, false, ipa)?;
    } else if start_x.wrapping_sub(1) == dest_x && start_y.wrapping_sub(1) == dest_y {
        let bit = if want_diag_check { WALL_SOUTH + WALL_WEST } else { -1 };
        diagonal_blocked = blocking(world, start_x.wrapping_sub(1), start_y.wrapping_sub(1), bit, false, ipa)?;
    }
    if diagonal_blocked {
        return Ok(false);
    }
    let x_diff = dest_x.wrapping_sub(start_x);
    let y_diff = dest_y.wrapping_sub(start_y);
    if x_diff.wrapping_abs() == 1 && y_diff.wrapping_abs() == 1 {
        // A bit of -2 reads only the diagonal walls (PathValidation.java:242-250).
        return Ok(!(blocking(world, start_x.wrapping_add(x_diff), start_y, -2, false, ipa)?
            || blocking(world, start_x, start_y.wrapping_add(y_diff), -2, false, ipa)?));
    }
    Ok(true)
}

/// `checkBlockingDistance`: a tile that lets projectiles through blocks nothing, unless that is ignored.
fn blocking(
    world: &GameWorld,
    x: i32,
    y: i32,
    bit: i32,
    is_current_tile: bool,
    ignore_projectile_allowed: bool,
) -> Result<bool, Fault> {
    if !ignore_projectile_allowed && world.collision.projectile_allowed_anywhere(x, y)? {
        return Ok(false);
    }
    Ok(is_blocking(world.traversal_mask(x, y)?, bit as i8, is_current_tile))
}

/// `PathValidation.isBlocking` (PathValidation.java:267-281).
fn is_blocking(mask: i32, bit: i8, is_current_tile: bool) -> bool {
    if bit > -1 && (mask & i32::from(bit)) != 0 {
        return true;
    }
    if !is_current_tile && (mask & FULL_BLOCK_A) != 0 {
        return true;
    }
    if !is_current_tile && (mask & FULL_BLOCK_B) != 0 {
        return true;
    }
    bit > -2 && !is_current_tile && (mask & FULL_BLOCK_C) != 0
}

/// `PathValidation.checkPath` (PathValidation.java:35-68): every step of the straight line from the source to the
/// destination, projectiles' clips honoured.
pub fn path(world: &GameWorld, src_x: i32, src_y: i32, dest_x: i32, dest_y: i32) -> Result<bool, Fault> {
    let mut cur_x = src_x;
    let mut cur_y = src_y;
    let mut diff_x = dest_x.wrapping_sub(src_x);
    let mut diff_y = dest_y.wrapping_sub(src_y);
    let max = diff_x.wrapping_abs().max(diff_y.wrapping_abs());
    for _ in 0..max {
        diff_x -= diff_x.signum();
        diff_y -= diff_y.signum();
        let nx = dest_x.wrapping_sub(diff_x);
        let ny = dest_y.wrapping_sub(diff_y);
        if !adjacent_distance_checked(world, cur_x, cur_y, nx, ny, false)? {
            return Ok(false);
        }
        cur_x = nx;
        cur_y = ny;
    }
    Ok(true)
}

/// The scenery's definition's size and type; a scenery of no definition is upstream's null dereferenced.
fn scenery_def(world: &GameWorld, o: &WorldObject) -> Result<(i32, i32, i32), Fault> {
    match world.image.definitions.scenery(o.id()) {
        Some(def) => Ok((def.width, def.height, def.r#type)),
        None => Err(Fault::new(Kind::Runtime, "java.lang.NullPointerException", None)),
    }
}

/// `GameObject.getObjectBoundary` (GameObject.java:48-128): the low and high corners, as min x, min y, max x, max y.
pub fn boundary(world: &GameWorld, o: &WorldObject) -> Result<[i32; 4], Fault> {
    let dir = o.direction();
    let mut min_x = o.x();
    let mut min_y = o.y();
    let mut max_x = min_x;
    let mut max_y = min_y;
    if o.r#type() == 0 {
        let (width, height, def_type) = scenery_def(world, o)?;
        let (mut world_width, mut world_height) = if dir != 0 && dir != 4 { (height, width) } else { (width, height) };
        max_x = world_width + o.x() - 1;
        max_y = world_height + o.y() - 1;
        if def_type == 2 || def_type == 3 {
            if dir == 0 {
                world_width += 1;
                min_x -= 1;
            }
            if dir == 2 {
                world_height += 1;
            }
            if dir == 6 {
                min_y -= 1;
                world_height += 1;
            }
            if dir == 4 {
                world_width += 1;
            }
            max_x = world_width + o.x() - 1;
            max_y = world_height + o.y() - 1;
        }
    } else if o.r#type() == 1 {
        if dir == 0 {
            min_y = o.y() - 1;
        } else if dir == 1 {
            min_x = o.x() - 1;
        } else if dir == 2 || dir == 3 {
            min_x = o.x() - 1;
            min_y = o.y() - 1;
            max_x = o.x() + 1;
            max_y = o.y() + 1;
        }
    }
    Ok([min_x, min_y, max_x, max_y])
}

/// `Mob.atObject` (Mob.java:197-214) for a mob at (`x`, `y`), with the path's state as the walker has it.
pub fn at_object(world: &GameWorld, x: i32, y: i32, o: &WorldObject, finished_path: bool) -> Result<bool, Fault> {
    let [low_x, low_y, high_x, high_y] = boundary(world, o)?;
    if o.r#type() == 0 {
        let (_, _, def_type) = scenery_def(world, o)?;
        if def_type == 2 || def_type == 3 {
            return Ok(x >= low_x && x <= high_x && y >= low_y && y <= high_y);
        }
        return Ok(can_reach(world, x, y, low_x, high_x, low_y, high_y)?
            || (finished_path && can_reach_diagonal(world, x, y, low_x, high_x, low_y, high_y)?)
            || close_spec_object(x, y, o, low_x, low_y, high_x, high_y));
    } else if o.r#type() == 1 {
        return Ok(x >= low_x && x <= high_x && y >= low_y && y <= high_y);
    }
    Ok(false)
}

/// `Mob.closeSpecObject` (Mob.java:217-236). The braces of its last two tests nest, so the altars from 1228 on only
/// ever answer false.
fn close_spec_object(x: i32, y: i32, o: &WorldObject, low_x: i32, low_y: i32, high_x: i32, high_y: i32) -> bool {
    let low_x_diff = (x - low_x).abs();
    let high_x_diff = (x - high_x).abs();
    let low_y_diff = (y - low_y).abs();
    let high_y_diff = (y - high_y).abs();
    if o.id() >= 1190 && o.id() <= 1225 {
        return (low_x_diff <= 2 || high_x_diff <= 2) && (low_y_diff <= 2 || high_y_diff <= 2);
    } else if o.id() == 1227 {
        return (low_x_diff <= 2 || high_x_diff <= 2) && high_y_diff <= 3;
    }
    false
}

/// `Mob.canReach(minX, maxX, minY, maxY)` (Mob.java:238-256): the tile north is not among them.
#[allow(clippy::int_plus_one, reason = "upstream's comparisons, as it writes them")]
fn can_reach(world: &GameWorld, x: i32, y: i32, min_x: i32, max_x: i32, min_y: i32, max_y: i32) -> Result<bool, Fault> {
    if x >= min_x && x <= max_x && y >= min_y && y <= max_y {
        return Ok(true);
    }
    if min_x <= x.wrapping_sub(1)
        && max_x >= x.wrapping_sub(1)
        && min_y <= y
        && max_y >= y
        && (world.traversal_mask(x.wrapping_sub(1), y)? & WALL_WEST) == 0
    {
        return Ok(true);
    }
    if x.wrapping_add(1) >= min_x
        && x.wrapping_add(1) <= max_x
        && y >= min_y
        && max_y >= y
        && (WALL_EAST & world.traversal_mask(x.wrapping_add(1), y)?) == 0
    {
        return Ok(true);
    }
    Ok(min_x <= x
        && max_x >= x
        && y.wrapping_sub(1) >= min_y
        && max_y >= y.wrapping_sub(1)
        && (WALL_SOUTH & world.traversal_mask(x, y.wrapping_sub(1))?) == 0)
}

/// `Mob.canReachDiagonal` (Mob.java:258-281).
#[allow(clippy::int_plus_one, reason = "upstream's comparisons, as it writes them")]
fn can_reach_diagonal(
    world: &GameWorld,
    x: i32,
    y: i32,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
) -> Result<bool, Fault> {
    if min_x <= x
        && x <= max_x
        && min_y <= y.wrapping_add(1)
        && max_y >= y.wrapping_add(1)
        && (WALL_NORTH & world.traversal_mask(x, y.wrapping_add(1))?) == 0
    {
        return Ok(true);
    }
    if min_x <= x.wrapping_sub(1)
        && max_x >= x.wrapping_sub(1)
        && min_y <= y.wrapping_sub(1)
        && max_y >= y.wrapping_sub(1)
        && (world.traversal_mask(x.wrapping_sub(1), y.wrapping_sub(1))? & (WALL_SOUTH | WALL_WEST)) == 0
    {
        return Ok(true);
    }
    if x.wrapping_add(1) >= min_x
        && x.wrapping_add(1) <= max_x
        && y.wrapping_sub(1) >= min_y
        && max_y >= y.wrapping_sub(1)
        && ((WALL_SOUTH | WALL_EAST) & world.traversal_mask(x.wrapping_add(1), y.wrapping_sub(1))?) == 0
    {
        return Ok(true);
    }
    if min_x <= x.wrapping_sub(1)
        && max_x >= x.wrapping_sub(1)
        && min_y <= y.wrapping_add(1)
        && max_y >= y.wrapping_add(1)
        && (world.traversal_mask(x.wrapping_sub(1), y.wrapping_add(1))? & (WALL_NORTH | WALL_WEST)) == 0
    {
        return Ok(true);
    }
    Ok(x.wrapping_add(1) >= min_x
        && x.wrapping_add(1) <= max_x
        && y.wrapping_add(1) >= min_y
        && max_y >= y.wrapping_add(1)
        && ((WALL_NORTH | WALL_EAST) & world.traversal_mask(x.wrapping_add(1), y.wrapping_add(1))?) == 0)
}

/// `Mob.nextStep` (Mob.java:293-348): the tile one step from (`my_x`, `my_y`) towards a mob at (`to_x`, `to_y`), none
/// when the walls or a full block stop it; the mob's own tile stands for itself.
pub fn next_step(world: &GameWorld, my_x: i32, my_y: i32, to_x: i32, to_y: i32) -> Result<Option<(i32, i32)>, Fault> {
    step(world, my_x, my_y, to_x, to_y, false)
}

/// `Mob.canReach(entity)` for a ground item at (`to_x`, `to_y`) (Mob.java:282-291): `nextStep` towards it, tile by
/// tile, gets there.
pub fn can_reach_item(world: &GameWorld, x: i32, y: i32, to_x: i32, to_y: i32) -> Result<bool, Fault> {
    reaches(world, x, y, to_x, to_y, true)
}

/// `Mob.canReach(entity)` for a mob at (`to_x`, `to_y`) (Mob.java:282-291): `nextStep` towards it, tile by tile,
/// gets there.
pub fn can_reach_mob(world: &GameWorld, x: i32, y: i32, to_x: i32, to_y: i32) -> Result<bool, Fault> {
    reaches(world, x, y, to_x, to_y, false)
}

fn reaches(world: &GameWorld, x: i32, y: i32, to_x: i32, to_y: i32, item: bool) -> Result<bool, Fault> {
    let mut at = (x, y);
    while at.0 != to_x || at.1 != to_y {
        match step(world, at.0, at.1, to_x, to_y, item)? {
            Some(next) => at = next,
            None => return Ok(false),
        }
    }
    Ok(true)
}

/// `nextStep` towards (`to_x`, `to_y`), the target a ground item when `item`.
fn step(
    world: &GameWorld,
    my_x: i32,
    my_y: i32,
    to_x: i32,
    to_y: i32,
    item: bool,
) -> Result<Option<(i32, i32)>, Fault> {
    if my_x == to_x && my_y == to_y {
        return Ok(Some((my_x, my_y)));
    }
    let blocked = |x: i32, y: i32, bit: i32| step_blocking(world, x, y, bit, to_x, to_y, item);
    let mut new_x = my_x;
    let mut new_y = my_y;
    let mut my_x_blocked = false;
    let mut my_y_blocked = false;
    let mut new_x_blocked = false;
    let mut new_y_blocked = false;
    if my_x > to_x {
        my_x_blocked = blocked(my_x.wrapping_sub(1), my_y, 8)?;
        new_x = my_x.wrapping_sub(1);
    } else if my_x < to_x {
        my_x_blocked = blocked(my_x.wrapping_add(1), my_y, 2)?;
        new_x = my_x.wrapping_add(1);
    }
    if my_y > to_y {
        my_y_blocked = blocked(my_x, my_y.wrapping_sub(1), 4)?;
        new_y = my_y.wrapping_sub(1);
    } else if my_y < to_y {
        my_y_blocked = blocked(my_x, my_y.wrapping_add(1), 1)?;
        new_y = my_y.wrapping_add(1);
    }
    if (my_x_blocked && my_y_blocked) || (my_x_blocked && my_y == new_y) || (my_y_blocked && my_x == new_x) {
        return Ok(None);
    }
    if new_x > my_x {
        new_x_blocked = blocked(new_x, new_y, 2)?;
    } else if new_x < my_x {
        new_x_blocked = blocked(new_x, new_y, 8)?;
    }
    if new_y > my_y {
        new_y_blocked = blocked(new_x, new_y, 1)?;
    } else if new_y < my_y {
        new_y_blocked = blocked(new_x, new_y, 4)?;
    }
    // Upstream tests myYBlocked again where newYBlocked would be expected (Mob.java:339).
    if (new_x_blocked && new_y_blocked) || (new_x_blocked && my_y == new_y) || (my_y_blocked && my_x == new_x) {
        return Ok(None);
    }
    if (my_x_blocked && new_x_blocked) || (my_y_blocked && new_y_blocked) {
        return Ok(None);
    }
    Ok(Some((new_x, new_y)))
}

/// `Mob.isBlocking(entity, x, y, bit)` (Mob.java:351-365): the wall bit, or any full block, but the third full block
/// not on a ground item's own tile.
fn step_blocking(world: &GameWorld, x: i32, y: i32, bit: i32, to_x: i32, to_y: i32, item: bool) -> Result<bool, Fault> {
    let val = world.traversal_mask(x, y)?;
    if (val & bit) != 0 || (val & FULL_BLOCK_A) != 0 || (val & FULL_BLOCK_B) != 0 {
        return Ok(true);
    }
    Ok((val & FULL_BLOCK_C) != 0 && !(item && x == to_x && y == to_y))
}
