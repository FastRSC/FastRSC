use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.custom.HourlyResetEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HourlyResetEvent(pub Handle);
handle!(HourlyResetEvent);
impl HourlyResetEvent {
    pub fn new(cx: &Cx, _world: World, _life_time: i32, _minute: i32) -> Result<HourlyResetEvent> {
        crate::eng::api::event::custom::hourly_reset_event::hourly_reset_event_new(cx, _world, _life_time, _minute)
    }
}
impl From<HourlyResetEvent> for GameTickEvent {
    fn from(x: HourlyResetEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
