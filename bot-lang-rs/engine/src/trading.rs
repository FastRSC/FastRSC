//! What a seat's client keeps of trades and private messages for its script (`bot.tradeRequests`, `bot.tradeWindow`,
//! `bot.privateMessages`): each
//! request, window and line numbered by its place among those the client was shown, so that a script's handle on one
//! names it. And the trade offer the client sends, made as the lab's client makes it (world/play/encode.ts
//! `tradeOffer`, `removeFrom`).

use crate::hosted::plain;
use crate::link::{Offered, Record, TRADE_REQUEST};
use bot_view::{ITEM_NOTED, Item};

/// The ticks a trade request is kept after it came.
pub const REQUEST_TICKS: u32 = 100;
/// The most trade requests kept: past it the oldest goes.
pub const REQUESTS_KEPT: usize = 16;
/// The most items a trade offer holds (mudclient.java:17875, :17883).
pub const TRADE_MAX: usize = 12;

/// A player's request to trade, the latest of that player's: its number, the player's name, the tick it came on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeRequest {
    pub serial: u32,
    pub name: String,
    pub tick: u32,
}

/// A private message received this tick: its number, its sender, and its text without its colour codes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateLine {
    pub serial: u32,
    pub name: String,
    pub text: String,
}

/// The open trade window as the client shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TradeWindow {
    /// The other player, by server index.
    pub with: u16,
    /// The other player's name, as the confirm screen names it; none on the offer screen.
    pub confirm: Option<String>,
    pub theirs: Vec<Offered>,
    /// The bot's offer as the server last showed it.
    pub ours: Vec<Offered>,
    pub accepted: bool,
    pub they_accepted: bool,
    /// The bot's offer as its client holds it: the server's, then each offer the client sent since.
    pub offer: Vec<Offered>,
}

#[derive(Clone, Debug, Default)]
pub struct Trading {
    /// The requests kept, the oldest first.
    pub requests: Vec<TradeRequest>,
    /// This tick's private messages, in order.
    pub private_now: Vec<PrivateLine>,
    /// The open trade window's number among the windows opened; 0 before the first.
    pub serial: u32,
    pub window: Option<TradeWindow>,
    requests_heard: u32,
    private_heard: u32,
    /// A window opened in the frame being read.
    opening: bool,
}

/// The sender of global chat's lines that come as private messages (the server's `GlobalPrivateMessage`).
const GLOBAL_SENDER: &str = "Global$";

/// No trade and no messages: what a seat that keeps none answers.
pub static NONE: Trading = Trading {
    requests: Vec::new(),
    private_now: Vec::new(),
    serial: 0,
    window: None,
    requests_heard: 0,
    private_heard: 0,
    opening: false,
};

impl Trading {
    /// A frame begins: its private messages are its own.
    pub fn frame(&mut self) {
        self.private_now.clear();
        self.opening = false;
    }

    /// Takes in a record of the frame being read, which its bot reads in tick `now`: a trade request (a message of
    /// its type, from the requester), the trade window's, a private message but global chat's.
    pub fn record(&mut self, r: &Record, now: u32) {
        match r {
            Record::Message { kind, sender, .. } if *kind == TRADE_REQUEST && !sender.is_empty() => {
                self.requested(sender, now)
            }
            Record::TradeOpen(with) => self.open(*with),
            Record::TradeOffers { theirs, mine } => self.offers(theirs, mine),
            Record::TradeAccepted { other, accepted } => self.accepted(*other, *accepted),
            Record::TradeConfirm { with, theirs, mine } => self.confirm(with, theirs, mine),
            Record::TradeClose => self.close(),
            Record::PrivateMessage { from, text, .. } if !from.starts_with(GLOBAL_SENDER) => {
                self.private_message(from, plain(text))
            }
            _ => {}
        }
    }

    /// `name` asked to trade on tick `now`: its earlier request gone, the oldest past `REQUESTS_KEPT` too.
    pub fn requested(&mut self, name: &str, now: u32) {
        self.requests.retain(|r| r.name != name);
        self.requests_heard += 1;
        self.requests.push(TradeRequest { serial: self.requests_heard, name: name.to_owned(), tick: now });
        if self.requests.len() > REQUESTS_KEPT {
            self.requests.remove(0);
        }
    }

