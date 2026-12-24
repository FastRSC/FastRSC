use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.custom.HourlyNpcLootEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HourlyNpcLootEvent(pub Handle);
handle!(HourlyNpcLootEvent);
impl HourlyNpcLootEvent {
    pub fn get_elapsed_hours(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::event::custom::hourly_npc_loot_event::hourly_npc_loot_event_get_elapsed_hours(cx, self)
    }
    pub fn get_life_time(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::event::custom::hourly_npc_loot_event::hourly_npc_loot_event_get_life_time(cx, self)
    }
    pub fn get_life_time_left(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::event::custom::hourly_npc_loot_event::hourly_npc_loot_event_get_life_time_left(cx, self)
    }
    pub fn get_location(self, cx: &Cx) -> Result<Point> {
        crate::eng::api::event::custom::hourly_npc_loot_event::hourly_npc_loot_event_get_location(cx, self)
    }
    pub fn get_npc_amount(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::event::custom::hourly_npc_loot_event::hourly_npc_loot_event_get_npc_amount(cx, self)
    }
    pub fn get_npc_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::event::custom::hourly_npc_loot_event::hourly_npc_loot_event_get_npc_id(cx, self)
    }
    pub fn get_npc_lifetime(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::event::custom::hourly_npc_loot_event::hourly_npc_loot_event_get_npc_lifetime(cx, self)
    }
    pub fn new(
        cx: &Cx,
        _world: World,
        _life_time: i32,
        _event_message: &str,
        _location: Point,
        _npc_id: i32,
        _npc_amount: i32,
        _item_id: i32,
        _item_amount: i32,
        _npc_life_time: i32,
    ) -> Result<HourlyNpcLootEvent> {
        crate::eng::api::event::custom::hourly_npc_loot_event::hourly_npc_loot_event_new(
            cx,
            _world,
            _life_time,
            _event_message,
            _location,
            _npc_id,
            _npc_amount,
            _item_id,
            _item_amount,
            _npc_life_time,
        )
    }
}
impl From<HourlyNpcLootEvent> for GameTickEvent {
    fn from(x: HourlyNpcLootEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
