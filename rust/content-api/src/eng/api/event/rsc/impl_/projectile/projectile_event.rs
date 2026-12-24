//! `ProjectileEvent` (event/rsc/impl/projectile/ProjectileEvent.java): one the store takes as the engine's own kind.

use super::{Shot, projectile, single_tick};
use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::impl_::projectile::projectile_event::ProjectileEvent;
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::ClassRun;
use crate::eng::{engine, handles};
use crate::fault::{Fault, Result};
use crate::handle::Handle;
use fastrsc_server::combat::projectiles;
use std::rc::Rc;

/// The run of one of exactly this class.
struct Land(Shot);

impl ClassRun for Land {
    fn java_class(&self) -> &'static str {
        projectiles::EVENT_NAME
    }

    /// `action` (ProjectileEvent.java:59-75): the engine's landing.
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        let s = &self.0;
        single_tick(cx, this, || {
            engine(cx, |w| projectiles::land(w, s.caster, s.opponent, s.damage, s.r#type, s.should_chase))
        })
    }
}

/// `new ProjectileEvent(world, caster, opponent, damage, type)` (ProjectileEvent.java:25-27): the NPC hit turns on
/// its caster.
pub fn projectile_event_new(
    cx: &Cx,
    _world: World,
    caster: Option<Mob>,
    opponent: Mob,
    damage: i32,
    r#type: i32,
) -> Result<ProjectileEvent> {
    let caster = handles::mob_ref(caster.ok_or_else(Fault::null)?)?;
    let opponent = handles::mob_ref(opponent)?;
    let shot = Shot { caster, opponent, damage, r#type, should_chase: true };
    let land = Rc::new(Land(shot));
    projectile(cx, shot, DuplicationStrategy::ONE_PER_MOB, land)
}
