use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.custom.NpcLootEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NpcLootEvent(pub Handle);
handle!(NpcLootEvent);
impl NpcLootEvent {
    pub fn new(
        cx: &Cx,
        _world: World,
        _location: Option<Point>,
        _npc_id: i32,
        _npc_amount: i32,
        _item_id: i32,
        _item_amount: i32,
        _npc_life_time: i32,
    ) -> Result<NpcLootEvent> {
        crate::eng::api::event::custom::npc_loot_event::npc_loot_event_new(
            cx,
            _world,
            _location,
            _npc_id,
            _npc_amount,
            _item_id,
            _item_amount,
            _npc_life_time,
        )
    }
}
impl From<NpcLootEvent> for GameTickEvent {
    fn from(x: NpcLootEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
