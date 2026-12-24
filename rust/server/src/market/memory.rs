//! A realm's auction house in memory, for a world with no database and for tests: each operation decided as the
//! deployment's store decides it on the rows it locks (`AuctionOps`), with no character rows written.

use super::auction_store::{
    Answer, Auction, AuctionStore, Claim, Failed, Op, Submitted, Tables, Why, append_buyer, share,
};
use crate::persist::character_store::ToSave;
use crate::persist::completion::Completion;
use crate::persist::errors::StoreError;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
struct Book {
    auctions: BTreeMap<i32, Auction>,
    claims: BTreeMap<i32, Claim>,
    next_auction: i32,
    next_claim: i32,
    /// The last operation of each character's that landed.
    marks: BTreeMap<i64, i64>,
}

#[derive(Default)]
pub struct MemoryAuctions {
    book: Mutex<Book>,
}

impl MemoryAuctions {
    /// A house holding `tables`; its next ids are one past the largest it holds.
    pub fn new(tables: Tables) -> MemoryAuctions {
        let mut book = Book::default();
        for a in tables.auctions {
            book.auctions.insert(a.id, a);
        }
        for c in tables.claims {
            book.claims.insert(c.id, c);
        }
        MemoryAuctions { book: Mutex::new(book) }
    }

    /// A listing's row as another world of the realm committed it.
    pub fn put_auction(&self, a: Auction) {
        self.book().auctions.insert(a.id, a);
    }

    /// A claim's row as another world of the realm committed it.
    pub fn put_claim(&self, c: Claim) {
        self.book().claims.insert(c.id, c);
    }

    fn book(&self) -> std::sync::MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn answer(a: Option<&Auction>) -> Answer {
    Answer { auctions: a.cloned().into_iter().collect(), claims: Vec::new() }
}

fn refused(why: Why, a: Option<&Auction>) -> Failed {
    Failed::Refused { why, rows: answer(a) }
}

impl Book {
    /// `addExpiredAuction` (GameDatabase.java:640-656): the explanation without apostrophes, under the realm's
    /// next id.
    fn claim(&mut self, player: i32, item_id: i32, amount: i32, now_sec: i64, explanation: &str) -> Claim {
        if self.next_claim == 0 {
            self.next_claim = self.claims.keys().next_back().copied().unwrap_or(0) + 1;
        }
        let k = Claim {
            id: self.next_claim,
            player_id: player,
            item_id,
            amount,
            time: now_sec,
            claim_time: 0,
            claimed: false,
            explanation: explanation.replace('\'', ""),
            version: 1,
        };
        self.next_claim += 1;
        self.claims.insert(k.id, k.clone());
        k
    }

