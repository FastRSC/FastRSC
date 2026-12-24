//! The sleep word a moderator queued for a player and who queued it (`Player.queuedSleepword`,
//! `queuedSleepwordSender`, Player.java:378-411): the facade player's fields, which the engine's sleep reads as the
//! player's queue.

use crate::api::model::entity::player::player::Player;
use crate::api::util::rsc::message_type::MessageType;
use crate::api::util::rsc::prerendered_sleepword::PrerenderedSleepword;
use crate::cx::Cx;
use crate::eng::api::util::rsc::prerendered_sleepword;
use crate::eng::{handles, world};
use crate::fault::Result;
use fastrsc_server::fault::Fault;
use fastrsc_server::model::{GameWorld, PlayerId};
use fastrsc_server::player::captcha::{Prerendered, Queue};
use std::cell::RefCell;
use std::rc::Rc;

/// One player's fields.
#[derive(Default)]
pub(crate) struct Queued {
    word: RefCell<Option<(PrerenderedSleepword, Rc<Prerendered>)>>,
    sender: RefCell<Option<Player>>,
}

impl Queued {
    /// `queuedSleepwordSender.message(line)` of `kind`, whatever it throws dropped (Player.java:393-411): a sender
    /// that is null, or whose object is gone, is told nothing.
    fn tell(&self, world: &mut GameWorld, kind: MessageType, line: &str) -> std::result::Result<(), Fault> {
        let sender = *self.sender.borrow();
        if let Some(p) = sender.and_then(|s| handles::player_id(s).ok())
            && world.has_player(p)
        {
            let _ = crate::eng::api::model::entity::player::player::server_message(world, p, kind, line);
        }
        Ok(())
    }
}

impl Queue for Queued {
    fn queued(&self) -> Option<Rc<Prerendered>> {
        self.word.borrow().as_ref().map(|(_, w)| w.clone())
    }

    fn clear_queued(&self) {
        *self.word.borrow_mut() = None;
    }

    fn tell_queuer(&self, world: &mut GameWorld, line: &str) -> std::result::Result<(), Fault> {
        self.tell(world, MessageType::GAME, line)
    }

    fn tell_queuer_quest(&self, world: &mut GameWorld, line: &str) -> std::result::Result<(), Fault> {
        self.tell(world, MessageType::QUEST, line)
    }
}

/// The player's fields, made on first use and handed to the world's sleep as its queue.
fn of(cx: &Cx, this: Player) -> Result<Rc<Queued>> {
    let p: PlayerId = handles::player_id(this)?;
    if let Some(q) = cx.content().sleepwords.borrow().get(&p) {
        return Ok(q.clone());
    }
    let q = Rc::new(Queued::default());
    cx.content().sleepwords.borrow_mut().insert(p, q.clone());
    let queue: Rc<dyn Queue> = q.clone();
    world(cx, |w| {
        if let Some(sleep) = &w.sleep {
            sleep.set_queue(p, Some(queue));
        }
    });
    Ok(q)
}

pub(crate) fn word(cx: &Cx, this: Player) -> Result<Option<PrerenderedSleepword>> {
    Ok(of(cx, this)?.word.borrow().as_ref().map(|(h, _)| *h))
}

pub(crate) fn set_word(cx: &Cx, this: Player, value: Option<PrerenderedSleepword>) -> Result<()> {
    let value = match value {
        Some(h) => Some((h, prerendered_sleepword::word(cx, h)?)),
        None => None,
    };
    *of(cx, this)?.word.borrow_mut() = value;
    Ok(())
}

pub(crate) fn sender(cx: &Cx, this: Player) -> Result<Option<Player>> {
    Ok(*of(cx, this)?.sender.borrow())
}

pub(crate) fn set_sender(cx: &Cx, this: Player, value: Option<Player>) -> Result<()> {
    *of(cx, this)?.sender.borrow_mut() = value;
    Ok(())
}
