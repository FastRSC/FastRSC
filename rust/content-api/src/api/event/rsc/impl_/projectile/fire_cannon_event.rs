use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.projectile.FireCannonEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FireCannonEvent(pub Handle);
handle!(FireCannonEvent);
impl FireCannonEvent {
    pub fn new(cx: &Cx, _world: World, _player: Player) -> Result<FireCannonEvent> {
        crate::eng::api::event::rsc::impl_::projectile::fire_cannon_event::fire_cannon_event_new(cx, _world, _player)
    }
}
impl From<FireCannonEvent> for GameTickEvent {
    fn from(x: FireCannonEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
