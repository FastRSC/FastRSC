//! `fastrsc.server.market.AuctionStore`: where a realm's auction house persists, the `auctions` and
//! `expired_auctions` tables every world of the realm shares (docs/auction-house.md). Each operation that moves
//! items is one transaction of the rows it changes and its player's character, decided on the rows as read under
//! their locks.

use crate::persist::character_store::ToSave;
use crate::persist::completion::Completion;
use crate::persist::errors::StoreError;

/// An `auctions` row, with the count of its changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Auction {
    pub id: i32,
    pub item_id: i32,
    pub amount: i32,
    pub amount_left: i32,
    pub price: i32,
    pub seller: i32,
    pub seller_name: String,
    pub buyers: String,
    pub sold_out: bool,
    pub cancelled: bool,
    pub time: i64,
    pub version: i32,
}

/// An `expired_auctions` row: something the auctioneer holds for a player to collect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub id: i32,
    pub player_id: i32,
    pub item_id: i32,
    pub amount: i32,
    pub time: i64,
    pub claim_time: i64,
    pub claimed: bool,
    pub explanation: String,
    pub version: i32,
}

/// Both tables of the realm, each in id order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    pub auctions: Vec<Auction>,
    pub claims: Vec<Claim>,
}

/// An operation, decided by the store on the rows it reads under their locks. `key` is the asking world's and names
/// the operation to [`AuctionStore::auction_landed`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// `amount` of the listing for `price` coins, its [`share`], as the buyer's world decided on its rows; the
    /// seller's claim of the coins and the listing's `buyers` entry (BuyMarketItemTask.java:95-101) name
    /// `item_name` and the buyer.
    Buy {
        key: i64,
        auction: i32,
        buyer: i32,
        buyer_name: String,
        amount: i32,
        price: i32,
        now_sec: i64,
        item_name: String,
    },
    /// A new listing under the realm's next id.
    Sell { key: i64, item_id: i32, amount: i32, price: i32, seller: i32, seller_name: String, time: i64 },
    /// The listing cancelled with `amount_left` left, as the canceller's world read it.
    Cancel { key: i64, auction: i32, amount_left: i32 },
    /// The player's claims marked claimed at `claim_time` (wall ms, PlayerCollectItemsTask.java:49).
    Collect { key: i64, player: i32, claims: Vec<i32>, claim_time: i64 },
    /// The listing sold out with a claim of what is left for its seller: a moderator's removal, or its expiry. A
    /// website's staff request names the listing's `version` as its page read it (-1 for any) and its
    /// `staff_request`, which the removal's transaction marks made, and refuses when it is no longer open (none
    /// for none).
    Remove { key: i64, auction: i32, explanation: String, now_sec: i64, version: i32, staff_request: Option<String> },
    /// Claims for the player of what it was owed and has no room for, an item id and an amount each.
    Return { key: i64, player: i32, item_ids: Vec<i32>, amounts: Vec<i32>, now_sec: i64, explanation: String },
}

impl Op {
    pub fn key(&self) -> i64 {
        match self {
            Op::Buy { key, .. }
            | Op::Sell { key, .. }
            | Op::Cancel { key, .. }
            | Op::Collect { key, .. }
            | Op::Remove { key, .. }
            | Op::Return { key, .. } => *key,
        }
    }
}

/// The most characters a listing's `buyers` keeps.
pub const BUYERS_KEPT: usize = 2000;

/// `buyers` with the purchase's entry appended, its oldest entries dropped past [`BUYERS_KEPT`] characters,
/// a deliberate deviation (design §2, D-auction-bounds).
pub fn append_buyer(buyers: &str, entry: &str) -> String {
    let all: Vec<u16> =
        if buyers.is_empty() { entry.to_string() } else { format!("{buyers}, \n{entry}") }.encode_utf16().collect();
    if all.len() <= BUYERS_KEPT {
        return String::from_utf16_lossy(&all);
    }
    let separator: Vec<u16> = ", \n".encode_utf16().collect();
    let from = all.len() - BUYERS_KEPT;
    match (from..all.len().saturating_sub(2)).find(|&i| all[i..i + 3] == separator[..]) {
        Some(cut) => String::from_utf16_lossy(&all[cut + 3..]),
        None => entry.to_string(),
    }
}

