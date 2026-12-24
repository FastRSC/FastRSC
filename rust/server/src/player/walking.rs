//! A player's walking: `Path.addStep` per waypoint the client sent (Path.java:49-164), and
//! `WalkingQueue.processNextMovement` once a tick (WalkingQueue.java:54-110).

use crate::action::actions;
use crate::content::{Trigger, TriggerKind};
use crate::fault::Fault;
use crate::model::{GameWorld, MobRef, PlayerId};
use crate::npc::pathing;
use crate::protocol::outbound::TeleBubble;
use crate::view;
use fastrsc_world::map::world_area;

/// `Path.MAXIMUM_SIZE`: waypoints, the start included.
const MAX_PATH: usize = 50;
/// `KITTEN_ACTIVITY_THRESHOLD` (Player.java:82).
const KITTEN_ACTIVITY: i32 = 50;
/// `ItemId.CAT`.
const CAT: i32 = 1119;
/// `ItemId.KITTEN`.
const KITTEN: i32 = 1096;

/// `WalkRequest` after its checks (WalkRequest.java:96-110): the old path dropped, the first step and each offset
/// from it added, the start dropped. `walk_to_point` is the path's type, a walk to a point or to an entity (:99).
pub fn walk_to(
    world: &mut GameWorld,
    p: PlayerId,
    first_x: i32,
    first_y: i32,
    dx: &[i32],
    dy: &[i32],
    walk_to_point: bool,
) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.walk_queue.clear();
    player.path_set = true;
    let mut path = vec![[player.mob.x, player.mob.y]];
    let mut result = add_step(world, p, &mut path, first_x, first_y, walk_to_point);
    for (i, &ox) in dx.iter().enumerate() {
        if result.is_err() {
            break;
        }
        // An offset with no partner is an index out of bounds.
        result = match dy.get(i) {
            Some(&oy) => {
                add_step(world, p, &mut path, first_x.wrapping_add(ox), first_y.wrapping_add(oy), walk_to_point)
            }
            None => Err(Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", dy.len()))),
        };
    }
    result?;
    world.player_mut(p).walk_queue.extend(path.into_iter().skip(1));
    Ok(())
}

/// `Mob.walk` (Mob.java:689-697), a script's walk: the queue reset, which runs a drop waiting on the walk, then a
/// path to the tile as a walk to a point. `WalkingQueue.finished` is an empty `walk_queue`.
pub fn walk(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    reset(world, p)?;
    walk_to(world, p, x, y, &[], &[], true)
}

/// `Mob.walkToEntity` (Mob.java:715-721): the queue reset, which runs a drop waiting on the walk, then one waypoint
/// at the tile.
pub fn walk_to_entity(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    reset(world, p)?;
    let player = world.player_mut(p);
    player.path_set = true;
    let mut path = vec![[player.mob.x, player.mob.y]];
    add_step(world, p, &mut path, x, y, false)?;
    world.player_mut(p).walk_queue.extend(path.into_iter().skip(1));
    Ok(())
}

