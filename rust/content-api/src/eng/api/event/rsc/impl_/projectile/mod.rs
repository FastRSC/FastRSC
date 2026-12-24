//! The projectile events (event/rsc/impl/projectile): each shown as it is made and landing a tick later, over the
//! engine's projectiles (`combat::projectiles`).

pub mod ball_projectile_event;
pub mod custom_projectile_event;
pub mod fire_cannon_event;
pub mod projectile_event;
pub mod range_event_npc;

use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, ClassRun, Run};
use crate::eng::engine;
use crate::fault::Result;
use crate::handle::{Handle, HandleType};
use fastrsc_server::combat::projectiles;
use fastrsc_server::model::MobRef;
use std::rc::Rc;

/// `ProjectileEvent`'s fields (ProjectileEvent.java:15-22).
#[derive(Clone, Copy)]
pub(crate) struct Shot {
    pub caster: MobRef,
    pub opponent: MobRef,
    pub damage: i32,
    pub r#type: i32,
    pub should_chase: bool,
}

/// `new ProjectileEvent(world, caster, opponent, damage, type, setChasing, duplicationStrategy)`
/// (ProjectileEvent.java:33-53) of a class `run` is: a `SingleTickEvent` of one tick owned by the caster, named as
/// the store names its kind (GameEvent.java:81-87), then the engine's launch.
pub(crate) fn projectile<F: HandleType + 'static>(
    cx: &Cx,
    shot: Shot,
    strategy: DuplicationStrategy,
    run: Rc<dyn ClassRun>,
) -> Result<F> {
    let (caster, opponent, r#type) = (shot.caster, shot.opponent, shot.r#type);
    let this: F = event::make(cx, Some(caster), 1, "Projectile Event", strategy, Run::Class(run))?;
    event::hold(cx, this.handle(), caster)?;
    event::hold(cx, this.handle(), opponent)?;
    engine(cx, |w| projectiles::launch(w, caster, opponent, r#type))?;
    Ok(this)
}

/// `SingleTickEvent.run` (SingleTickEvent.java:21-24): the action, then the event runs no longer.
pub(crate) fn single_tick(cx: &Cx, this: Handle, action: impl FnOnce() -> Result<()>) -> Result<()> {
    action()?;
    event::stop(cx, this)
}
