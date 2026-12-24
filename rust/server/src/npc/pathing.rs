//! An NPC's walking: `Path.addStep` to plan, `WalkingQueue.processNextMovement` to step, and
//! `PathValidation.checkAdjacent` behind both, as upstream runs them for an NPC (Path.java, WalkingQueue.java,
//! PathValidation.java). Collision comes from the tiles; an NPC's step is blocked by every NPC and by a player, the
//! plan of its walk that holds by a player only (U230). A player's walk goes through the same tests, its tiles'
//! own ([`check_adjacent_for_player`]).

use super::npc_ai::State;
use crate::fault::Fault;
use crate::model::npc::MAX_PATH;
use crate::model::{GameWorld, MobRef, NpcId, PlayerId, regions};
use crate::view;
use fastrsc_world::map::world_area;
use fastrsc_world::spawn::MoveRestrict;

const WALL_NORTH: i32 = 1;
const WALL_EAST: i32 = 1 << 1;
const WALL_SOUTH: i32 = 1 << 2;
const WALL_WEST: i32 = 1 << 3;
const FULL_BLOCK_A: i32 = 1 << 4;
const FULL_BLOCK_B: i32 = 1 << 5;
const FULL_BLOCK_C: i32 = 1 << 6;

/// Which mobs a test sees: none (the walls alone), upstream's (the plan of a walk that does not hold), those the
/// plan of a walk that holds sees, or those a step sees (U230).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mobs {
    None,
    Upstream,
    Plan,
    Step,
}

/// `Mob.walk`: the queue reset, then a path to the tile planned from where the NPC stands. `holds`: a step of this
/// walk that a mob blocks waits for it, and its plan passes through every NPC (U230).
pub fn walk(world: &mut GameWorld, id: NpcId, x: i32, y: i32, holds: bool) -> Result<(), Fault> {
    let n = world.npc_mut(id);
    n.reset_path();
    n.walk_holds = holds;
    // The plan of a walk that holds sees no NPC, as Jagex's NPCs plan through every NPC: the recordings' NPCs step
    // around a blocker on a diagonal about as often whether it stood there when the walk began or came after,
    // aggressive or not, a deliberate deviation (design §2, U230). One that does not hold, a chase's or a plugin's,
    // sees the mobs its steps do.
    let plan = if holds { Mobs::Plan } else { Mobs::Upstream };
    let mut size = 1;
    let mut last_x = n.mob.x;
    let mut last_y = n.mob.y;
    let mut diff_x = x - last_x;
    let mut diff_y = y - last_y;
    while diff_x.abs() > 0 || diff_y.abs() > 0 {
        let Some((dx, dy)) = plan_step(world, id, last_x, last_y, x, y, diff_x, diff_y, plan)? else { break };
        diff_x = dx;
        diff_y = dy;
        // addStepInternal: at most 50 waypoints, the start included; a step that goes nowhere is not one.
        let sx = x - diff_x;
        let sy = y - diff_y;
        if size < MAX_PATH && (sx != last_x || sy != last_y) {
            world.npc_mut(id).path[size - 1] = world_area::pack(sx, sy);
            size += 1;
            last_x = sx;
            last_y = sy;
        }
    }
    // Path.finish drops the start.
    let n = world.npc_mut(id);
    n.path_head = 0;
    n.path_len = size - 1;
    Ok(())
}

/// Whether the NPC's walk would wait at its next step: one of a walk that holds that only a mob blocks, with no step
/// around it (U230).
pub fn waits_at_next_step(world: &GameWorld, id: NpcId) -> Result<bool, Fault> {
    let n = world.npc(id);
    if n.path_len == 0 || !n.walk_holds {
        return Ok(false);
    }
    let next = n.path[n.path_head];
    let (nx, ny) = (n.mob.x, n.mob.y);
    let x = world_area::x(next);
    let y = world_area::y(next);
    let end = n.path[n.path_head + n.path_len - 1];
    Ok(!check_adjacent(world, id, nx, ny, x, y)?
        && adjacent(world, id, nx, ny, x, y, Mobs::None)?
        && step_around(world, id, x, y, end)?.is_none())
}