/// `Path.addStep`: one tile per move, sliding along walls, as an NPC's path does.
///
/// Upstream walks on past a full path, a pass a tile to each later step however far (Path.java:79-164), each pass
/// checking collisions from the last waypoint and adding nothing (:166-204): a packet of far steps would cost the
/// game thread seconds. Those passes are left out where they would repeat the pass before, to the same end
/// ([`repeats`]): whatever their checks read or do (a tile outside the world throws, and in mode 2 each check runs
/// the player-blocking test, which keeps the tile and faces a player), the pass before read and did it already. What
/// is left of the walk is upstream's, pass for pass.
fn add_step(
    world: &mut GameWorld,
    p: PlayerId,
    path: &mut Vec<[i32; 2]>,
    x: i32,
    y: i32,
    walk_to_point: bool,
) -> Result<(), Fault> {
    let [mut last_x, mut last_y] = path[path.len() - 1];
    let mut diff_x = x.wrapping_sub(last_x);
    let mut diff_y = y.wrapping_sub(last_y);
    let tested = world.config.custom.player_blocking == 1 && walk_to_point && !world.player(p).mob.is_following();
    // The walk to a point's test made, and the walk let on: the test again would find the same.
    let mut test_passed = false;
    // The last pass's checks (signature) and step, when it began on a full path and stepped; -1 for none.
    let mut stepped = -1;
    let mut step_x = 0;
    let mut step_y = 0;
    while diff_x.wrapping_abs() > 0 || diff_y.wrapping_abs() > 0 {
        if stepped >= 0 && !(tested && !test_passed && (diff_x.wrapping_abs() == 1 || diff_y.wrapping_abs() == 1)) {
            let passes = repeats(last_x, last_y, x, y, diff_x, diff_y, stepped, step_x, step_y);
            if passes > 0 {
                diff_x = diff_x.wrapping_sub(passes.wrapping_mul(step_x));
                diff_y = diff_y.wrapping_sub(passes.wrapping_mul(step_y));
            }
        }
        let full = path.len() == MAX_PATH;
        let checks = if full { signature(last_x, last_y, x, y, diff_x, diff_y) } else { -1 };
        let was_x = diff_x;
        let was_y = diff_y;
        stepped = -1;
        let move_x = diff_x.clamp(-1, 1);
        let move_y = diff_y.clamp(-1, 1);
        let near_x = x.wrapping_sub(diff_x.wrapping_sub(move_x));
        let near_y = y.wrapping_sub(diff_y.wrapping_sub(move_y));
        let at_x = x.wrapping_sub(diff_x);
        let at_y = y.wrapping_sub(diff_y);
        let can_walk_x = adjacent(world, p, last_x, last_y, near_x, at_y)?;
        let can_walk_y = adjacent(world, p, last_x, last_y, at_x, near_y)?;
        let can_walk_xy = adjacent(world, p, last_x, last_y, near_x, near_y)?;
        // A walk to a point ends short of a player it can see on the target once either axis is one off it
        // (Path.java:91-99), which need not be the last step.
        if tested && (diff_x.wrapping_abs() == 1 || diff_y.wrapping_abs() == 1) {
            if pathing::is_player_blocking(world, p, x, y)? {
                return Ok(());
            }
            test_passed = true;
        }
        let mut zigzag = false;
        if diff_x.wrapping_abs() > 0 && diff_y.wrapping_abs() > 0 && can_walk_x && can_walk_y {
            zigzag = !can_walk_xy;
            if can_walk_xy {
                diff_x = diff_x.wrapping_sub(move_x);
                diff_y = diff_y.wrapping_sub(move_y);
            } else {
                let can_walk_x2 = adjacent(world, p, near_x, at_y, near_x, near_y)?;
                let can_walk_y2 = adjacent(world, p, at_x, near_y, near_x, near_y)?;
                if can_walk_x2 {
                    diff_x = diff_x.wrapping_sub(move_x);
                } else if can_walk_y2 {
                    diff_y = diff_y.wrapping_sub(move_y);
                } else {
                    return Ok(());
                }
            }
        } else if diff_x.wrapping_abs() > 0 && can_walk_x {
            diff_x = diff_x.wrapping_sub(move_x);
        } else if diff_y.wrapping_abs() > 0 && can_walk_y {
            diff_y = diff_y.wrapping_sub(move_y);
        } else {
            diff_x = diff_x.wrapping_sub(move_x);
            diff_y = diff_y.wrapping_sub(move_y);
        }
        if full && !zigzag {
            stepped = checks;
            step_x = was_x.wrapping_sub(diff_x);
            step_y = was_y.wrapping_sub(diff_y);
        }
        // addStepInternal: at most 50 waypoints; a step that goes nowhere is not one (Path.java:166-204).
        let sx = x.wrapping_sub(diff_x);
        let sy = y.wrapping_sub(diff_y);
        if path.len() < MAX_PATH && (sx != last_x || sy != last_y) {
            path.push([sx, sy]);
            last_x = sx;
            last_y = sy;
        }
    }
    Ok(())
}

/// The checks of a pass from the last waypoint `last_x`, `last_y` toward `x`, `y` with `diff_x`, `diff_y` left: of
/// each of its three destinations, the sign of each axis from the waypoint and whether it is a diagonal neighbour,
/// all that a collision check from the waypoint reads of it ([`pathing::check_adjacent_for_player`]).
fn signature(last_x: i32, last_y: i32, x: i32, y: i32, diff_x: i32, diff_y: i32) -> i32 {
    let ox = x.wrapping_sub(diff_x).wrapping_sub(last_x);
    let oy = y.wrapping_sub(diff_y).wrapping_sub(last_y);
    let mx = diff_x.signum();
    let my = diff_y.signum();
    toward(ox.wrapping_add(mx), oy) * 27 * 27
        + toward(ox, oy.wrapping_add(my)) * 27
        + toward(ox.wrapping_add(mx), oy.wrapping_add(my))
}

fn toward(dx: i32, dy: i32) -> i32 {
    let neighbour = dx.wrapping_abs() == 1 && dy.wrapping_abs() == 1;
    ((dx.signum() + 1) * 3 + dy.signum() + 1) * 3 + i32::from(neighbour)
}

