//! `Detached` (runtime/Detached.java): the script verbs as code off a plugin task calls them, where nothing waits.

use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::{handles, world};
use crate::fault::{Fault, Result, Throwable};
use fastrsc_server::action::actions;
use fastrsc_server::model::MobRef;
use fastrsc_server::model::PlayerId;
use fastrsc_server::model::mob::ChatLine;
use fastrsc_server::model::npc::Interaction;
use fastrsc_server::rng::StreamId;
use std::cell::{Cell, RefCell};

/// The stream a content event's body draws on (`Detached.DRAW`), found at the draw.
#[derive(Clone)]
pub(crate) enum Draw {
    Stream(StreamId),
    /// `streams.stream(purpose, id)` of a purpose made at run time, which the engine's streams do not take.
    Named(String, i64),
}

/// What `Script.actingFor` and `Detached.drawIn` set around a content event's body.
#[derive(Default)]
pub(crate) struct Bound {
    /// `Script.EVENT_FOR`.
    pub(crate) made_for: Cell<Option<PlayerId>>,
    /// `Detached.DRAW`.
    pub(crate) draw: RefCell<Option<Draw>>,
    /// `Detached.PLUGIN`.
    pub(crate) plugin: Cell<Option<StreamId>>,
}

impl Bound {
    /// The three set for a body's run, each put back as it was once the guard goes: as the run returns or unwinds.
    pub(crate) fn bind(&self, made_for: Option<PlayerId>, draw: Draw, plugin: Option<StreamId>) -> impl Drop + '_ {
        struct Unbound<'a> {
            bound: &'a Bound,
            made_for: Option<PlayerId>,
            draw: Option<Draw>,
            plugin: Option<StreamId>,
        }
        impl Drop for Unbound<'_> {
            fn drop(&mut self) {
                self.bound.made_for.set(self.made_for);
                *self.bound.draw.borrow_mut() = self.draw.take();
                self.bound.plugin.set(self.plugin);
            }
        }
        Unbound {
            bound: self,
            made_for: self.made_for.replace(made_for),
            draw: self.draw.replace(Some(draw)),
            plugin: self.plugin.replace(plugin),
        }
    }
}

/// `Script.acting` (Script.java:133-140): the running script's player, else the player the event now running was
/// made for.
pub(crate) fn acting(cx: &Cx) -> Option<PlayerId> {
    cx.context().ok().map(|c| c.owner).or_else(|| cx.content().event.made_for.get())
}

/// `Detached.pluginStream`: the running script's stream, else the one the event now running was made under.
pub(crate) fn plugin_stream(cx: &Cx) -> Option<StreamId> {
    cx.context().ok().map(|c| c.rng).or_else(|| cx.content().event.plugin.get())
}

/// `Detached.drawStream`: the stream of the content event now running.
pub(crate) fn draw_stream(cx: &Cx) -> Result<StreamId> {
    let draw = cx.content().event.draw.borrow().clone();
    match draw {
        Some(Draw::Stream(s)) => Ok(s),
        Some(Draw::Named(purpose, id)) => Err(Fault::not_built(&format!(
            "the stream ({purpose}, {id}), its purpose made at run time (rng/streams.rs)"
        ))),
        None => Err(Fault::from(fastrsc_server::not_built::unreachable(
            "content draws off the plugin task only inside an event a plugin made (rng-streams \u{a7}4)",
        ))),
    }
}

/// Nothing waits off a plugin task.
pub fn delay(_cx: &Cx, _ticks: i32) -> Result<()> {
    Ok(())
}

/// `Detached.noTask`: a verb that needs the script's player has none.
pub fn ifnearvisnpc(_cx: &Cx, _player: Player, _npc_id: i32, _radius: i32) -> Result<Npc> {
    Err(Fault::with(Throwable::NullPointerException, "no plugin task on this thread"))
}

/// The player's line, to themself.
pub fn say(cx: &Cx, player: Player, message: &str) -> Result<()> {
    let p = handles::player_id(player)?;
    world(cx, |w| w.player_mut(p).mob.chat = Some(ChatLine::said(message.to_string(), Some(MobRef::Player(p)))));
    Ok(())
}

/// `Functions.npcsay` with no wait: the NPC talks to a player who is not fighting, and says each line that is not
/// the literal "null" until it is gone.
pub fn npcsay(cx: &Cx, player: Option<Player>, npc: Option<Npc>, messages: &[impl AsRef<str>]) -> Result<()> {
    let player = player.map(handles::player_id).transpose()?;
    let Some(n) = npc.map(handles::npc_id).transpose()? else { return Ok(()) };
    let p = player.ok_or_else(Fault::null)?;
    world(cx, |w| {
        if !w.player(p).mob.in_combat() {
            actions::set_interactions(w, n, p, Interaction::NpcTalkTo);
        }
        for message in messages {
            let message = message.as_ref();
            if !message.eq_ignore_ascii_case("null") {
                if w.npc(n).mob.removed {
                    return;
                }
                w.npc_mut(n).mob.chat = Some(ChatLine::said(message.to_string(), Some(MobRef::Player(p))));
            }
        }
    });
    Ok(())
}

/// `low + nextInt(high - low + 1)` on the stream the event around it draws on (`Detached.drawIn`), which a plugin
/// task has none of.
pub fn random(cx: &Cx, low: i32, high: i32) -> Result<i32> {
    crate::eng::api::util::rsc::data_conversions::random_on(cx, draw_stream(cx)?, low, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a content event's body binds is put back as a panic unwinds out of the body.
    #[test]
    fn a_body_that_panics_leaves_the_binding_as_it_found_it() {
        let mut streams = fastrsc_server::rng::Streams::seeded(1);
        let (outer, inner) = (streams.stream("outer", 1), streams.stream("inner", 1));
        let bound = Bound::default();
        bound.plugin.set(Some(outer));
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _bound = bound.bind(None, Draw::Stream(inner), Some(inner));
            assert_eq!(bound.plugin.get(), Some(inner));
            panic!("a bug in the body");
        }));
        assert!(unwound.is_err());
        assert_eq!(bound.plugin.get(), Some(outer));
        assert!(bound.draw.borrow().is_none());
        assert_eq!(bound.made_for.get(), None);
    }
}