    pub fn private_message(&mut self, name: &str, text: String) {
        self.private_heard += 1;
        self.private_now.push(PrivateLine { serial: self.private_heard, name: name.to_owned(), text });
    }

    /// A trade window with player `with` opened.
    pub fn open(&mut self, with: u16) {
        self.window = Some(TradeWindow { with, ..TradeWindow::default() });
        self.opening = true;
    }

    /// The offers the server shows on the offer screen, which clear both sides' accepts.
    pub fn offers(&mut self, theirs: &[Offered], ours: &[Offered]) {
        if let Some(w) = &mut self.window {
            w.theirs = theirs.to_vec();
            w.ours = ours.to_vec();
            w.offer = ours.to_vec();
            (w.accepted, w.they_accepted) = (false, false);
        }
    }

    /// A side's accept as the server shows it: the other's, or the bot's own.
    pub fn accepted(&mut self, other: bool, accepted: bool) {
        if let Some(w) = &mut self.window {
            if other {
                w.they_accepted = accepted;
            } else {
                w.accepted = accepted;
            }
        }
    }

    /// The confirm screen, with the other player's name and both offers as they stand.
    pub fn confirm(&mut self, with: &str, theirs: &[Offered], ours: &[Offered]) {
        if let Some(w) = &mut self.window {
            w.confirm = Some(with.to_owned());
            w.theirs = theirs.to_vec();
            w.ours = ours.to_vec();
            w.offer = ours.to_vec();
            (w.accepted, w.they_accepted) = (false, false);
        }
    }

    pub fn close(&mut self) {
        self.window = None;
    }

    /// The client sent its accept or its confirm, which it shows as the bot's at once (mudclient.java:4176-4178,
    /// :7327-7329).
    pub fn sent_accept(&mut self) {
        if let Some(w) = &mut self.window {
            w.accepted = true;
        }
    }

    /// The client sent its offer, which it holds as its own and shows as neither side's accept
    /// (mudclient.java:17909-17910).
    pub fn sent_offer(&mut self, offer: &[Offered]) {
        if let Some(w) = &mut self.window {
            w.offer = offer.to_vec();
            (w.accepted, w.they_accepted) = (false, false);
        }
    }

    /// The frame's records read, of the tick `now` under way: a window opened in it, and open at its end, clears
    /// every request kept; then the requests past `REQUEST_TICKS` go.
    pub fn framed(&mut self, now: u32) {
        if std::mem::take(&mut self.opening) && self.window.is_some() {
            self.serial += 1;
            self.requests.clear();
        }
        self.requests.retain(|r| now.wrapping_sub(r.tick) < REQUEST_TICKS);
    }
}

/// The offer that sets the window's amount of `item` to `amount`, as the lab's client makes it (client.ts `offerOf`):
/// more offered from its first inventory slot, or less taken off its first place in the offer. None where the offer
/// holds that already, there is none to add, or the client would send nothing.
pub fn offer_of(inv: &[Item], offer: &[Offered], item: u16, amount: u32, stackable: bool) -> Option<Vec<Offered>> {
    let offered: u64 = offer.iter().filter(|o| o.item == item).map(|o| o.amount as u64).sum();
    let amount = amount as u64;
    let mut list = offer.to_vec();
    if amount == offered {
        return None;
    }
    if amount > offered {
        let slot = inv.iter().position(|i| i.id == item)?;
        trade_offer(inv, &mut list, slot, amount - offered, stackable).then_some(list)
    } else {
        let index = list.iter().position(|o| o.item == item)?;
        remove_from(&mut list, index, offered - amount, stackable);
        Some(list)
    }
}

/// getInventoryCount (mudclient.java:11673-11690): a stack's amount, or one for each unstacked item, of `noted` alone.
fn count_of(inv: &[Item], id: u16, noted: bool, stackable: bool) -> u64 {
    inv.iter()
        .filter(|s| s.id == id && (s.bits & ITEM_NOTED != 0) == noted)
        .map(|s| if stackable || s.bits & ITEM_NOTED != 0 { s.amount as u64 } else { 1 })
        .sum()
}

