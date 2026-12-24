//! A player's side of a duel.

use super::item::ItemRef;
use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};

/// `ItemContainer`'s size for a stake (Duel.java:31).
pub const OFFER_SLOTS: usize = 12;
pub const NO_RETREAT: usize = 0;
pub const NO_MAGIC: usize = 1;
pub const NO_PRAYER: usize = 2;
pub const NO_WEAPONS: usize = 3;

/// A player's side of a duel, upstream's `Duel` (model/entity/player/Duel.java): the recipient, which this side
/// holds ([`crate::model::arena`]), the four options (no retreat, no magic, no prayer, no weapons), the two accept
/// flags, whether the screens or the fight are on, and the stake, a twelve-slot container.
#[derive(Debug, Default)]
pub struct Duel {
    pub recipient: Option<PlayerId>,
    pub options: [bool; 4],
    pub accepted: bool,
    pub confirm_accepted: bool,
    /// `isDuelActive`: the screens are open, or the fight is on.
    pub active: bool,
    pub offer: Vec<ItemRef>,
}

impl Duel {
    pub fn new() -> Duel {
        Duel { offer: Vec::with_capacity(OFFER_SLOTS), ..Duel::default() }
    }

    pub fn clear_options(&mut self) {
        self.options = [false; 4];
    }

    /// `isDueling` (Duel.java:212-214): active, and both sides past the confirm screen; `recipient` is the
    /// recipient's own side, none for no recipient.
    pub fn dueling(&self, recipient: Option<&Duel>) -> bool {
        self.active && self.confirm_accepted && recipient.is_some_and(|r| r.confirm_accepted)
    }

    /// `ItemContainer.countId`: every staked stack of the id, noted or not (ItemContainer.java:66-84).
    pub fn count_offered(&self, id: i32) -> i32 {
        super::trade::count_id(&self.offer, id)
    }
}

impl GameWorld {
    /// `p`'s duel recipient set, the hold moved with it.
    pub fn set_duel_recipient(&mut self, p: PlayerId, recipient: Option<PlayerId>) {
        if let Some(r) = recipient {
            self.hold_player(r);
        }
        if let Some(old) = std::mem::replace(&mut self.player_mut(p).duel.recipient, recipient) {
            self.release_player(old);
        }
    }

    /// `Duel.resetAll` (Duel.java:127-148): the other side reset too while it still points back; the close sent
    /// when the duel was active; the flags, the stake and the options cleared.
    pub fn duel_reset_all(&mut self, p: PlayerId) -> Result<(), Fault> {
        let mut result = Ok(());
        if let Some(other) = self.player(p).duel.recipient {
            self.set_duel_recipient(p, None);
            if self.player(other).duel.recipient == Some(p) {
                result = self.duel_reset_all(other);
            }
        }
        if self.player(p).duel.active {
            result = result.and(self.player_mut(p).send(&crate::protocol::outbound::DuelClose {}.into()));
        }
        let d = &mut self.player_mut(p).duel;
        d.active = false;
        d.accepted = false;
        d.confirm_accepted = false;
        d.offer.clear();
        d.clear_options();
        result
    }
}
