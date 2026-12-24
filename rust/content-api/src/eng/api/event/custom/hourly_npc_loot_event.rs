//! `HourlyNpcLootEvent` (event/custom/HourlyNpcLootEvent.java): an NPC loot event each hour, handed its lifetime in
//! minutes, as the loot event reads it: a deliberate deviation (design §2, U44).

use super::hourly_event::{self as hourly, Action};
use crate::api::event::custom::hourly_npc_loot_event::HourlyNpcLootEvent;
use crate::api::event::custom::npc_loot_event::NpcLootEvent;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::fault::Result;
use crate::handle::HandleType;
use std::rc::Rc;

pub(crate) struct Loot {
    location: Point,
    npc_id: i32,
    npc_amount: i32,
    item_id: i32,
    item_amount: i32,
    npc_lifetime: i32,
    event_message: String,
}

/// `new HourlyNpcLootEvent(...)` (HourlyNpcLootEvent.java:34-43): on the hour.
#[allow(clippy::too_many_arguments)]
pub fn hourly_npc_loot_event_new(
    cx: &Cx,
    _world: World,
    life_time: i32,
    event_message: &str,
    location: Point,
    npc_id: i32,
    npc_amount: i32,
    item_id: i32,
    item_amount: i32,
    npc_life_time: i32,
) -> Result<HourlyNpcLootEvent> {
    let loot = Loot {
        location,
        npc_id,
        npc_amount,
        item_id,
        item_amount,
        npc_lifetime: npc_life_time,
        event_message: event_message.to_string(),
    };
    hourly::new(cx, life_time, 0, "Hourly NPC Loot Event", loot)
}

fn of(cx: &Cx, this: HourlyNpcLootEvent) -> Result<Rc<hourly::Hourly<Loot>>> {
    hourly::of::<Loot>(cx, this.handle())
}

pub fn hourly_npc_loot_event_get_location(cx: &Cx, this: HourlyNpcLootEvent) -> Result<Point> {
    Ok(of(cx, this)?.action.location)
}

pub fn hourly_npc_loot_event_get_npc_id(cx: &Cx, this: HourlyNpcLootEvent) -> Result<i32> {
    Ok(of(cx, this)?.action.npc_id)
}

pub fn hourly_npc_loot_event_get_npc_amount(cx: &Cx, this: HourlyNpcLootEvent) -> Result<i32> {
    Ok(of(cx, this)?.action.npc_amount)
}

pub fn hourly_npc_loot_event_get_npc_lifetime(cx: &Cx, this: HourlyNpcLootEvent) -> Result<i32> {
    Ok(of(cx, this)?.action.npc_lifetime)
}

pub fn hourly_npc_loot_event_get_life_time(cx: &Cx, this: HourlyNpcLootEvent) -> Result<i32> {
    Ok(of(cx, this)?.life_time())
}

pub fn hourly_npc_loot_event_get_elapsed_hours(cx: &Cx, this: HourlyNpcLootEvent) -> Result<i64> {
    Ok(of(cx, this)?.elapsed_hours())
}

pub fn hourly_npc_loot_event_get_life_time_left(cx: &Cx, this: HourlyNpcLootEvent) -> Result<i64> {
    Ok(of(cx, this)?.life_time_left())
}

impl Action for Loot {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.event.custom.HourlyNpcLootEvent"
    }

    fn rng_name(&self) -> &'static str {
        "HourlyNpcLootEvent"
    }

    /// HourlyNpcLootEvent.java:45-51.
    fn action(&self, cx: &Cx) -> Result<()> {
        let w = crate::eng::api::model::world::world::handle();
        let event = NpcLootEvent::new(
            cx,
            w,
            Some(self.location),
            self.npc_id,
            self.npc_amount,
            self.item_id,
            self.item_amount,
            self.npc_lifetime,
        )?;
        w.get_server(cx)?.get_game_event_handler(cx)?.add(cx, Some(event.into()))?;
        for p in w.get_players(cx)?.to_vec() {
            crate::api::net::rsc::action_sender::send_message(
                cx,
                Some(p),
                None,
                Some(MessageType::QUEST),
                Some(&self.event_message),
                0,
                None,
            )?;
        }
        Ok(())
    }
}