/// The step a walk that holds takes instead of one a mob blocks, toward its last tile `end`: along the axis with the
/// more of the walk left (x on a tie), or else along the other, where the walk has some left on it, the step is not
/// the blocked one and it is free; none when neither is (U230).
fn step_around(world: &GameWorld, id: NpcId, dest_x: i32, dest_y: i32, end: i32) -> Result<Option<i32>, Fault> {
    let n = world.npc(id);
    let (nx, ny) = (n.mob.x, n.mob.y);
    let dx = world_area::x(end) - nx;
    let dy = world_area::y(end) - ny;
    let x_first = dx.abs() >= dy.abs();
    for i in 0..2 {
        let along_x = x_first == (i == 0);
        let ax = nx + if along_x { dx.signum() } else { 0 };
        let ay = ny + if along_x { 0 } else { dy.signum() };
        if (ax != nx || ay != ny) && (ax != dest_x || ay != dest_y) && check_adjacent(world, id, nx, ny, ax, ay)? {
            return Ok(Some(world_area::pack(ax, ay)));
        }
    }
    Ok(None)
}

/// One turn of `Path.addStep`'s loop (Path.java:79-163) from the plan's last tile: the differences left to the
/// target once its next waypoint is taken, or none when the zigzag finds no way: `Path.addStep` returns there
/// (Path.java:122-123).
#[allow(clippy::too_many_arguments)]
fn plan_step(
    world: &GameWorld,
    n: NpcId,
    last_x: i32,
    last_y: i32,
    x: i32,
    y: i32,
    mut diff_x: i32,
    mut diff_y: i32,
    plan: Mobs,
) -> Result<Option<(i32, i32)>, Fault> {
    let move_x = diff_x.clamp(-1, 1);
    let move_y = diff_y.clamp(-1, 1);
    let can_walk_x = adjacent(world, n, last_x, last_y, x - (diff_x - move_x), y - diff_y, plan)?;
    let can_walk_y = adjacent(world, n, last_x, last_y, x - diff_x, y - (diff_y - move_y), plan)?;
    let can_walk_xy = adjacent(world, n, last_x, last_y, x - (diff_x - move_x), y - (diff_y - move_y), plan)?;
    if diff_x.abs() > 0 && diff_y.abs() > 0 && can_walk_x && can_walk_y {
        if can_walk_xy {
            diff_x -= move_x;
            diff_y -= move_y;
        } else {
            let can_walk_x2 = adjacent(
                world,
                n,
                x - (diff_x - move_x),
                y - diff_y,
                x - (diff_x - move_x),
                y - (diff_y - move_y),
                plan,
            )?;
            let can_walk_y2 = adjacent(
                world,
                n,
                x - diff_x,
                y - (diff_y - move_y),
                x - (diff_x - move_x),
                y - (diff_y - move_y),
                plan,
            )?;
            if plan == Mobs::Plan {
                // Jagex's idle NPCs step along y only when the diagonal's tile can be reached from the x tile, else
                // along x, and walk on, as the recordings show, a deliberate deviation (design §2, U244).
                if can_walk_x2 {
                    diff_y -= move_y;
                } else {
                    diff_x -= move_x;
                }
            } else if can_walk_x2 {
                diff_x -= move_x;
            } else if can_walk_y2 {
                diff_y -= move_y;
            } else {
                return Ok(None);
            }
        }
    } else if diff_x.abs() > 0 && can_walk_x {
        diff_x -= move_x;
    } else if diff_y.abs() > 0 && can_walk_y {
        diff_y -= move_y;
    } else {
        diff_x -= move_x;
        diff_y -= move_y;
    }
    Ok(Some((diff_x, diff_y)))
}

/// Whether the NPC's type may not stand on the tile (U246): a tile is indoors when its ground overlay is a floor of
/// type 2 (TileDef's third field).
pub(super) fn forbidden(world: &GameWorld, n: NpcId, x: i32, y: i32) -> bool {
    let restrict = MoveRestrict::of(world.npc(n).id);
    restrict != MoveRestrict::NONE && MoveRestrict::forbids(restrict, indoors(world, x, y))
}

/// Whether the tile's ground overlay is a floor of type 2, an indoor floor.
pub(super) fn indoors(world: &GameWorld, x: i32, y: i32) -> bool {
    if !world_area::within_world(x, y) {
        return false;
    }
    let overlay = i32::from(world.landscape().overlay(x, y)) & 0xff;
    if overlay == 0 {
        return false;
    }
    world.image.definitions.tile(overlay - 1).is_some_and(|d| d.unknown == 2)
}

