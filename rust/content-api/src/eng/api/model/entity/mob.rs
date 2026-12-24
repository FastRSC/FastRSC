//! `Mob` (model/entity/Mob.java): a player or an NPC.

use crate::api::model::entity::mob::Mob;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::model::entity::npc::npc;
use crate::eng::api::model::point;
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::fault::{Fault, Result};
use fastrsc_server::model::{GameWorld, MobRef};

pub fn mob_get_world(_cx: &Cx, this: Mob) -> Result<World> {
    handles::mob_ref(this)?;
    Ok(World(handles::make(Tag::World, 0)))
}

pub fn mob_get_index(cx: &Cx, this: Mob) -> Result<i32> {
    let m = handles::mob_ref(this)?;
    Ok(world(cx, |w: &mut GameWorld| match m {
        MobRef::Player(p) => w.player(p).index,
        MobRef::Npc(n) => w.npc(n).index,
    }))
}

pub fn mob_get_location(cx: &Cx, this: Mob) -> Result<Option<Point>> {
    let m = handles::mob_ref(this)?;
    Ok(Some(world(cx, |w: &mut GameWorld| point::of(w.mob(m).x, w.mob(m).y))))
}

pub fn mob_is_npc(_cx: &Cx, this: Mob) -> Result<bool> {
    Ok(matches!(handles::mob_ref(this)?, MobRef::Npc(_)))
}

/// `Mob.resetPath` (Mob.java:1117-1119), the engine's.
pub fn mob_reset_path(cx: &Cx, this: Mob) -> Result<()> {
    let m = handles::mob_ref(this)?;
    engine(cx, |w| fastrsc_server::action::movement::reset_path(w, m))
}

/// `Mob.setLocation(point, teleported)` (Mob.java:667-677) for an NPC; a player's is `Player.setLocation`.
pub fn mob_set_location_point_bool(cx: &Cx, this: Mob, at: Option<Point>, teleported: bool) -> Result<()> {
    match handles::mob_ref(this)? {
        MobRef::Npc(n) => {
            let (x, y) = point::xy(at.ok_or_else(Fault::null)?)?;
            world(cx, |w: &mut GameWorld| npc::set_location(w, n, x, y, teleported));
            Ok(())
        }
        MobRef::Player(p) => crate::eng::api::model::entity::player::player::player_set_location_point_bool(
            cx,
            handles::player(p),
            at,
            teleported,
        ),
    }
}

/// `Mob.getWalkingQueue` (Mob.java:426-428).
pub fn mob_get_walking_queue(_cx: &Cx, this: Mob) -> Result<crate::api::model::walking_queue::WalkingQueue> {
    Ok(crate::eng::api::model::walking_queue::of(handles::mob_ref(this)?))
}
