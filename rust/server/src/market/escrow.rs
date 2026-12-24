//! `fastrsc.server.market.Escrow`: a player's auction house operation from its request to its settled answer
//! (docs/auction-house.md §2), and what the player paid into it, held aside: out of every container, written by no
//! save. While a player has one its saves wait (`Logins`), and its other auction operations, and those of the
//! players whose saves go with its, queue behind it.

use super::auction_rows::Slot;
use super::auction_store::{Claim, Op};
use super::listing::Listing;
use crate::model::PlayerId;
use crate::persist::Handover;
use crate::persist::completion::Completion;
use std::collections::VecDeque;

/// A task as a packet or a plugin queued it (Market.java:46-73); `again` when the store refused it as decided on
/// rows another world has since changed.
#[derive(Clone, Debug)]
pub(super) enum Task {
    Buy { auction: i32, amount: i32, again: bool },
    Cancel { auction: i32, again: bool },
    New { listing: Listing },
    Notice,
    Collect { again: bool },
    ModeratorDelete { auction: i32 },
}

/// What an operation's answer goes on with: `Escrow.landed`, `refused`, `failed` and `hold`, by the task that
/// asked.
#[derive(Clone, Debug)]
pub(super) enum Deal {
    Buy {
        auction: i32,
        asked: i32,
        again: bool,
        item: Listing,
        n: i32,
        price: i32,
        to_inventory: bool,
        noted: bool,
        name: String,
        paid: bool,
    },
    Cancel {
        auction: i32,
        again: bool,
        item: i32,
        amount: i32,
        to_inventory: bool,
        noted: bool,
    },
    Sell {
        listing: Listing,
        name: String,
    },
    Collect {
        again: bool,
        claimed: Vec<Claim>,
        text: String,
    },
    Return,
}

/// What waits for an operation to be settled (`Escrow.waiting`).
#[derive(Clone, Debug)]
pub(super) enum Waiter {
    /// A task of the player's, to run or wait again.
    Then(PlayerId, Task),
    /// The player's operation, to be asked.
    Ask(PlayerId, u64),
    /// Items the player is owed, into claims.
    ToClaim(PlayerId, Vec<Slot>),
}

pub struct Escrow {
    pub op: Op,
    /// Whose it is, from its start.
    pub(super) player: Option<PlayerId>,
    pub(super) deal: Deal,
    /// What waits for it to be settled, in order.
    pub(super) waiting: VecDeque<Waiter>,
    /// Whether the store has been asked: it may wait for another's operation to settle first.
    pub asked: bool,
    /// Each of its rows' writes, in the order of `with`.
    pub(super) written: Vec<Completion<()>>,
    /// The player's containers as the operation's transaction writes them; none for the player's as they stand
    /// when asked.
    pub inventory: Option<Vec<Slot>>,
    pub bank: Option<Vec<Slot>>,
    /// The operation's own hand-overs, on its player's row: never given back, as they happen only if it lands.
    pub own: Vec<Handover>,
    /// The players whose rows it wrote, its own first, and the hand-overs each carried, taken from it.
    pub with: Vec<PlayerId>,
    pub rides: Vec<Vec<Handover>>,
    /// What the player paid, out of its inventory, and the slot each was taken from.
    pub held: Vec<Slot>,
    pub slots: Vec<i32>,
    /// Its number in the audit log, as a joint save's cluster's.
    pub cluster: i64,
    /// A return to claims: on a failure its items stay held and it is asked again, never given back.
    pub retries: bool,
    /// A return the store failed, held until it is asked again at `settle_at`.
    pub retry: bool,
    /// The answer was lost: whether it landed is asked of the store until it says.
    pub unknown: bool,
    pub settling: bool,
    pub settle_at: i64,
    /// Settled: its answer applied.
    pub done: bool,
}

impl Escrow {
    pub(super) fn new(op: Op, inventory: Option<Vec<Slot>>, bank: Option<Vec<Slot>>, deal: Deal) -> Escrow {
        Escrow {
            op,
            player: None,
            deal,
            waiting: VecDeque::new(),
            asked: false,
            written: Vec::new(),
            inventory,
            bank,
            own: Vec::new(),
            with: Vec::new(),
            rides: Vec::new(),
            held: Vec::new(),
            slots: Vec::new(),
            cluster: 0,
            retries: false,
            retry: false,
            unknown: false,
            settling: false,
            settle_at: 0,
            done: false,
        }
    }
}