    fn apply(&mut self, op: &Op) -> Result<Answer, Failed> {
        match op {
            Op::Buy { auction, buyer, buyer_name, amount, price, now_sec, item_name, .. } => {
                let a = self.auctions.get(auction).cloned();
                let Some(a) = a.filter(|a| !a.sold_out && a.amount_left > 0) else {
                    return Err(refused(Why::Gone, self.auctions.get(auction)));
                };
                if a.seller == *buyer {
                    return Err(refused(Why::Own, Some(&a)));
                }
                if *amount <= 0
                    || *amount > a.amount_left
                    || share(a.price, *amount, a.amount_left).ok() != Some(*price)
                {
                    return Err(refused(Why::Changed, Some(&a)));
                }
                let left = a.amount_left - amount;
                let entry = format!("[{now_sec}: {buyer_name}: x{amount}]");
                let sold = Auction {
                    amount_left: left,
                    price: a.price - price,
                    buyers: append_buyer(&a.buyers, &entry),
                    sold_out: left == 0,
                    version: a.version + 1,
                    ..a.clone()
                };
                self.auctions.insert(sold.id, sold.clone());
                let coins = self.claim(
                    a.seller,
                    10,
                    *price,
                    *now_sec,
                    &format!("Sold {item_name}({}) x{amount} for {price}gp", a.item_id),
                );
                Ok(Answer { auctions: vec![sold], claims: vec![coins] })
            }
            Op::Sell { item_id, amount, price, seller, seller_name, time, .. } => {
                if self.next_auction == 0 {
                    self.next_auction = self.auctions.keys().next_back().copied().unwrap_or(0) + 1;
                }
                let a = Auction {
                    id: self.next_auction,
                    item_id: *item_id,
                    amount: *amount,
                    amount_left: *amount,
                    price: *price,
                    seller: *seller,
                    seller_name: seller_name.clone(),
                    buyers: String::new(),
                    sold_out: false,
                    cancelled: false,
                    time: *time,
                    version: 1,
                };
                self.next_auction += 1;
                self.auctions.insert(a.id, a.clone());
                Ok(Answer { auctions: vec![a], claims: Vec::new() })
            }
            Op::Cancel { auction, amount_left, .. } => {
                let Some(a) = self.auctions.get(auction).filter(|a| !a.sold_out).cloned() else {
                    return Err(refused(Why::Gone, self.auctions.get(auction)));
                };
                if a.amount_left != *amount_left {
                    return Err(refused(Why::Changed, Some(&a)));
                }
                let cancelled = Auction { sold_out: true, cancelled: true, version: a.version + 1, ..a };
                self.auctions.insert(cancelled.id, cancelled.clone());
                Ok(Answer { auctions: vec![cancelled], claims: Vec::new() })
            }
            Op::Collect { player, claims, claim_time, .. } => {
                let mut wanted: Vec<i32> = claims.clone();
                wanted.sort_unstable();
                wanted.dedup();
                let found: Vec<Claim> = wanted.iter().filter_map(|id| self.claims.get(id).cloned()).collect();
                let all = found.len() == claims.len() && found.iter().all(|x| x.player_id == *player && !x.claimed);
                if !all {
                    return Err(Failed::Refused {
                        why: Why::Changed,
                        rows: Answer { auctions: Vec::new(), claims: found },
                    });
                }
                let mut out = Vec::new();
                for x in found {
                    let done = Claim { claim_time: *claim_time, claimed: true, version: x.version + 1, ..x };
                    self.claims.insert(done.id, done.clone());
                    out.push(done);
                }
                Ok(Answer { auctions: Vec::new(), claims: out })
            }
            Op::Remove { auction, explanation, now_sec, version, staff_request, .. } => {
                let Some(a) = self.auctions.get(auction).filter(|a| !a.sold_out).cloned() else {
                    return Err(refused(Why::Gone, self.auctions.get(auction)));
                };
                if *version >= 0 && a.version != *version {
                    return Err(refused(Why::Changed, Some(&a)));
                }
                // This house keeps no staff requests: one is no longer open.
                if staff_request.is_some() {
                    return Err(refused(Why::Gone, Some(&a)));
                }
                let gone = Auction { sold_out: true, version: a.version + 1, ..a.clone() };
                self.auctions.insert(gone.id, gone.clone());
                let back = self.claim(a.seller, a.item_id, a.amount_left, *now_sec, explanation);
                Ok(Answer { auctions: vec![gone], claims: vec![back] })
            }
            Op::Return { player, item_ids, amounts, now_sec, explanation, .. } => {
                let mut out = Vec::new();
                for (id, amount) in item_ids.iter().zip(amounts) {
                    out.push(self.claim(*player, *id, *amount, *now_sec, explanation));
                }
                Ok(Answer { auctions: Vec::new(), claims: out })
            }
        }
    }
}

impl AuctionStore for MemoryAuctions {
    fn load_auctions(&self) -> Completion<Tables> {
        let book = self.book();
        Completion::done(Tables {
            auctions: book.auctions.values().cloned().collect(),
            claims: book.claims.values().cloned().collect(),
        })
    }

    fn auction(&self, op: Op, rows: Vec<ToSave>) -> Result<Submitted, StoreError> {
        let mut book = self.book();
        let done = book.apply(&op);
        if done.is_ok()
            && let Some(first) = rows.first()
        {
            book.marks.insert(first.row.id, op.key());
        }
        Ok(Submitted { answer: Completion::done(done), rows: rows.iter().map(|_| Completion::done(())).collect() })
    }

    fn auction_landed(&self, character_id: i64, key: i64) -> Completion<bool> {
        Completion::done(self.book().marks.get(&character_id) == Some(&key))
    }
}