/// How many passes, from this one at `diff_x`, `diff_y` on, repeat the pass before on the same full path, which
/// began with the checks `checks` and stepped `step_x`, `step_y`: each the same checks, so the same answers, reads
/// and player-blocking tests, and the same step. This pass's checks are those, and each axis that steps has left the
/// waypoint by two or more, so every pass after it while both axes keep a step to go reads each destination at the
/// same signs and at no diagonal neighbour; it takes the same branch while the same axes have steps left. That lasts
/// until an axis that steps is one off its step, where the pass is upstream's again. None (0 or less) when this
/// pass's checks are not those, or an axis that steps is within one of the waypoint.
#[allow(clippy::too_many_arguments, reason = "upstream's pass, as its state is")]
fn repeats(
    last_x: i32,
    last_y: i32,
    x: i32,
    y: i32,
    diff_x: i32,
    diff_y: i32,
    checks: i32,
    step_x: i32,
    step_y: i32,
) -> i32 {
    if signature(last_x, last_y, x, y, diff_x, diff_y) != checks {
        return 0;
    }
    let mut passes = i32::MAX;
    if step_x != 0 {
        if x.wrapping_sub(diff_x).wrapping_sub(last_x).wrapping_abs() < 2 || diff_x.signum() != step_x {
            return 0;
        }
        passes = diff_x.wrapping_abs().wrapping_sub(1);
    }
    if step_y != 0 {
        if y.wrapping_sub(diff_y).wrapping_sub(last_y).wrapping_abs() < 2 || diff_y.signum() != step_y {
            return 0;
        }
        passes = passes.min(diff_y.wrapping_abs().wrapping_sub(1));
    }
    if passes == i32::MAX { 0 } else { passes }
}

/// `Player.teleport(x, y, bubble)` (Player.java:2932-2950): a fight ended first; with the bubble, shown where the
/// player stood to each player in view who may see it, then to the player; the move as a teleport, the path reset,
/// the world info.
pub fn teleport(world: &mut GameWorld, p: PlayerId, x: i32, y: i32, bubble: bool) -> Result<(), Fault> {
    if world.player(p).mob.in_combat() {
        world.set_last_opponent(MobRef::Player(p), None);
        world.reset_combat(MobRef::Player(p))?;
    }
    if bubble {
        let (px, py) = (world.player(p).mob.x, world.player(p).mob.y);
        crate::feed::FeedRecorder::with(world, |feed, world| feed.bubble(world, p, px, py, false));
        for other in view::players_in_view(world, px, py) {
            if !view::invisible_to(world, p, MobRef::Player(other)) {
                let (ox, oy) = (world.player(other).mob.x, world.player(other).mob.y);
                actions::send(world, other, TeleBubble { grab: false, dx: px - ox, dy: py - oy })?;
            }
        }
        actions::send(world, p, TeleBubble { grab: false, dx: 0, dy: 0 })?;
    }
    // Player.setLocation(point, true) (Player.java:2953-2967), then Mob.setLocation (Mob.java:667-677).
    morph_walk(world, p, x, y)?;
    let now = world.game_time();
    let player = world.player_mut(p);
    player.appearance_changed = true;
    player.mob.teleporting = true;
    player.last_moved = now;
    player.warned_to_move = false;
    player.mob.x = x;
    player.mob.y = y;
    world.regions.moved_player_checked(&mut world.players, p)?;
    reset(world, p)?;
    crate::login::world_entry::send_world_info(world, p)
}

/// `Functions.displayTeleportBubble` (Functions.java:1372-1377), content's: the bubble at a tile, to every player in
/// view of `p`, itself among them, each at its own offset.
pub fn teleport_bubble(world: &mut GameWorld, p: PlayerId, x: i32, y: i32, grab: bool) -> Result<(), Fault> {
    crate::feed::FeedRecorder::with(world, |feed, world| feed.bubble(world, p, x, y, grab));
    let (px, py) = (world.player(p).mob.x, world.player(p).mob.y);
    for other in view::players_in_view(world, px, py) {
        let (ox, oy) = (world.player(other).mob.x, world.player(other).mob.y);
        actions::send(world, other, TeleBubble { grab, dx: x - ox, dy: y - oy })?;
    }
    Ok(())
}

/// `WalkingQueue.reset` (WalkingQueue.java:129-139), which `Mob.resetPath` calls: no path, then the drop waiting on
/// the walk, if any, run.
pub fn reset(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.walk_queue.clear();
    player.path_set = false;
    if player.drop_item_event.is_some() {
        // Mob.runDropEvent(true) (WalkingQueue.java:129-135).
        return super::item_actions::run_drop_event(world, p, true);
    }
    Ok(())
}

