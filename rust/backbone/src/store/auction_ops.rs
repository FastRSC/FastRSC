//! An auction house operation's rows (`fastrsc.backbone.store.AuctionOps`), in the transaction that writes its
//! character (docs/auction-house.md §2), a deliberate deviation (design §2, D-auction-operations). Each row the
//! operation decides on is read under its lock, and the operation refused when they are not as its world read them.
//! The rows it writes, and a sale's word to its seller, are the bus messages its caller posts in the same
//! transaction to every world of the realm, a deliberate deviation (design §2, D-auction-shared).

use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_server::market::auction_store::{Answer, Auction, Claim, Op, Why, append_buyer, share};
use fastrsc_server::persist::StoreError;
use tokio_postgres::Row;

/// The staff row's action of a listing deleted (`StaffAuctionRows.ACTION`).
pub const ACTION: &str = "auction_delete";

/// `AuctionStore.Refused`: why the rows as read refused the operation, and those rows.
pub struct Refused {
    pub why: Why,
    pub rows: Answer,
}

/// What an operation's statements end with besides its answer: a refusal, which writes nothing, or the database's
/// failure.
pub enum Stopped {
    Refused(Refused),
    Sql(SqlError),
}

impl From<SqlError> for Stopped {
    fn from(e: SqlError) -> Stopped {
        Stopped::Sql(e)
    }
}

impl Stopped {
    /// The failure a transaction ends with, a refusal kept in `refused` for whoever ran it.
    pub fn into_failure(self, refused: &mut Option<Refused>) -> Failure {
        match self {
            Stopped::Sql(e) => Failure::Sql(e),
            Stopped::Refused(r) => {
                let thrown = StoreError::AuctionRefused(r.why.name().to_string());
                *refused = Some(r);
                Failure::Thrown(thrown)
            }
        }
    }
}

fn refuse(why: Why, a: Option<Auction>) -> Stopped {
    Stopped::Refused(Refused { why, rows: answer(a) })
}

fn answer(a: Option<Auction>) -> Answer {
    Answer { auctions: a.into_iter().collect(), claims: Vec::new() }
}

pub struct AuctionOps {
    pub realm: String,
    pub realm_id: i16,
    pub instance: i64,
}

/// A bus message's body that could not be made, as the store's failure.
fn unmade(e: fastrsc_server::fault::Fault) -> Stopped {
    Stopped::Sql(SqlError::new(None, e.to_string()))
}

/// The rows an operation or an import wrote, to every world of the realm, the writer's own among them.
pub fn rows(realm: &str, a: &Answer) -> Result<crate::bus::Message, fastrsc_server::fault::Fault> {
    let body = crate::social::wire::auction(&fastrsc_server::market::auction_news::AuctionNews::Rows {
        realm: realm.to_string(),
        auctions: a.auctions.clone(),
        claims: a.claims.clone(),
    })?;
    Ok(crate::bus::Message::of(crate::bus::ALL_WORLDS, crate::social::wire::AUCTION, body))
}

impl AuctionOps {
    /// `op`, and for `character` (-1 for none) the mark that tells a lost answer's world it landed; what it posts
    /// (AuctionOps.java:40-60) put in `posts`, in order, for the caller to post in the transaction.
    pub fn apply(
        &self,
        c: &mut Conn,
        op: &Op,
        character: i64,
        posts: &mut Vec<crate::bus::Message>,
    ) -> Result<Answer, Stopped> {
        let a = self.applied(c, op, character, posts)?;
        posts.push(rows(&self.realm, &a).map_err(unmade)?);
        Ok(a)
    }

