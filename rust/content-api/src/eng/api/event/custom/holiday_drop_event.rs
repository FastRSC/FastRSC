//! `HolidayDropEvent` (event/custom/HolidayDropEvent.java): once an hour, one of its items on every walkable tile of
//! a scattered grid over the surface. The drop draws on (holiday-drop, the world), as the reference scopes it
//! (reference HolidayDropEvent.java:51-55).

use super::hourly_event::{self as hourly, Action};
use crate::api::event::custom::holiday_drop_event::HolidayDropEvent;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::world::world::World;
use crate::api::util::rsc::message_type::MessageType;
use crate::cx::Cx;
use crate::eng::{engine, world};
use crate::fault::{Fault, Result};
use crate::handle::HandleType;
use crate::lang::{List, jstr};
use fastrsc_server::rng::StreamId;

pub(crate) struct Drop {
    items: List<i32>,
}

/// `new HolidayDropEvent(world, lifeTime, minute, items)` (HolidayDropEvent.java:23-31). Upstream's private
/// constructor takes an event message too, which every caller passes as null, so the message to every player
/// (:80-84) is never sent.
pub fn holiday_drop_event_new(
    cx: &Cx,
    _world: World,
    life_time: i32,
    minute: i32,
    items: List<i32>,
) -> Result<HolidayDropEvent> {
    hourly::new(cx, life_time, minute, "Holiday Drop Event", Drop { items })
}

fn of(cx: &Cx, this: HolidayDropEvent) -> Result<std::rc::Rc<hourly::Hourly<Drop>>> {
    hourly::of::<Drop>(cx, this.handle())
}

pub fn holiday_drop_event_get_items(cx: &Cx, this: HolidayDropEvent) -> Result<List<i32>> {
    Ok(of(cx, this)?.action.items.clone())
}

pub fn holiday_drop_event_get_minute(cx: &Cx, this: HolidayDropEvent) -> Result<i32> {
    Ok(of(cx, this)?.minute())
}

pub fn holiday_drop_event_get_life_time(cx: &Cx, this: HolidayDropEvent) -> Result<i32> {
    Ok(of(cx, this)?.life_time())
}

pub fn holiday_drop_event_get_elapsed_hours(cx: &Cx, this: HolidayDropEvent) -> Result<i64> {
    Ok(of(cx, this)?.elapsed_hours())
}

pub fn holiday_drop_event_get_life_time_left(cx: &Cx, this: HolidayDropEvent) -> Result<i64> {
    Ok(of(cx, this)?.life_time_left())
}

/// `DataConversions.random(low, high)` (DataConversions.java:493-495) on the drop's stream.
fn random(cx: &Cx, rng: StreamId, low: i32, high: i32) -> Result<i32> {
    Ok(low + engine(cx, |w| w.streams.next_int_below(rng, high - low + 1))?)
}

/// `isEntranaBlocked` (HolidayDropEvent.java:33-46): on Entrana, with custom sprites, no Halloween cracker and no
/// present.
fn entrana_blocked(cx: &Cx, x: i32, y: i32, item: i32) -> bool {
    if !(x > 394 && x < 443 && y > 524 && y < 575) {
        return false;
    }
    // ItemId.HALLOWEEN_CRACKER, ItemId.PRESENT.
    world(cx, |w| w.config.custom.want_custom_sprites) && (item == 1330 || item == 980)
}

impl Action for Drop {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.event.custom.HolidayDropEvent"
    }

    fn rng_name(&self) -> &'static str {
        "HolidayDropEvent"
    }

    /// HolidayDropEvent.java:48-79. Each grid point draws its item, walkable or not, then the step to the next; each
    /// row draws the step to the next row. Admins are told the count.
    fn action(&self, cx: &Cx) -> Result<()> {
        let w = crate::eng::api::model::world::world::handle();
        let rng = world(cx, |w| w.streams.stream(fastrsc_server::rng::purpose::HOLIDAY_DROP, 0));
        let mut total = 0;
        let mut y = 96;
        while y < 912 {
            let mut x = 1;
            while x < 770 {
                let traversal = w.get_tile(cx, x, y)?.ok_or_else(Fault::null)?.traversal_mask(cx)?;
                let item = self.items.get(random(cx, rng, 0, self.items.size() - 1)?)?;
                if traversal == 0 && !entrana_blocked(cx, x, y, item) {
                    w.register_item(cx, GroundItem::new(cx, w, item, x, y, 1, None)?)?;
                    total += 1;
                }
                x += random(cx, rng, 14, 28)?;
            }
            y += random(cx, rng, 2, 5)?;
        }
        let prefix = jstr(&w.get_server(cx)?.get_config(cx)?.message_prefix(cx)?);
        let joined = self.items.to_vec().iter().map(i32::to_string).collect::<Vec<_>>().join(", ");
        for p in w.get_players(cx)?.to_vec() {
            if !p.is_admin(cx)? {
                continue;
            }
            p.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("{prefix}Dropped {total} of item IDs: {joined}")),
            )?;
        }
        Ok(())
    }
}
