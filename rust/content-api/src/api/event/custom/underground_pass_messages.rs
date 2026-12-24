use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.custom.UndergroundPassMessages`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct UndergroundPassMessages(pub Handle);
handle!(UndergroundPassMessages);
impl UndergroundPassMessages {
    pub fn new(cx: &Cx, _world: World, _player: Player, _delay: i32) -> Result<UndergroundPassMessages> {
        crate::eng::api::event::custom::underground_pass_messages::underground_pass_messages_new(
            cx, _world, _player, _delay,
        )
    }
}
impl From<UndergroundPassMessages> for GameTickEvent {
    fn from(x: UndergroundPassMessages) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