    fn applied(
        &self,
        c: &mut Conn,
        op: &Op,
        character: i64,
        posts: &mut Vec<crate::bus::Message>,
    ) -> Result<Answer, Stopped> {
        if character >= 0 {
            c.update(
                "INSERT INTO auction_marks (character_id, instance, op_key) VALUES (?, ?, ?) ON CONFLICT (character_id) DO UPDATE SET instance = excluded.instance, op_key = excluded.op_key",
                &[P::Long(character), P::Long(self.instance), P::Long(op.key())],
            )?;
        }
        match op {
            Op::Buy { auction, buyer, buyer_name, amount, price, now_sec, item_name, .. } => {
                self.buy(c, *auction, *buyer, buyer_name, *amount, *price, *now_sec, item_name, posts)
            }
            Op::Sell { item_id, amount, price, seller, seller_name, time, .. } => {
                self.sell(c, *item_id, *amount, *price, *seller, seller_name, *time)
            }
            Op::Cancel { auction, amount_left, .. } => self.cancel(c, *auction, *amount_left),
            Op::Collect { player, claims, claim_time, .. } => self.collect(c, *player, claims, *claim_time),
            Op::Remove { auction, explanation, now_sec, version, staff_request, .. } => {
                self.remove(c, *auction, explanation, *now_sec, *version, staff_request.as_deref())
            }
            Op::Return { player, item_ids, amounts, now_sec, explanation, .. } => {
                let mut out = Vec::new();
                for (item, amount) in item_ids.iter().zip(amounts) {
                    out.push(self.claim(c, *player, *item, *amount, *now_sec, explanation)?);
                }
                Ok(Answer { auctions: Vec::new(), claims: out })
            }
        }
    }

    /// BuyMarketItemTask.java:48-108, on the listing as locked.
    #[allow(clippy::too_many_arguments)]
    fn buy(
        &self,
        c: &mut Conn,
        auction: i32,
        buyer: i32,
        buyer_name: &str,
        amount: i32,
        price: i32,
        now_sec: i64,
        item_name: &str,
        posts: &mut Vec<crate::bus::Message>,
    ) -> Result<Answer, Stopped> {
        let a = match self.locked(c, auction)? {
            Some(a) if !a.sold_out && a.amount_left > 0 => a,
            a => return Err(refuse(Why::Gone, a)),
        };
        if a.seller == buyer {
            return Err(refuse(Why::Own, Some(a)));
        }
        if amount <= 0 || amount > a.amount_left || share(a.price, amount, a.amount_left).ok() != Some(price) {
            return Err(refuse(Why::Changed, Some(a)));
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
        self.update(c, &sold)?;
        let coins = self.claim(
            c,
            a.seller,
            10,
            price,
            now_sec,
            &format!("Sold {item_name}({}) x{amount} for {price}gp", a.item_id),
        )?;
        let told = crate::social::wire::auction(&fastrsc_server::market::auction_news::AuctionNews::Sold {
            realm: self.realm.clone(),
            seller: a.seller,
            lines: vec![
                format!("@gre@[Auction House]@lre@ {amount}x {item_name}@whi@ has been sold!"),
                "@gre@[Auction House]@whi@ You can collect your earnings from a bank.".to_string(),
            ],
        })
        .map_err(unmade)?;
        posts.push(crate::bus::Message::of(crate::bus::EVERY_WORLD, crate::social::wire::AUCTION, told));
        Ok(Answer { auctions: vec![sold], claims: vec![coins] })
    }

    /// NewMarketItemTask.java:114, under the realm's next id.
    #[allow(clippy::too_many_arguments)]
    fn sell(
        &self,
        c: &mut Conn,
        item_id: i32,
        amount: i32,
        price: i32,
        seller: i32,
        seller_name: &str,
        time: i64,
    ) -> Result<Answer, Stopped> {
        let id = next_ids(c, self.realm_id, 1, 0)?.0;
        let a = Auction {
            id,
            item_id,
            amount,
            amount_left: amount,
            price,
            seller,
            seller_name: seller_name.to_string(),
            buyers: String::new(),
            sold_out: false,
            cancelled: false,
            time,
            version: 1,
        };
        c.update(
            "INSERT INTO auctions (realm, id, item_id, amount, amount_left, price, seller, seller_name, buyers, sold_out, cancelled, time_ws, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                P::Short(self.realm_id),
                P::Int(a.id),
                P::Int(a.item_id),
                P::Int(a.amount),
                P::Int(a.amount_left),
                P::Int(a.price),
                P::Int(a.seller),
                P::str(&a.seller_name),
                P::str(&a.buyers),
                P::Bool(a.sold_out),
                P::Bool(a.cancelled),
                P::Long(a.time),
                P::Int(a.version),
            ],
        )?;
        Ok(Answer { auctions: vec![a], claims: Vec::new() })
    }

