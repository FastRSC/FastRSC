//! `fastrsc.server.market.AuctionTables`: the realm's auction tables as this world knows them, on its game thread,
//! answering the queries upstream sends to the database (MySqlQueries.java:199-213, GameDatabase.java:640-750) at
//! once. Rows come from the boot's load, from this world's answers and from the other worlds' over the bus; each
//! replaces the row of its id only when its version is later, so rows arriving in any order leave the latest. Rows
//! keep their id order, the order SQLite's table scan returns them in, as no query sorts.

use super::auction_store::{Answer, Auction, Claim, Tables};
use super::listing::Listing;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct AuctionTables {
    auctions: BTreeMap<i32, Auction>,
    claims: BTreeMap<i32, Claim>,
    /// The rows not sold out.
    active: i32,
}

impl AuctionTables {
    pub fn new(loaded: Tables) -> AuctionTables {
        let mut t = AuctionTables::default();
        for a in loaded.auctions {
            t.apply_auction(a);
        }
        for c in loaded.claims {
            t.apply_claim(c);
        }
        t
    }

    /// The row, unless this world holds a later one of its id; whether it was taken.
    pub fn apply_auction(&mut self, a: Auction) -> bool {
        let held = self.auctions.get(&a.id);
        if held.is_some_and(|h| h.version >= a.version) {
            return false;
        }
        self.active += i32::from(!a.sold_out) - i32::from(held.is_some_and(|h| !h.sold_out));
        self.auctions.insert(a.id, a);
        true
    }

    pub fn apply_claim(&mut self, c: Claim) -> bool {
        if self.claims.get(&c.id).is_some_and(|h| h.version >= c.version) {
            return false;
        }
        self.claims.insert(c.id, c);
        true
    }

    /// The rows taken of `rows`, in their order.
    pub fn apply(&mut self, rows: Answer) -> Vec<Auction> {
        let mut taken = Vec::new();
        for a in rows.auctions {
            if self.apply_auction(a.clone()) {
                taken.push(a);
            }
        }
        for c in rows.claims {
            self.apply_claim(c);
        }
        taken
    }

    /// `auctionCount`: the rows not sold out.
    pub fn auction_count(&self) -> i32 {
        self.active
    }

    /// The seller's rows of the item id not sold out; of any item for -1.
    pub fn listed_by(&self, seller: i32, item_id: i32) -> i32 {
        self.auctions
            .values()
            .filter(|a| !a.sold_out && a.seller == seller && (item_id < 0 || a.item_id == item_id))
            .count() as i32
    }

    /// `getAuctionItems`: a fresh listing per row not sold out.
    pub fn auction_items(&self) -> Vec<Listing> {
        self.auctions.values().filter(|a| !a.sold_out).map(listing).collect()
    }

    /// `getAuctionItem`: a fresh listing of the row with that id, if it is not sold out; else none.
    pub fn auction_item(&self, id: i32) -> Option<Listing> {
        self.auctions.get(&id).filter(|a| !a.sold_out).map(listing)
    }

    /// `getCollectibleItems`: the player's unclaimed claims.
    pub fn collectible_items(&self, player_id: i32) -> Vec<Claim> {
        self.claims.values().filter(|c| c.player_id == player_id && !c.claimed).cloned().collect()
    }
}

pub fn listing(a: &Auction) -> Listing {
    Listing {
        auction_id: a.id,
        catalog_id: a.item_id,
        amount: a.amount,
        amount_left: a.amount_left,
        price: a.price,
        seller: a.seller,
        seller_name: a.seller_name.clone(),
        buyers: a.buyers.clone(),
        time: a.time,
    }
}
