use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.projectile.CustomProjectileEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CustomProjectileEvent(pub Handle);
handle!(CustomProjectileEvent);
impl CustomProjectileEvent {
    pub fn new_with(
        cx: &Cx,
        _world: World,
        _caster: Mob,
        _opponent: Option<Mob>,
        _type_: i32,
        _hooks: Rc<dyn CustomProjectileEventHooks>,
    ) -> Result<CustomProjectileEvent> {
        crate::eng::api::event::rsc::impl_::projectile::custom_projectile_event::custom_projectile_event_new_with(
            cx, _world, _caster, _opponent, _type_, _hooks,
        )
    }
}
/// What an anonymous class of `CustomProjectileEvent` overrides; `this` is the object made.
pub trait CustomProjectileEventHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn do_spell(&self, cx: &Cx, this: CustomProjectileEvent) -> Result<()>;
}
impl From<CustomProjectileEvent> for GameTickEvent {
    fn from(x: CustomProjectileEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