    /// CancelMarketItemTask.java:45-53, `cancelAuction` (GameDatabase.java:691-694).
    fn cancel(&self, c: &mut Conn, auction: i32, amount_left: i32) -> Result<Answer, Stopped> {
        let a = match self.locked(c, auction)? {
            Some(a) if !a.sold_out => a,
            a => return Err(refuse(Why::Gone, a)),
        };
        if a.amount_left != amount_left {
            return Err(refuse(Why::Changed, Some(a)));
        }
        let cancelled = Auction { sold_out: true, cancelled: true, version: a.version + 1, ..a };
        self.update(c, &cancelled)?;
        Ok(Answer { auctions: vec![cancelled], claims: Vec::new() })
    }

    /// PlayerCollectItemsTask.java:52-53, `collectItems` (GameDatabase.java:673-676): every claim the player's and
    /// unclaimed.
    fn collect(&self, c: &mut Conn, player: i32, asked: &[i32], claim_time: i64) -> Result<Answer, Stopped> {
        let read = c.query(
            "SELECT id, character_id, item_id, amount, time_ws, claim_ws, claimed, explanation, version FROM auction_claims WHERE realm = ? AND id = ANY (?) ORDER BY id FOR UPDATE",
            &[P::Short(self.realm_id), P::Ints(asked.to_vec())],
        )?;
        let claims = read.iter().map(claim_of).collect::<Result<Vec<Claim>, SqlError>>()?;
        let all = claims.len() == asked.len() && claims.iter().all(|x| x.player_id == player && !x.claimed);
        if !all {
            return Err(Stopped::Refused(Refused { why: Why::Changed, rows: Answer { auctions: Vec::new(), claims } }));
        }
        let out: Vec<Claim> =
            claims.into_iter().map(|x| Claim { claim_time, claimed: true, version: x.version + 1, ..x }).collect();
        let each: Vec<Vec<P>> = out
            .iter()
            .map(|d| vec![P::Long(d.claim_time), P::Int(d.version), P::Short(self.realm_id), P::Int(d.id)])
            .collect();
        if !each.is_empty() {
            c.batch(
                "UPDATE auction_claims SET claimed = true, claim_ws = ?, version = ? WHERE realm = ? AND id = ?",
                &each,
            )?;
        }
        Ok(Answer { auctions: Vec::new(), claims: out })
    }

    /// A listing taken off by a moderator's delete or an expiry: sold out, what is left a claim of its seller's. An
    /// expiry's claim is what is left, a deliberate deviation (design §2, U168).
    fn remove(
        &self,
        c: &mut Conn,
        auction: i32,
        explanation: &str,
        now_sec: i64,
        version: i32,
        staff_request: Option<&str>,
    ) -> Result<Answer, Stopped> {
        let a = match self.locked(c, auction)? {
            Some(a) if !a.sold_out => a,
            a => return Err(refuse(Why::Gone, a)),
        };
        if version >= 0 && a.version != version {
            return Err(refuse(Why::Changed, Some(a)));
        }
        let gone = Auction { sold_out: true, version: a.version + 1, ..a.clone() };
        self.update(c, &gone)?;
        let back = self.claim(c, a.seller, a.item_id, a.amount_left, now_sec, explanation)?;
        // A website's request is made in this transaction or not at all: one already answered (made by an earlier
        // delivery, or refused meanwhile) refuses the removal, which then writes nothing.
        if let Some(request) = staff_request
            && !made(c, self.realm_id, self.instance, request, &a, &back)?
        {
            return Err(refuse(Why::Gone, Some(a)));
        }
        Ok(Answer { auctions: vec![gone], claims: vec![back] })
    }

