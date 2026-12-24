//! A player's side of a trade.

use super::item::ItemRef;
use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};

/// `ItemContainer`'s size for an offer (Trade.java:22).
pub const OFFER_SLOTS: usize = 12;

/// A player's side of a trade, upstream's `Trade` (model/entity/player/Trade.java): the recipient, which this side
/// holds ([`crate::model::arena`]), the two accept flags, whether the screen is open, and the offer, a twelve-slot
/// container.
#[derive(Debug, Default)]
pub struct Trade {
    pub recipient: Option<PlayerId>,
    pub accepted: bool,
    pub confirm_accepted: bool,
    pub active: bool,
    pub offer: Vec<ItemRef>,
}

impl Trade {
    pub fn new() -> Trade {
        Trade { offer: Vec::with_capacity(OFFER_SLOTS), ..Trade::default() }
    }

    /// `ItemContainer.countId`: every offered stack of the id, noted or not (ItemContainer.java:66-84).
    pub fn count_offered(&self, id: i32) -> i32 {
        count_id(&self.offer, id)
    }
}

/// `ItemContainer.countId` (ItemContainer.java:66-84): the amounts summed, stopping at `Integer.MAX_VALUE`.
pub(super) fn count_id(items: &[ItemRef], id: i32) -> i32 {
    let mut count: i64 = 0;
    for i in items {
        if i.id() == id {
            count += i64::from(i.amount());
            if count > i64::from(i32::MAX) {
                return i32::MAX;
            }
        }
    }
    count as i32
}

impl GameWorld {
    /// `p`'s trade recipient set, the hold moved with it.
    pub fn set_trade_recipient(&mut self, p: PlayerId, recipient: Option<PlayerId>) {
        if let Some(r) = recipient {
            self.hold_player(r);
        }
        if let Some(old) = std::mem::replace(&mut self.player_mut(p).trade.recipient, recipient) {
            self.release_player(old);
        }
    }

    /// `Trade.resetAll` (Trade.java:60-80): the other side reset too while it still points back, unless the
    /// recipient is following someone, in which case this side keeps its recipient; the close sent when the screen
    /// was open.
    pub fn trade_reset_all(&mut self, p: PlayerId) -> Result<(), Fault> {
        let mut result = Ok(());
        if let Some(other) = self.player(p).trade.recipient
            && !self.player(other).mob.is_following()
        {
            // The other side is read after this one lets go of it, within the tick.
            self.set_trade_recipient(p, None);
            if self.player(other).trade.recipient == Some(p) {
                result = self.trade_reset_all(other);
            }
        }
        if self.player(p).trade.active {
            result = result.and(self.player_mut(p).send(&crate::protocol::outbound::TradeClose {}.into()));
        }
        let t = &mut self.player_mut(p).trade;
        t.active = false;
        t.accepted = false;
        t.confirm_accepted = false;
        t.offer.clear();
        result
    }
}
