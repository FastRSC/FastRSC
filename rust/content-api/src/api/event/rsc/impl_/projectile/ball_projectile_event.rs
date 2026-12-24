use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.projectile.BallProjectileEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct BallProjectileEvent(pub Handle);
handle!(BallProjectileEvent);
impl BallProjectileEvent {
    pub fn new_with(
        cx: &Cx,
        _world: World,
        _caster: Mob,
        _opponent: Option<Mob>,
        _type_: i32,
        _hooks: Rc<dyn BallProjectileEventHooks>,
    ) -> Result<BallProjectileEvent> {
        crate::eng::api::event::rsc::impl_::projectile::ball_projectile_event::ball_projectile_event_new_with(
            cx, _world, _caster, _opponent, _type_, _hooks,
        )
    }
}
/// What an anonymous class of `BallProjectileEvent` overrides; `this` is the object made.
pub trait BallProjectileEventHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn do_spell(&self, cx: &Cx, this: BallProjectileEvent) -> Result<()>;
}
impl From<BallProjectileEvent> for GameTickEvent {
    fn from(x: BallProjectileEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