    fn locked(&self, c: &mut Conn, id: i32) -> Result<Option<Auction>, SqlError> {
        let rows = c.query(
            "SELECT id, item_id, amount, amount_left, price, seller, seller_name, buyers, sold_out, cancelled, time_ws, version FROM auctions WHERE realm = ? AND id = ? FOR UPDATE",
            &[P::Short(self.realm_id), P::Int(id)],
        )?;
        rows.first().map(auction_of).transpose()
    }

    fn update(&self, c: &mut Conn, a: &Auction) -> Result<(), SqlError> {
        c.update(
            "UPDATE auctions SET amount_left = ?, price = ?, buyers = ?, sold_out = ?, cancelled = ?, version = ? WHERE realm = ? AND id = ?",
            &[
                P::Int(a.amount_left),
                P::Int(a.price),
                P::str(&a.buyers),
                P::Bool(a.sold_out),
                P::Bool(a.cancelled),
                P::Int(a.version),
                P::Short(self.realm_id),
                P::Int(a.id),
            ],
        )?;
        Ok(())
    }

    /// `addExpiredAuction` (GameDatabase.java:640-656): the explanation without apostrophes, under the realm's next
    /// id.
    fn claim(
        &self,
        c: &mut Conn,
        player: i32,
        item_id: i32,
        amount: i32,
        now_sec: i64,
        explanation: &str,
    ) -> Result<Claim, SqlError> {
        let id = next_ids(c, self.realm_id, 0, 1)?.1;
        let k = Claim {
            id,
            player_id: player,
            item_id,
            amount,
            time: now_sec,
            claim_time: 0,
            claimed: false,
            explanation: explanation.replace('\'', ""),
            version: 1,
        };
        insert_claim(c, self.realm_id, &k)?;
        Ok(k)
    }
}

/// A claim row as it stands.
pub fn insert_claim(c: &mut Conn, realm_id: i16, k: &Claim) -> Result<(), SqlError> {
    c.update(
        "INSERT INTO auction_claims (realm, id, character_id, item_id, amount, time_ws, claim_ws, claimed, explanation, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            P::Short(realm_id),
            P::Int(k.id),
            P::Int(k.player_id),
            P::Int(k.item_id),
            P::Int(k.amount),
            P::Long(k.time),
            P::Long(k.claim_time),
            P::Bool(k.claimed),
            P::str(&k.explanation),
            P::Int(k.version),
        ],
    )?;
    Ok(())
}

/// The realm's next `auctions` ids, then its next `claims`, from `auction_book` under its row's lock: one past the
/// largest ever given, upstream's `AUTOINCREMENT`. A realm's first takes one past the largest its tables hold.
pub fn next_ids(c: &mut Conn, realm_id: i16, auctions: i32, claims: i32) -> Result<(i32, i32), SqlError> {
    c.update(
        "INSERT INTO auction_book (realm, next_auction, next_claim) SELECT ?, coalesce((SELECT max(id) FROM auctions WHERE realm = ?), 0) + 1, coalesce((SELECT max(id) FROM auction_claims WHERE realm = ?), 0) + 1 ON CONFLICT (realm) DO NOTHING",
        &[P::Short(realm_id), P::Short(realm_id), P::Short(realm_id)],
    )?;
    let rows = c.query(
        "UPDATE auction_book SET next_auction = next_auction + ?, next_claim = next_claim + ? WHERE realm = ? RETURNING next_auction - ?, next_claim - ?",
        &[P::Int(auctions), P::Int(claims), P::Short(realm_id), P::Int(auctions), P::Int(claims)],
    )?;
    let row = rows.first().ok_or_else(|| SqlError::new(None, "the realm's auction book answered no row"))?;
    Ok((get::int(row, 1)?, get::int(row, 2)?))
}