/// `WalkingQueue.processNextMovement` for an NPC.
pub fn step(world: &mut GameWorld, id: NpcId) -> Result<(), Fault> {
    let n = world.npc_mut(id);
    if n.path_len == 0 {
        return Ok(());
    }
    let end = n.path[n.path_head + n.path_len - 1];
    let next = n.path[n.path_head];
    n.path_head += 1;
    n.path_len -= 1;
    let walk_holds = n.walk_holds;
    let (nx, ny) = (n.mob.x, n.mob.y);
    let dest_x = world_area::x(next);
    let dest_y = world_area::y(next);
    // Jagex's restricted types never stepped onto the floor kind theirs forbids, an idle walk or a retreat ending at
    // such a step, as the recordings show, a deliberate deviation (design §2, U246).
    if walk_holds && forbidden(world, id, dest_x, dest_y) {
        world.npc_mut(id).reset_path();
        return Ok(());
    }
    if !check_adjacent(world, id, nx, ny, dest_x, dest_y)? {
        // Jagex's NPCs, on a walk that holds, wait at a step only a mob blocks and take it once the tile is free, or
        // step instead along the axis with the more of the walk left, or else along the other, where the walk has
        // some left on it and the step is free, and walk on from there, as the recordings show, a
        // deliberate deviation (design §2, U230).
        // A chasing NPC's walk never holds: an idle walk its chase has not replaced yet drops at a failed step,
        // whichever chase it is, a deliberate deviation (design §2, U230).
        if !walk_holds
            || world.npc(id).state == State::Aggro
            || !adjacent(world, id, nx, ny, dest_x, dest_y, Mobs::None)?
        {
            world.npc_mut(id).reset_path();
            return Ok(());
        }
        let Some(around) = step_around(world, id, dest_x, dest_y, end)? else {
            let n = world.npc_mut(id);
            n.path_head -= 1;
            n.path_len += 1;
            n.held = true;
            return Ok(());
        };
        let ax = world_area::x(around);
        let ay = world_area::y(around);
        // The step around a mob is a step too: onto the floor the type forbids, the walk ends,
        // a deliberate deviation (design §2, U246).
        if forbidden(world, id, ax, ay) {
            world.npc_mut(id).reset_path();
            return Ok(());
        }
        let end_x = world_area::x(end);
        let end_y = world_area::y(end);
        let n = world.npc_mut(id);
        n.held = false;
        let loc = n.loc;
        if in_bounds(ax, ay, loc.min_x - 12, loc.min_y - 12, loc.max_x + 12, loc.max_y + 12) {
            n.mob.face(ax, ay);
            move_to(world, id, ax, ay);
        }
        if ax == end_x && ay == end_y {
            world.npc_mut(id).reset_path();
        } else {
            walk(world, id, end_x, end_y, true)?;
        }
        return Ok(());
    }
    let n = world.npc_mut(id);
    n.held = false;
    let loc = n.loc;
    // An NPC never steps more than 12 tiles outside its box (WalkingQueue.java:96-101).
    if in_bounds(dest_x, dest_y, loc.min_x - 12, loc.min_y - 12, loc.max_x + 12, loc.max_y + 12)
        || (dest_x == 0 && dest_y == 0)
    {
        n.mob.face(dest_x, dest_y);
        move_to(world, id, dest_x, dest_y);
    }
    let n = world.npc_mut(id);
    if n.path_len == 0 {
        n.path_head = 0;
    }
    Ok(())
}

/// `Mob.setLocation(point, false)`, then the region's last-move order.
pub fn move_to(world: &mut GameWorld, id: NpcId, x: i32, y: i32) {
    let n = world.npc_mut(id);
    if (n.mob.x - x).abs() <= 1 && (n.mob.y - y).abs() <= 1 {
        n.mob.has_moved = true;
    } else {
        n.mob.teleporting = true;
    }
    n.mob.x = x;
    n.mob.y = y;
    world.regions.moved(&mut world.npc_arena, id);
}

pub(super) fn in_bounds(x: i32, y: i32, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
    x >= x1 && x <= x2 && y >= y1 && y <= y2
}

