//! `WalkingQueue` (model/WalkingQueue.java): a mob's walk, the engine's.

use crate::api::model::path::Path;
use crate::api::model::walking_queue::WalkingQueue;
use crate::cx::Cx;
use crate::eng::api::model::path::Planned;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result, Throwable};
use fastrsc_server::action::movement;
use fastrsc_server::model::npc::MAX_PATH;
use fastrsc_server::model::{GameWorld, MobRef, NpcId};
use fastrsc_server::not_built::unreachable;

/// The walk of `m`.
pub(crate) fn of(m: MobRef) -> WalkingQueue {
    match m {
        MobRef::Player(p) => handles::part(handles::player(p), Tag::WalkingQueue),
        MobRef::Npc(n) => WalkingQueue(handles::make(Tag::NpcWalkingQueue, u64::from(n.0))),
    }
}

fn mob(this: WalkingQueue) -> Result<MobRef> {
    if handles::is(this.0, Tag::WalkingQueue) {
        Ok(MobRef::Player(handles::part_owner(this.0)))
    } else if handles::is(this.0, Tag::NpcWalkingQueue) {
        Ok(MobRef::Npc(NpcId(handles::payload(this.0) as u32)))
    } else {
        Err(Fault::null())
    }
}

/// `WalkingQueue.finished` (WalkingQueue.java:18-23), the engine's.
pub fn walking_queue_finished(cx: &Cx, this: WalkingQueue) -> Result<bool> {
    let m = mob(this)?;
    Ok(world(cx, |w: &mut GameWorld| movement::finished_path(w, m)))
}

/// `WalkingQueue.setPath` (WalkingQueue.java:30-46): an NPC's walk over the path's waypoints, one that does not
/// hold, so a step a mob blocks drops it.
pub fn walking_queue_set_path(cx: &Cx, this: WalkingQueue, path: Option<Path>) -> Result<()> {
    let MobRef::Npc(n) = mob(this)? else {
        return Err(Fault::with(Throwable::ClassCastException, "a player's walk takes no path"));
    };
    let path = cx.content().heap.get::<Planned>(path.ok_or_else(Fault::null)?.0)?;
    let waypoints = path.waypoints.borrow();
    if waypoints.len() > MAX_PATH {
        return Err(
            unreachable("content walks an NPC over a handful of fixed points (SheepHerder.java:795-805)").into()
        );
    }
    world(cx, |w: &mut GameWorld| {
        let npc = w.npc_mut(n);
        for (k, (x, y)) in waypoints.iter().enumerate() {
            npc.path[k] = fastrsc_world::map::world_area::pack(*x, *y);
        }
        npc.path_head = 0;
        npc.path_len = waypoints.len();
        npc.walk_holds = false;
    });
    Ok(())
}
