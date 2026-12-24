use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.custom.HolidayDropEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HolidayDropEvent(pub Handle);
handle!(HolidayDropEvent);
impl HolidayDropEvent {
    pub fn get_elapsed_hours(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::event::custom::holiday_drop_event::holiday_drop_event_get_elapsed_hours(cx, self)
    }
    pub fn get_items(self, cx: &Cx) -> Result<List<i32>> {
        crate::eng::api::event::custom::holiday_drop_event::holiday_drop_event_get_items(cx, self)
    }
    pub fn get_life_time(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::event::custom::holiday_drop_event::holiday_drop_event_get_life_time(cx, self)
    }
    pub fn get_life_time_left(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::event::custom::holiday_drop_event::holiday_drop_event_get_life_time_left(cx, self)
    }
    pub fn get_minute(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::event::custom::holiday_drop_event::holiday_drop_event_get_minute(cx, self)
    }
    pub fn new(cx: &Cx, _world: World, _life_time: i32, _minute: i32, _items: List<i32>) -> Result<HolidayDropEvent> {
        crate::eng::api::event::custom::holiday_drop_event::holiday_drop_event_new(
            cx, _world, _life_time, _minute, _items,
        )
    }
}
impl From<HolidayDropEvent> for GameTickEvent {
    fn from(x: HolidayDropEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