pub fn auction_of(rs: &Row) -> Result<Auction, SqlError> {
    Ok(Auction {
        id: get::int(rs, 1)?,
        item_id: get::int(rs, 2)?,
        amount: get::int(rs, 3)?,
        amount_left: get::int(rs, 4)?,
        price: get::int(rs, 5)?,
        seller: get::int(rs, 6)?,
        seller_name: get::string(rs, 7)?,
        buyers: get::string(rs, 8)?,
        sold_out: get::bool(rs, 9)?,
        cancelled: get::bool(rs, 10)?,
        time: get::long(rs, 11)?,
        version: get::int(rs, 12)?,
    })
}

pub fn claim_of(rs: &Row) -> Result<Claim, SqlError> {
    Ok(Claim {
        id: get::int(rs, 1)?,
        player_id: get::int(rs, 2)?,
        item_id: get::int(rs, 3)?,
        amount: get::int(rs, 4)?,
        time: get::long(rs, 5)?,
        claim_time: get::long(rs, 6)?,
        claimed: get::bool(rs, 7)?,
        explanation: get::string(rs, 8)?,
        version: get::int(rs, 9)?,
    })
}

/// `StaffAuctionRows.made`: the request `request_id` made, the listing `a` as locked before its removal and `back`
/// the claim it gave its seller, with its staff row, both naming the world instance `instance` that made it: false,
/// and nothing written, when it is no longer pending, or names another listing or realm.
fn made(
    c: &mut Conn,
    realm_id: i16,
    instance: i64,
    request_id: &str,
    a: &Auction,
    back: &Claim,
) -> Result<bool, SqlError> {
    let line = format!("Item has been removed from Auctions. Returned to collections for: {}", a.seller_name);
    let sql = format!(
        "WITH u AS (UPDATE staff_auction_ops SET status = 'applied', result = ?, world = coalesce((SELECT number FROM worlds WHERE instance = ?), world), instance = ?, updated_at = now() WHERE request_id = ?::uuid AND realm = ? AND auction_id = ? AND status = 'pending' RETURNING request_id, world, issuer_name, issuer_user) INSERT INTO staff_actions (world, account_id, issuer, issuer_user_id, action, detail) SELECT coalesce(u.world, 0), (SELECT ch.account_id FROM characters ch WHERE ch.id = ?), u.issuer_name, u.issuer_user, '{ACTION}', jsonb_build_object('request', u.request_id, 'realm', (SELECT name FROM realms WHERE id = ?::smallint), 'item', ?::int, 'amount', ?::int, 'price', ?::int, 'seller', ?::text, 'result', ?::text) FROM u"
    );
    let updated = c.update(
        &sql,
        &[
            P::str(&line),
            P::Long(instance),
            P::Long(instance),
            P::str(request_id),
            P::Short(realm_id),
            P::Int(a.id),
            P::Long(i64::from(a.seller)),
            P::Short(realm_id),
            P::Int(a.item_id),
            P::Int(back.amount),
            P::Int(a.price),
            P::str(&a.seller_name),
            P::str(&line),
        ],
    )?;
    Ok(updated == 1)
}

/// `StaffAuctionRows.refused`: the request `request_id` refused with `line`; false when it is no longer pending.
pub fn staff_refused(c: &mut Conn, request_id: &str, line: &str) -> Result<bool, SqlError> {
    let updated = c.update(
        "UPDATE staff_auction_ops SET status = 'refused', result = ?, updated_at = now() WHERE request_id = ?::uuid AND status = 'pending'",
        &[P::str(line), P::str(request_id)],
    )?;
    Ok(updated == 1)
}
