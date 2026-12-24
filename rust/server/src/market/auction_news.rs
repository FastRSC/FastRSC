//! `fastrsc.server.market.AuctionNews`: what a realm's worlds tell each other of its auction house, at their tick
//! boundaries (docs/auction-house.md §3).

use super::auction_store::{Auction, Claim};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuctionNews {
    /// The rows an operation wrote, as committed: to every world of the realm, its own among them.
    Rows { realm: String, auctions: Vec<Auction>, claims: Vec<Claim> },
    /// A sale's lines for its seller (BuyMarketItemTask.java:89-91), to every other world: the seller's, if
    /// online, shows them.
    Sold { realm: String, seller: i32, lines: Vec<String> },
}