/// tradeOffer (mudclient.java:17829-17911) of `count` from inventory slot `slot`: whether the client sends its offer.
fn trade_offer(inv: &[Item], list: &mut Vec<Offered>, slot: usize, count: u64, stackable: bool) -> bool {
    let item = inv[slot];
    let noted = item.bits & ITEM_NOTED != 0;
    let stacks = stackable || noted;
    let mut offered = 0u64;
    let mut success = false;
    for t in list.iter_mut() {
        if t.item != item.id || t.noted != noted {
            continue;
        }
        if stacks {
            t.amount = (t.amount as u64 + count).min(item.amount as u64) as u32;
            success = true;
        } else {
            offered += 1;
        }
    }
    let available = count_of(inv, item.id, noted, stackable);
    if available <= offered {
        success = true;
    }
    if !success {
        let mut l = 0;
        while l < count && list.len() < TRADE_MAX && available > offered {
            list.push(Offered { item: item.id, amount: 1, noted });
            success = true;
            offered += 1;
            if l == 0 && stacks {
                list.last_mut().expect("pushed").amount = count.min(item.amount as u64) as u32;
                break;
            }
            l += 1;
        }
    }
    success
}

/// tradeRemove (mudclient.java:17918-17968): `count` of the offer's item at `index`.
fn remove_from(list: &mut Vec<Offered>, index: usize, count: u64, stackable: bool) {
    let item = list[index];
    if stackable || item.noted {
        let left = item.amount as i64 - count as i64;
        if left <= 0 {
            list.remove(index);
        } else {
            list[index].amount = left as u32;
        }
    } else {
        let mut removed = 0;
        let mut j = 0;
        while j < list.len() && removed < count {
            if list[j].item == item.item && !list[j].noted {
                list.remove(j);
                removed += 1;
            } else {
                j += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u16, amount: u32, noted: bool) -> Item {
        Item { id, amount, bits: if noted { ITEM_NOTED } else { 0 } }
    }

    fn offered(item: u16, amount: u32) -> Offered {
        Offered { item, amount, noted: false }
    }

    #[test]
    fn an_offer_of_a_stack_is_set_to_the_amount_and_never_past_what_is_held() {
        let inv = [item(10, 500, false)];
        assert_eq!(offer_of(&inv, &[], 10, 200, true), Some(vec![offered(10, 200)]));
        assert_eq!(offer_of(&inv, &[offered(10, 200)], 10, 300, true), Some(vec![offered(10, 300)]));
        assert_eq!(offer_of(&inv, &[offered(10, 200)], 10, 900, true), Some(vec![offered(10, 500)]));
        assert_eq!(offer_of(&inv, &[offered(10, 200)], 10, 50, true), Some(vec![offered(10, 50)]));
        assert_eq!(offer_of(&inv, &[offered(10, 200)], 10, 0, true), Some(vec![]));
        assert_eq!(offer_of(&inv, &[offered(10, 200)], 10, 200, true), None, "the offer holds that already");
        assert_eq!(offer_of(&inv, &[], 11, 1, true), None, "none to add");
    }

    #[test]
    fn an_item_that_does_not_stack_is_offered_one_a_place_up_to_what_is_held_and_twelve_places() {
        let inv: Vec<Item> = (0..14).map(|_| item(1, 1, false)).chain([item(2, 1, false)]).collect();
        let three = offer_of(&inv, &[], 1, 3, false).expect("an offer");
        assert_eq!(three, vec![offered(1, 1); 3]);
        assert_eq!(offer_of(&inv, &three, 1, 1, false), Some(vec![offered(1, 1)]));
        let all = offer_of(&inv, &three, 1, 20, false).expect("an offer");
        assert_eq!(all.len(), TRADE_MAX);
        let mut full = vec![offered(2, 1)];
        full.extend(std::iter::repeat_n(offered(1, 1), 11));
        assert_eq!(offer_of(&inv, &full, 1, 12, false), None, "full: the client sends nothing");
        let few = [item(1, 1, false), item(1, 1, false)];
        assert_eq!(offer_of(&few, &three, 1, 4, false), Some(three.clone()), "fewer held than offered: sent as it is");
    }

    #[test]
    fn a_window_numbers_its_openings_and_clears_the_requests_when_open_at_a_frames_end() {
        let mut t = Trading::default();
        t.frame();
        t.requested("Ann", 5);
        t.requested("Bob", 6);
        t.requested("Ann", 7);
        t.framed(7);
        let names: Vec<_> = t.requests.iter().map(|r| (r.serial, r.name.as_str(), r.tick)).collect();
        assert_eq!(names, [(2, "Bob", 6), (3, "Ann", 7)]);
        t.frame();
        t.framed(106);
        assert_eq!(t.requests.len(), 1, "Bob's is 100 ticks old");
        t.frame();
        t.open(3);
        t.close();
        t.framed(106);
        assert_eq!((t.serial, t.requests.len()), (0, 1), "opened and closed within a frame: never seen open");
        t.frame();
        t.open(3);
        t.framed(106);
        assert_eq!((t.serial, t.requests.len()), (1, 0));
        for i in 0..20 {
            t.requested(&format!("P{i}"), 108);
        }
        assert_eq!(t.requests.len(), REQUESTS_KEPT);
        assert_eq!(t.requests[0].name, "P4");
    }

    #[test]
    fn the_records_are_the_requests_the_window_and_the_private_messages_the_labs_client_keeps() {
        let message = |kind, sender: &str| Record::Message {
            icon: 0,
            kind,
            info: 1,
            text: String::new(),
            sender: sender.into(),
            colour: String::new(),
        };
        let pm = |from: &str, text: &str| Record::PrivateMessage {
            from: from.into(),
            former: from.into(),
            icon: 0,
            text: text.into(),
        };
        let mut t = Trading::default();
        t.frame();
        for r in [message(TRADE_REQUEST, "Ann"), message(0, "Bob"), pm("Bob", "@red@hi there"), pm("Global$Cat", "gl")]
        {
            t.record(&r, 11);
        }
        t.framed(11);
        assert_eq!(t.requests, [TradeRequest { serial: 1, name: "Ann".into(), tick: 11 }]);
        assert_eq!(t.private_now, [PrivateLine { serial: 1, name: "Bob".into(), text: "hi there".into() }]);
        t.frame();
        assert!(t.private_now.is_empty(), "a tick's own");
        for r in [
            Record::TradeOpen(7),
            Record::TradeOffers { theirs: vec![offered(1, 1)], mine: vec![offered(10, 5)] },
            Record::TradeAccepted { other: true, accepted: true },
        ] {
            t.record(&r, 12);
        }
        t.framed(12);
        assert_eq!((t.serial, t.requests.len()), (1, 0));
        let w = t.window.as_ref().expect("open");
        assert_eq!((w.with, w.theirs.len(), w.ours.len(), w.offer.len()), (7, 1, 1, 1));
        assert!(w.they_accepted && !w.accepted);
        t.record(&Record::TradeConfirm { with: "Ann".into(), theirs: vec![], mine: vec![offered(10, 5)] }, 13);
        let w = t.window.as_ref().expect("open");
        assert_eq!(w.confirm.as_deref(), Some("Ann"));
        assert!(!w.they_accepted);
        t.record(&Record::TradeClose, 14);
        assert!(t.window.is_none());
    }

    #[test]
    fn the_accepts_are_the_clients_own_and_an_offer_clears_them() {
        let mut t = Trading::default();
        t.open(4);
        t.accepted(true, true);
        t.sent_accept();
        let w = t.window.as_ref().expect("open");
        assert!(w.accepted && w.they_accepted);
        t.sent_offer(&[offered(10, 1)]);
        let w = t.window.as_ref().expect("open");
        assert!(!w.accepted && !w.they_accepted);
        assert_eq!(w.offer, [offered(10, 1)]);
        assert!(w.ours.is_empty(), "the server has not shown it");
        t.confirm("Ann", &[offered(1, 1)], &[offered(10, 1)]);
        let w = t.window.as_ref().expect("open");
        assert_eq!((w.confirm.as_deref(), w.ours.len(), w.theirs.len()), (Some("Ann"), 1, 1));
    }
}
