//! `UndergroundPassMessages` (event/custom/UndergroundPassMessages.java): once, after the delay, one of Iban's
//! whispers or none. A world event (no owner) that names its player; the draw is on (underground-pass-messages, the
//! player).

use crate::api::constants::quests::UNDERGROUND_PASS;
use crate::api::event::custom::underground_pass_messages::UndergroundPassMessages;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::delayed_event;
use crate::eng::api::event::rsc::game_tick_event::{self as event, ClassRun, Run};
use crate::eng::{engine, handles};
use crate::fault::Result;
use crate::handle::{Handle, HandleType};
use fastrsc_server::model::MobRef;
use std::rc::Rc;

struct Whisper(Player);

impl ClassRun for Whisper {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.event.custom.UndergroundPassMessages"
    }

    /// `run` (UndergroundPassMessages.java:23-40).
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        let player = self.0;
        let hash = player.get_username_hash(cx)?;
        let random = engine(cx, |w| {
            let s = w.streams.stream("underground-pass-messages", hash);
            w.streams.next_int_below(s, 6)
        })?;
        let stage = |cx: &Cx| player.get_quest_stage(cx, UNDERGROUND_PASS);
        if random == 0 {
            player.message(cx, Some("@red@iban will save you....he'll save us all"))?;
        } else if random == 1 {
            player.message(cx, Some("@red@join us...join us...embrace the mysery"))?;
        } else if random == 2 && stage(cx)? >= 4 {
            player.message(cx, Some("@red@I see you adventurer...you can't hide"))?;
        } else if random == 3 && stage(cx)? >= 4 {
            player.message(cx, Some("@red@Come taste the pleasure of evil"))?;
        } else if random == 4 && stage(cx)? >= 4 {
            player.message(cx, Some("@red@Death is only the beginning"))?;
        } else if random == 5 {
            event::stop(cx, this)?;
        }
        event::stop(cx, this)
    }
}

/// `new UndergroundPassMessages(world, player, delay)` (UndergroundPassMessages.java:18-21): a `DelayedEvent` of no
/// owner, its delay in milliseconds.
pub fn underground_pass_messages_new(
    cx: &Cx,
    _world: World,
    player: Player,
    delay: i32,
) -> Result<UndergroundPassMessages> {
    let this: UndergroundPassMessages = delayed_event::new(
        cx,
        None,
        i64::from(delay),
        "Underground Pass Messages",
        crate::api::event::rsc::duplication_strategy::DuplicationStrategy::ALLOW_MULTIPLE,
        Run::Class(Rc::new(Whisper(player))),
    )?;
    event::hold(cx, this.handle(), MobRef::Player(handles::player_id(player)?))?;
    Ok(this)
}