/// What `amount` of a listing of `amount_left` at `price` costs: its share of the price, rounded up, which the
/// listing's price then loses. A whole listing costs its price, and parts bought in any order add up to it,
/// a deliberate deviation (design §2, D-auction-price-share).
pub fn share(price: i32, amount: i32, amount_left: i32) -> Result<i32, crate::fault::Fault> {
    if amount_left == 0 {
        return Err(crate::fault::Fault::new(
            crate::fault::Kind::Runtime,
            "java.lang.ArithmeticException",
            Some("/ by zero".to_string()),
        ));
    }
    let total = i64::from(price) * i64::from(amount) + i64::from(amount_left) - 1;
    Ok(total.wrapping_div(i64::from(amount_left)) as i32)
}

/// The rows an operation wrote, as committed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub auctions: Vec<Auction>,
    pub claims: Vec<Claim>,
}

/// Why the rows as read refused an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The listing is gone or sold out.
    Gone,
    /// The buyer is the seller.
    Own,
    /// The listing or the claims are not as the asking world read them.
    Changed,
}

impl Why {
    /// The Java constant's name.
    pub fn name(self) -> &'static str {
        match self {
            Why::Gone => "GONE",
            Why::Own => "OWN",
            Why::Changed => "CHANGED",
        }
    }
}

/// How an operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// `AuctionStore.Refused`: the rows as read refused it, written nothing; why, and those rows, for the asking
    /// world to decide on again.
    Refused { why: Why, rows: Answer },
    /// Any other failure of the store's.
    Store(StoreError),
}

impl From<StoreError> for Failed {
    fn from(e: StoreError) -> Failed {
        Failed::Store(e)
    }
}

/// What [`AuctionStore::auction`] was asked: the operation's answer, and each row's write in the order given. A row
/// whose player's session was lost, the operation's own player's apart, is left out of a transaction that lands:
/// its write fails with `SessionLost` before the answer completes.
pub struct Submitted {
    pub answer: Completion<Result<Answer, Failed>>,
    pub rows: Vec<Completion<()>>,
}

pub trait AuctionStore: Send + Sync {
    /// Both tables of the realm, each in id order.
    fn load_auctions(&self) -> Completion<Tables>;

    /// `op` with `rows` in one transaction, after each character's earlier writes: the first its player as it
    /// stands after the operation, the rest the players its saves go with (its joint's other members,
    /// docs/item-integrity.md §14), each with the hand-overs it carries; none for an operation that moves nothing
    /// of a character's. Fails with [`Failed::Refused`], written nothing; with `SessionLost` for the player,
    /// written nothing of it; otherwise it may or may not have landed ([`AuctionStore::auction_landed`]). A store
    /// that could not be asked answers so (`Err`), having taken nothing.
    fn auction(&self, op: Op, rows: Vec<ToSave>) -> Result<Submitted, StoreError>;

    /// Whether the operation `key`, the last asked for the character and answered with the database out of reach,
    /// landed: told from the mark its transaction writes, read under the character's row lock, as an unanswered
    /// save is told from what is stored under it (docs/item-integrity.md §12). Fails while the database is still
    /// out of reach.
    fn auction_landed(&self, character_id: i64, key: i64) -> Completion<bool>;

    /// The website's staff request `request` answered refused with `line`, while it is still open.
    fn staff_refused(&self, _request: &str, _line: &str) -> Completion<()> {
        Completion::failed(StoreError::Unreachable("this store takes no staff requests".to_string()))
    }
}