/// `PathValidation.checkAdjacent` (PathValidation.java:523-623) for an NPC's step.
pub fn check_adjacent(
    world: &GameWorld,
    mob: NpcId,
    start_x: i32,
    start_y: i32,
    dest_x: i32,
    dest_y: i32,
) -> Result<bool, Fault> {
    adjacent(world, mob, start_x, start_y, dest_x, dest_y, Mobs::Step)
}

/// `PathValidation.checkAdjacent` as the plan of an NPC's walk that does not hold sees the mobs, upstream's
/// (Path.java:87-89, :112-122): a plugin's walk (`SheepHerder.walkMob`).
pub fn check_adjacent_for_plan(
    world: &GameWorld,
    mob: NpcId,
    start_x: i32,
    start_y: i32,
    dest_x: i32,
    dest_y: i32,
) -> Result<bool, Fault> {
    adjacent(world, mob, start_x, start_y, dest_x, dest_y, Mobs::Upstream)
}

/// `mob` is the NPC walking.
fn adjacent(
    world: &GameWorld,
    mob: NpcId,
    start_x: i32,
    start_y: i32,
    dest_x: i32,
    dest_y: i32,
    mobs: Mobs,
) -> Result<bool, Fault> {
    // Jagex's NPCs never step diagonally past an NPC or a player on one of the two tiles beside the step, as the
    // recordings show, a deliberate deviation (design §2, U230).
    if mobs == Mobs::Step
        && authentic(world, mob)
        && start_x != dest_x
        && start_y != dest_y
        && (is_mob_blocking(world, mob, dest_x, start_y, mobs)? || is_mob_blocking(world, mob, start_x, dest_y, mobs)?)
    {
        return Ok(false);
    }
    let mut check = |x: i32, y: i32, bit: i32, current: bool| check_blocking(world, mob, mobs, x, y, bit, current);
    checked(world, start_x, start_y, dest_x, dest_y, &mut check)
}

/// What a tile's test answers: whether (`x`, `y`) blocks for the wall `bit`, the walker's own tile or not.
type Check<'a> = dyn FnMut(i32, i32, i32, bool) -> Result<bool, Fault> + 'a;

