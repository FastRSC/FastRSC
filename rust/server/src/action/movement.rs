//! A mob's walking queue as the interactions see it, for a player or an NPC: `WalkingQueue.getNextMovement`,
//! `Mob.walkToEntity`, `Mob.resetPath` and `Mob.finishedPath`.

use crate::fault::Fault;
use crate::model::{GameWorld, MobRef};
use crate::npc::pathing;
use crate::player::walking;
use fastrsc_world::map::world_area;

/// `WalkingQueue.getNextMovement` (WalkingQueue.java:116-127): where the next step leads, or where the mob stands.
pub fn next_movement(world: &mut GameWorld, m: MobRef) -> Result<(i32, i32), Fault> {
    match m {
        MobRef::Player(p) => {
            let player = world.player(p);
            let (x, y) = (player.mob.x, player.mob.y);
            let Some(&[nx, ny]) = player.walk_queue.front() else { return Ok((x, y)) };
            if !pathing::check_adjacent_for_player(world, p, x, y, nx, ny)? {
                return Ok((x, y));
            }
            Ok((nx, ny))
        }
        MobRef::Npc(id) => {
            let n = world.npc(id);
            let (x, y) = (n.mob.x, n.mob.y);
            if n.path_len == 0 {
                return Ok((x, y));
            }
            let next = n.path[n.path_head];
            let nx = world_area::x(next);
            let ny = world_area::y(next);
            if !pathing::check_adjacent(world, id, x, y, nx, ny)? {
                return Ok((x, y));
            }
            Ok((nx, ny))
        }
    }
}

/// `Mob.walkToEntity` (Mob.java:715-721): the queue reset, then one step's path to the tile.
pub fn walk_to_entity(world: &mut GameWorld, m: MobRef, x: i32, y: i32) -> Result<(), Fault> {
    match m {
        MobRef::Player(p) => walking::walk_to_entity(world, p, x, y),
        MobRef::Npc(n) => pathing::walk(world, n, x, y, false),
    }
}

/// `Mob.setLocation(point, false)`: a player's or an NPC's.
pub fn set_location(world: &mut GameWorld, m: MobRef, x: i32, y: i32) -> Result<(), Fault> {
    match m {
        MobRef::Player(p) => walking::set_location(world, p, x, y),
        MobRef::Npc(n) => {
            pathing::move_to(world, n, x, y);
            Ok(())
        }
    }
}

/// `Mob.resetPath`.
pub fn reset_path(world: &mut GameWorld, m: MobRef) -> Result<(), Fault> {
    match m {
        MobRef::Player(p) => walking::reset(world, p),
        MobRef::Npc(n) => {
            world.npc_mut(n).reset_path();
            Ok(())
        }
    }
}

pub fn finished_path(world: &GameWorld, m: MobRef) -> bool {
    match m {
        MobRef::Player(p) => world.player(p).walk_queue.is_empty(),
        MobRef::Npc(n) => world.npc(n).finished_path(),
    }
}
