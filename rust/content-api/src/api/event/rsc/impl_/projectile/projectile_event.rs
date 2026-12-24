use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.projectile.ProjectileEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ProjectileEvent(pub Handle);
handle!(ProjectileEvent);
impl ProjectileEvent {
    pub fn new(
        cx: &Cx,
        _world: World,
        _caster: Option<Mob>,
        _opponent: Mob,
        _damage: i32,
        _type_: i32,
    ) -> Result<ProjectileEvent> {
        crate::eng::api::event::rsc::impl_::projectile::projectile_event::projectile_event_new(
            cx, _world, _caster, _opponent, _damage, _type_,
        )
    }
}
impl From<ProjectileEvent> for GameTickEvent {
    fn from(x: ProjectileEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