fn adjacent(world: &mut GameWorld, p: PlayerId, sx: i32, sy: i32, dx: i32, dy: i32) -> Result<bool, Fault> {
    pathing::check_adjacent_for_player(world, p, sx, sy, dx, dy)
}

/// `WalkingQueue.processNextMovement` for a player (WalkingQueue.java:66-114): a path set and walked to its end is
/// reset now, so a drop that waited on it runs the tick after the last step.
pub fn step(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if !world.player(p).path_set {
        finished_walking(world, p);
        return Ok(());
    }
    let Some([nx, ny]) = world.player_mut(p).walk_queue.pop_front() else {
        finished_walking(world, p);
        return reset(world, p);
    };
    let player = world.player_mut(p);
    player.was_walking = true;
    // A player content set to blink (::blink) is put at the path's end at once, and stays put on its last step
    // (WalkingQueue.java:81-87).
    if player.mob.attributes.get(&"blink".to_string()).and_then(|v| v.downcast_ref::<bool>()) == Some(&true) {
        if let Some(&[lx, ly]) = player.walk_queue.back() {
            teleport(world, p, lx, ly, false)?;
        }
        return Ok(());
    }
    let (x, y) = (player.mob.x, player.mob.y);
    if !adjacent(world, p, x, y, nx, ny)? {
        return reset(world, p);
    }
    world.player_mut(p).mob.face(nx, ny);
    set_location(world, p, nx, ny)?;
    increment_activity(world, p, 2)
}

/// `Player.setLocation(point, false)` (Player.java:2953-2967): an unskulled player's appearance counts as changed on
/// every step; then `Mob.setLocation` (Mob.java:665-677).
pub fn set_location(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    if !world.player(p).skulled() {
        world.player_mut(p).appearance_changed = true;
    }
    morph_walk(world, p, x, y)?;
    let now = world.game_time();
    let player = world.player_mut(p);
    if (player.mob.x - x).abs() <= 1 && (player.mob.y - y).abs() <= 1 {
        player.mob.has_moved = true;
    } else {
        player.mob.teleporting = true;
    }
    player.mob.x = x;
    player.mob.y = y;
    player.last_moved = now;
    world.regions.moved_player_checked(&mut world.players, p)
}

/// `handlePlayerFinishedWalking` (WalkingQueue.java:28-61): once a walk runs dry, a player not busy faces another it
/// can see on the tile the player-blocking test last looked at, within a tile of it, and forgets the tile.
fn finished_walking(world: &mut GameWorld, p: PlayerId) {
    let player = world.player(p);
    if player.was_walking && !player.mob.busy && player.last_tile_clicked != -1 {
        let tx = world_area::x(player.last_tile_clicked);
        let ty = world_area::y(player.last_tile_clicked);
        let target =
            world.regions.player_at_seen(&world.players, tx, ty, |o| !view::invisible_to(world, o, MobRef::Player(p)));
        let near = (player.mob.x - tx).abs() <= 1 && (player.mob.y - ty).abs() <= 1;
        if let Some(target) = target.filter(|t| *t != p && near) {
            let (ox, oy) = (world.player(target).mob.x, world.player(target).mob.y);
            world.player_mut(p).mob.face(ox, oy);
        }
        world.player_mut(p).last_tile_clicked = -1;
    }
    world.player_mut(p).was_walking = false;
}

/// `Player.setLocation`'s scenery morph (Player.java:2961-2963): a player morphed into scenery takes it along,
/// before it moves.
pub fn morph_walk(world: &mut GameWorld, p: PlayerId, x: i32, y: i32) -> Result<(), Fault> {
    if world.player(p).scenery_morph >= 0 {
        world.scenery_morph_walk(p, x, y)?;
    }
    Ok(())
}

/// `Player.incrementActivity` (Player.java:1950-1958): 2 a step, 5 a periodic save; every 50 the cat growth trigger,
/// for a player carrying a kitten only, so the player's NPC is not let go: the Sheep Herder herds on, a pickpocketed
/// workman is held. A deliberate deviation (design §2, U38).
pub fn increment_activity(world: &mut GameWorld, p: PlayerId, amount: i32) -> Result<(), Fault> {
    let restrict = world.config.game.restrict_item_id;
    if (0..CAT).contains(&restrict) {
        return Ok(());
    }
    let player = world.player_mut(p);
    player.activity += amount;
    if player.activity >= KITTEN_ACTIVITY {
        player.activity -= KITTEN_ACTIVITY;
        if !player.inventory.iter().any(|i| i.id() == KITTEN) {
            return Ok(());
        }
        // Run from the update phase too, with the epoch standing: the trigger only queues its plugins' events.
        world.dispatch(&Trigger { kind: TriggerKind::CatGrowth, player: p, data: &[] })?;
    }
    Ok(())
}
