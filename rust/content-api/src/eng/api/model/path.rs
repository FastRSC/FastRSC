//! `Path` (model/Path.java): the waypoints content plans for an NPC's walk.

use crate::api::model::entity::mob::Mob;
use crate::api::model::path::{Path, PathType};
use crate::cx::Cx;
use crate::eng::{engine, handles};
use crate::fault::{Fault, Result, Throwable};
use fastrsc_server::model::{MobRef, NpcId};
use fastrsc_server::not_built::unreachable;
use fastrsc_server::npc::pathing;
use std::cell::RefCell;
use std::collections::VecDeque;

const MAXIMUM_SIZE: usize = 50;

pub(crate) struct Planned {
    pub npc: NpcId,
    pub waypoints: RefCell<VecDeque<(i32, i32)>>,
}

/// `new Path(mob, type)` (Path.java:36-41): an NPC's.
pub fn path_new(cx: &Cx, mob: Mob, _type_: PathType) -> Result<Path> {
    let MobRef::Npc(npc) = handles::mob_ref(mob)? else {
        return Err(unreachable("content makes a Path only for an NPC (SheepHerder.java:799)").into());
    };
    Ok(cx.content().heap.alloc(Planned { npc, waypoints: RefCell::new(VecDeque::new()) }))
}

/// `Path.addStep` (Path.java:99-157): from the last waypoint, the NPC's tile for the first, a tile at a time
/// towards the point, around what blocks a diagonal; the plan ends where neither way round is open.
pub fn path_add_step(cx: &Cx, this: Path, x: i32, y: i32) -> Result<()> {
    let path = cx.content().heap.get::<Planned>(this.0)?;
    let n = path.npc;
    engine(cx, |w| {
        let mut waypoints = path.waypoints.borrow_mut();
        if waypoints.is_empty() {
            waypoints.push_back((w.npc(n).mob.x, w.npc(n).mob.y));
        }
        let mut last = *waypoints.back().expect("a start");
        let (mut diff_x, mut diff_y) = (x - last.0, y - last.1);
        while diff_x != 0 || diff_y != 0 {
            let (move_x, move_y) = (diff_x.clamp(-1, 1), diff_y.clamp(-1, 1));
            let (step_x, step_y) = (x - (diff_x - move_x), y - (diff_y - move_y));
            let can_walk_x = pathing::check_adjacent_for_plan(w, n, last.0, last.1, step_x, y - diff_y)?;
            let can_walk_y = pathing::check_adjacent_for_plan(w, n, last.0, last.1, x - diff_x, step_y)?;
            let can_walk_xy = pathing::check_adjacent_for_plan(w, n, last.0, last.1, step_x, step_y)?;
            if diff_x != 0 && diff_y != 0 && can_walk_x && can_walk_y {
                if can_walk_xy {
                    diff_x -= move_x;
                    diff_y -= move_y;
                } else if pathing::check_adjacent_for_plan(w, n, step_x, y - diff_y, step_x, step_y)? {
                    // Both second legs are asked before either is taken, as the plan asks them.
                    pathing::check_adjacent_for_plan(w, n, x - diff_x, step_y, step_x, step_y)?;
                    diff_x -= move_x;
                } else if pathing::check_adjacent_for_plan(w, n, x - diff_x, step_y, step_x, step_y)? {
                    diff_y -= move_y;
                } else {
                    return Ok(());
                }
            } else if diff_x != 0 && can_walk_x {
                diff_x -= move_x;
            } else if diff_y != 0 && can_walk_y {
                diff_y -= move_y;
            } else {
                diff_x -= move_x;
                diff_y -= move_y;
            }
            let next = (x - diff_x, y - diff_y);
            if waypoints.len() < MAXIMUM_SIZE && next != last {
                waypoints.push_back(next);
            }
            last = *waypoints.back().expect("a start");
        }
        Ok(())
    })
}

/// `Path.finish` (Path.java:206-208): the start dropped.
pub fn path_finish(cx: &Cx, this: Path) -> Result<()> {
    let path = cx.content().heap.get::<Planned>(this.0)?;
    match path.waypoints.borrow_mut().pop_front() {
        Some(_) => Ok(()),
        None => Err(Fault::with(Throwable::NoSuchElementException, "")),
    }
}