/// `PathValidation.checkAdjacent` (PathValidation.java:523-623) over `check`, each tile's `checkBlocking` for the
/// mob walking.
fn checked(
    world: &GameWorld,
    start_x: i32,
    start_y: i32,
    dest_x: i32,
    dest_y: i32,
    check: &mut Check<'_>,
) -> Result<bool, Fault> {
    let mut cx = start_x;
    let mut cy = start_y;
    let mut my_x_blocked = false;
    let mut my_y_blocked = false;
    let mut new_x_blocked = false;
    let mut new_y_blocked = false;
    if start_x > dest_x {
        my_x_blocked = check(start_x, start_y, WALL_EAST, true)?;
        new_x_blocked = check(start_x - 1, start_y, WALL_WEST, false)?;
        cx = start_x - 1;
    } else if start_x < dest_x {
        my_x_blocked = check(start_x, start_y, WALL_WEST, true)?;
        new_x_blocked = check(start_x + 1, start_y, WALL_EAST, false)?;
        cx = start_x + 1;
    }
    if start_y > dest_y {
        my_y_blocked = check(start_x, start_y, WALL_NORTH, true)?;
        new_y_blocked = check(start_x, start_y - 1, WALL_SOUTH, false)?;
        cy = start_y - 1;
    } else if start_y < dest_y {
        my_y_blocked = check(start_x, start_y, WALL_SOUTH, true)?;
        new_y_blocked = check(start_x, start_y + 1, WALL_NORTH, false)?;
        cy = start_y + 1;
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
    if new_x_blocked && start_y == cy {
        return Ok(false);
    }
    if new_y_blocked && start_x == cx {
        return Ok(false);
    }
    if (my_x_blocked && new_x_blocked) || (my_y_blocked && new_y_blocked) {
        return Ok(false);
    }
    if cx > start_x {
        new_x_blocked = check(cx, cy, WALL_EAST, false)?;
    } else if cx < start_x {
        new_x_blocked = check(cx, cy, WALL_WEST, false)?;
    }
    if cy > start_y {
        new_y_blocked = check(cx, cy, WALL_NORTH, false)?;
    } else if cy < start_y {
        new_y_blocked = check(cx, cy, WALL_SOUTH, false)?;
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
    if start_x + 1 == dest_x && start_y + 1 == dest_y {
        diagonal_blocked = check(start_x + 1, start_y + 1, WALL_NORTH + WALL_EAST, false)?;
    } else if start_x + 1 == dest_x && start_y - 1 == dest_y {
        diagonal_blocked = check(start_x + 1, start_y - 1, WALL_SOUTH + WALL_EAST, false)?;
    } else if start_x - 1 == dest_x && start_y + 1 == dest_y {
        diagonal_blocked = check(start_x - 1, start_y + 1, WALL_NORTH + WALL_WEST, false)?;
    } else if start_x - 1 == dest_x && start_y - 1 == dest_y {
        diagonal_blocked = check(start_x - 1, start_y - 1, WALL_SOUTH + WALL_WEST, false)?;
    }
    if diagonal_blocked {
        return Ok(false);
    }
    Ok(!diagonal_pass_through(world, start_x, start_y, dest_x, dest_y)?)
}

/// `PathValidation.checkBlocking` (PathValidation.java:625-635): the walls, then the mobs.
fn check_blocking(
    world: &GameWorld,
    mob: NpcId,
    mobs: Mobs,
    x: i32,
    y: i32,
    bit: i32,
    is_current_tile: bool,
) -> Result<bool, Fault> {
    let mask = world.traversal_mask(x, y)?;
    let mut blocked = is_blocking(mask, bit as i8, is_current_tile);
    if mobs == Mobs::None {
        return Ok(blocked);
    }
    blocked |= is_mob_blocking(world, mob, x, y, mobs)?;
    Ok(blocked)
}

/// `PathValidation.isBlocking` (PathValidation.java:267-281).
pub(super) fn is_blocking(mask: i32, bit: i8, is_current_tile: bool) -> bool {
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

/// An NPC of the world's spawns, which U230 covers. One a plugin, a command or a fixture spawned walks and blocks as
/// upstream's do: the recordings' summoned demons (Thrantax, Merlin's Crystal) step onto one another's tiles.
pub fn authentic(world: &GameWorld, n: NpcId) -> bool {
    world.npc(n).should_respawn
}

/// `PathValidation.isMobBlocking` for an NPC walking (PathValidation.java:658-693). Only the first NPC on the tile
/// counts, and when it is there and alive, it decides: a player on the same tile is never looked at.
fn is_mob_blocking(world: &GameWorld, mob: NpcId, x: i32, y: i32, mobs: Mobs) -> Result<bool, Fault> {
    let walker = world.npc(mob);
    if walker.mob.x == x && walker.mob.y == y {
        return Ok(false);
    }
    // Region.getNpc: the first NPC on the tile the walker can see; only a player observes.
    if let Some(other) = world.regions.npc_at(&world.npc_arena, x, y) {
        let npc = world.npc(other);
        if !npc.mob.killed && !npc.mob.removed {
            if mobs != Mobs::Upstream && authentic(world, mob) && authentic(world, other) {
                // Jagex's NPCs never step onto a tile another NPC holds, whatever npc_blocking, and an idle walk's
                // plan passes through every one, as the recordings show, a deliberate deviation (design §2, U230).
                return Ok(mobs != Mobs::Plan);
            }
            let def = world.npc_def(other);
            match world.config.custom.npc_blocking {
                0 => return Ok(false),
                1 => {
                    // The walker's combat level under twice the NPC's plus one, and an aggressive NPC
                    // (PathValidation.java:672-675).
                    let level = view::combat_level(world, &walker.max_level)?;
                    return Ok(level < def.combat_level * 2 + 1 && def.aggressive);
                }
                2 => return Ok(def.aggressive),
                3 => return Ok(def.attackable),
                4 => return Ok(true),
                _ => {}
            }
        }
    }
    // Region.getPlayer(x, y, npc, false): an invisible player, of higher rank than any NPC, is not seen.
    Ok(world
        .regions
        .player_at_seen(&world.players, x, y, |p| !world.player(p).cache_bool("invisible", false))
        .is_some())
}

/// `PathValidation.checkAdjacent` for a player walking. Its tiles' tests keep the tile and face a player in
/// `player_blocking` 2 ([`is_player_blocking`]); nothing a test reads is changed by one before it, so what they did
/// is written once the walls are read, whether or not a tile outside the world ended them.
pub fn check_adjacent_for_player(
    world: &mut GameWorld,
    walker: PlayerId,
    start_x: i32,
    start_y: i32,
    dest_x: i32,
    dest_y: i32,
) -> Result<bool, Fault> {
    let mut tested: Vec<(i32, i32, Option<PlayerId>)> = Vec::new();
    let result = {
        let w = &*world;
        let solid_players = w.config.custom.player_blocking == 2;
        let mut check = |x: i32, y: i32, bit: i32, current: bool| {
            // PathValidation.checkBlocking (PathValidation.java:625-635): the walls, the mobs, then other players in
            // mode 2.
            let mask = w.traversal_mask(x, y)?;
            let mut blocked = is_blocking(mask, bit as i8, current);
            blocked |= blocks_player(w, walker, x, y)?;
            if solid_players {
                let other = player_blocking(w, walker, x, y)?;
                tested.push((x, y, other));
                blocked |= other.is_some();
            }
            Ok(blocked)
        };
        checked(w, start_x, start_y, dest_x, dest_y, &mut check)
    };
    for (x, y, other) in tested {
        tested_player_blocking(world, walker, x, y, other);
    }
    result
}

/// What [`is_player_blocking`] finds: in modes 1 and 2 the first other player on the tile the walker can see. In
/// mode 2, which tests the walker's own tile too, the walker never blocks itself;
/// a deliberate deviation (design §2, U74).
fn player_blocking(world: &GameWorld, p: PlayerId, x: i32, y: i32) -> Result<Option<PlayerId>, Fault> {
    let mode = world.config.custom.player_blocking;
    if mode != 1 && mode != 2 {
        return Ok(None);
    }
    // The regions' tables are the world's size: a tile whose region is past them is an index out of bounds.
    let region = regions::region_of(x, y);
    if !(0..world_area::REGIONS).contains(&region) {
        return Err(Fault::index_out_of_bounds(format!(
            "Index {region} out of bounds for length {}",
            world_area::REGIONS
        )));
    }
    if !world.regions.player_may_stand(x, y) {
        return Ok(None);
    }
    Ok(world
        .regions
        .player_at_seen(&world.players, x, y, |o| o != p && !view::invisible_to(world, o, MobRef::Player(p))))
}

/// What [`is_player_blocking`] does to the walker: the tile kept as the last clicked, the player found faced.
fn tested_player_blocking(world: &mut GameWorld, p: PlayerId, x: i32, y: i32, other: Option<PlayerId>) {
    world.player_mut(p).last_tile_clicked = world_area::pack(x, y);
    if let Some(other) = other {
        let (ox, oy) = (world.player(other).mob.x, world.player(other).mob.y);
        world.player_mut(p).mob.face(ox, oy);
    }
}

/// `PathValidation.isPlayerBlocking` (PathValidation.java:637-655): the tile kept as the last clicked, then in modes
/// 1 and 2 the first other player on it the walker can see, faced and blocking.
pub fn is_player_blocking(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<bool, Fault> {
    world.player_mut(p).last_tile_clicked = world_area::pack(x, y);
    let other = player_blocking(world, p, x, y)?;
    tested_player_blocking(world, p, x, y, other);
    Ok(other.is_some())
}

/// `PathValidation.isMobBlocking(player, x, y)` (PathValidation.java:658-693): only an NPC blocks a player, the
/// first on the tile the player can see, alive, by `npc_blocking`.
pub fn blocks_player(world: &GameWorld, walker: PlayerId, x: i32, y: i32) -> Result<bool, Fault> {
    let w = world.player(walker);
    if w.mob.x == x && w.mob.y == y {
        return Ok(false);
    }
    let Some(other) = world.regions.npc_at_seen(&world.npc_arena, x, y, |n| !view::npc_invisible_to(world, n, walker))
    else {
        return Ok(false);
    };
    let npc = world.npc(other);
    if npc.mob.killed || npc.mob.removed {
        return Ok(false);
    }
    let def = world.npc_def(other);
    Ok(match world.config.custom.npc_blocking {
        // The walker's combat level under twice the NPC's plus one, and an aggressive NPC
        // (PathValidation.java:672-675).
        1 => view::player_combat_level(world, walker)? < def.combat_level * 2 + 1 && def.aggressive,
        2 => def.aggressive,
        3 => def.attackable,
        4 => true,
        _ => false,
    })
}

/// `PathValidation.checkDiagonalPassThroughCollisions` (PathValidation.java:283-312).
fn diagonal_pass_through(world: &GameWorld, x: i32, y: i32, nx: i32, ny: i32) -> Result<bool, Fault> {
    if nx == x - 1 && ny == y - 1 {
        northeast(world, x, y)
    } else if nx == x + 1 && ny == y - 1 {
        northwest(world, x, y)
    } else if nx == x - 1 && ny == y + 1 {
        southeast(world, x, y)
    } else if nx == x + 1 && ny == y + 1 {
        southwest(world, x, y)
    } else {
        Ok(false)
    }
}

fn mask(world: &GameWorld, x: i32, y: i32) -> Result<i32, Fault> {
    world.traversal_mask(x, y)
}

fn northeast(w: &GameWorld, x: i32, y: i32) -> Result<bool, Fault> {
    if (mask(w, x - 1, y)? & (FULL_BLOCK_A + FULL_BLOCK_C)) != 0 {
        if (mask(w, x, y - 1)? & WALL_EAST) != 0 {
            return Ok(true);
        }
        if (mask(w, x - 1, y - 1)? & WALL_WEST) != 0 {
            return Ok(true);
        }
    }
    if (mask(w, x, y - 1)? & (FULL_BLOCK_A + FULL_BLOCK_C)) != 0 {
        if (mask(w, x - 1, y)? & WALL_NORTH) != 0 {
            return Ok(true);
        }
        return Ok((mask(w, x - 1, y - 1)? & WALL_SOUTH) != 0);
    }
    Ok(false)
}

/// The second wall test reads the tile south-west, not north-west (PathValidation.java:385).
fn northwest(w: &GameWorld, x: i32, y: i32) -> Result<bool, Fault> {
    if (mask(w, x + 1, y)? & (FULL_BLOCK_B + FULL_BLOCK_C)) != 0 {
        if (mask(w, x, y - 1)? & WALL_WEST) != 0 {
            return Ok(true);
        }
        if (mask(w, x + 1, y + 1)? & WALL_EAST) != 0 {
            return Ok(true);
        }
    }
    if (mask(w, x, y - 1)? & (FULL_BLOCK_B + FULL_BLOCK_C)) != 0 {
        if (mask(w, x + 1, y)? & WALL_NORTH) != 0 {
            return Ok(true);
        }
        return Ok((mask(w, x + 1, y - 1)? & WALL_SOUTH) != 0);
    }
    Ok(false)
}

fn southeast(w: &GameWorld, x: i32, y: i32) -> Result<bool, Fault> {
    if (mask(w, x - 1, y)? & (FULL_BLOCK_B + FULL_BLOCK_C)) != 0 {
        if (mask(w, x, y + 1)? & WALL_EAST) != 0 {
            return Ok(true);
        }
        if (mask(w, x - 1, y + 1)? & WALL_WEST) != 0 {
            return Ok(true);
        }
    }
    if (mask(w, x, y + 1)? & (FULL_BLOCK_B + FULL_BLOCK_C)) != 0 {
        if (mask(w, x - 1, y)? & WALL_SOUTH) != 0 {
            return Ok(true);
        }
        return Ok((mask(w, x - 1, y + 1)? & WALL_NORTH) != 0);
    }
    Ok(false)
}

fn southwest(w: &GameWorld, x: i32, y: i32) -> Result<bool, Fault> {
    if (mask(w, x + 1, y)? & (FULL_BLOCK_A + FULL_BLOCK_C)) != 0 {
        if (mask(w, x, y + 1)? & WALL_WEST) != 0 {
            return Ok(true);
        }
        if (mask(w, x + 1, y + 1)? & WALL_EAST) != 0 {
            return Ok(true);
        }
    }
    if (mask(w, x, y + 1)? & (FULL_BLOCK_A + FULL_BLOCK_C)) != 0 {
        if (mask(w, x + 1, y)? & WALL_SOUTH) != 0 {
            return Ok(true);
        }
        return Ok((mask(w, x + 1, y + 1)? & WALL_NORTH) != 0);
    }
    Ok(false)
}
