//! `fastrsc.backbone.admin.StaffAuctions`: a realm's auction house on the website (docs/staff-pages.md, Auction
//! house): its listings for anyone to read, each named by a handle, and a staff member's delete of one, handed to a
//! running world of the realm, which makes it as its in-game "[Staff] Delete Item" makes one (`Market.staffDelete`).
//! The website adds only the request's row, its capability check, the handle's and the transport: the world's
//! removal marks the row made in its own transaction, so a request is made once whatever the deliveries, and a
//! request no live world of the realm can make is refused.
//!
//! A handle is an HMAC of the realm, the listing and its version, under a key this website drew at its start: it
//! names no id, and one read before the listing changed, or before the website restarted, finds no listing.

use crate::accounts::{self, Accounts, Error, Refusal, Refused};
use crate::staff_actor::StaffActor;
use crate::staff_edits;
use crate::staff_rule_rows;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use fastrsc_backbone::bus::message::Message;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::social::wire::{self, Staff};
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_backbone::store::auction_ops;
use fastrsc_backbone::store::pg_character_store;
use fastrsc_server::social::staff_order::{AuctionDelete, StaffOrder};
use fastrsc_server::staff::staff_rules::{self, Capability};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::sync::Arc;

/// How long a posted request goes unanswered before it is posted again (the post may be lost, or its world gone).
pub const REPOST_MS: i64 = 15_000;

/// A listing as players see it in the game's auction house, and its handle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub handle: String,
    pub item: i32,
    pub amount: i32,
    pub price: i32,
    pub seller: Option<String>,
}

/// A request and where it stands: pending until made or refused, its line, and the world it was posted to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub request_id: String,
    pub status: String,
    pub line: Option<String>,
    pub world: Option<i32>,
    pub realm: String,
    pub issuer: String,
    pub at_ms: i64,
}

impl Outcome {
    pub fn done(&self) -> bool {
        self.status != "pending"
    }
}

pub struct StaffAuctions {
    accounts: Arc<Accounts>,
    db: Database,
    key: [u8; 32],
}

/// A live world: its number and instance.
struct Live {
    number: i32,
    instance: i64,
}

impl StaffAuctions {
    pub fn new(accounts: Arc<Accounts>) -> StaffAuctions {
        let db = accounts.deployment().db().clone();
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).expect("the operating system's random bytes");
        StaffAuctions { accounts, db, key }
    }

    /// `database()` (StaffAuctions.java:62), which nothing in the crate reads.
    #[allow(dead_code)]
    pub(crate) fn database(&self) -> &Database {
        &self.db
    }

    /// Whether `realm`'s conf has the auction house.
    pub fn has(&self, realm: &str) -> bool {
        self.accounts.rules(realm).auction_house
    }

    /// The realm's listings not sold out, in id order; none for a realm without the auction house.
    pub fn listings(&self, realm: &str) -> Result<Vec<Listing>, Error> {
        if !self.has(realm) {
            return Ok(Vec::new());
        }
        accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for rs in c.query(
                "SELECT a.id, a.version, a.item_id, a.amount_left, a.price, a.seller_name FROM auctions a JOIN realms r ON r.id = a.realm WHERE r.name = ? AND NOT a.sold_out AND a.amount_left > 0 ORDER BY a.id",
                &[P::str(realm)],
            )? {
                out.push(Listing {
                    handle: self.handle(realm, get::int(&rs, 1)?, get::int(&rs, 2)?),
                    item: get::int(&rs, 3)?,
                    amount: get::int(&rs, 4)?,
                    price: get::int(&rs, 5)?,
                    seller: get::opt_string(&rs, 6)?,
                });
            }
            Ok(out)
        })
    }

    pub(crate) fn handle(&self, realm: &str, id: i32, version: i32) -> String {
        let mut m = <Hmac<Sha256> as KeyInit>::new_from_slice(&self.key).expect("an HMAC takes a key of any length");
        m.update(format!("{realm}:{id}:{version}").as_bytes());
        let mac = m.finalize().into_bytes();
        URL_SAFE_NO_PAD.encode(&mac[..16])
    }

    /// The listing `handle` of `realm` deleted by `staff`, its id `request_id` the page's: posted to a live world of
    /// the realm, answered made or refused there; asked again with the same id, the outcome it had. Refused here,
    /// nothing stored, below the `auction` capability, for a handle that names no listing as it stands, and while no
    /// live world of the realm takes the request.
    pub fn delete(
        &self,
        staff: &StaffActor,
        request_id: Option<&str>,
        realm: &str,
        handle: &str,
    ) -> Result<Option<Outcome>, Error> {
        let id = staff_edits::uuid(request_id)?;
        if !self.has(realm) {
            return Err(Refused::new(Refusal::NotFound, format!("realm {realm} has no auction house")).into());
        }
        let mut after = Vec::new();
        let o = accounts::tx(&self.db, |c| {
            after.clear();
            if let Some(known) = read(c, &id)? {
                return mine(c, staff, &id, known).map(Some);
            }
            let rank = self.allowed(c, staff.user_id(), staff.group(), staff.name())?;
            let realm_id = pg_character_store::realm_id(c, realm)?;
            let mut listing: Option<[i32; 2]> = None;
            for rs in c.query(
                "SELECT id, version FROM auctions WHERE realm = ? AND NOT sold_out AND amount_left > 0",
                &[P::Short(realm_id)],
            )? {
                if listing.is_some() {
                    break;
                }
                if self.handle(realm, get::int(&rs, 1)?, get::int(&rs, 2)?) == handle {
                    listing = Some([get::int(&rs, 1)?, get::int(&rs, 2)?]);
                }
            }
            let Some(listing) = listing else {
                return Err(Refused::new(Refusal::Taken, "the listing has changed or is gone").into());
            };
            let Some(world) = self.live_world(c, realm_id)? else {
                return Err(Refused::new(Refusal::Online, "world offline").into());
            };
            if c.update(
                "INSERT INTO staff_auction_ops (request_id, realm, auction_id, version, op, issuer_user, issuer_name, issuer_group, status, world, instance) VALUES (?::uuid, ?, ?, ?, 'delete', ?, ?, ?, 'pending', ?, ?) ON CONFLICT (request_id) DO NOTHING",
                &[
                    P::str(&id),
                    P::Short(realm_id),
                    P::Int(listing[0]),
                    P::Int(listing[1]),
                    P::Long(staff.user_id()),
                    P::str(staff.name()),
                    P::Int(rank),
                    P::Int(world.number),
                    P::Long(world.instance),
                ],
            )? == 0
            {
                let known = read(c, &id)?;
                return match known {
                    Some(k) => mine(c, staff, &id, k).map(Some),
                    None => Ok(None),
                };
            }
            self.post(c, &id, world.number, staff.name(), rank, listing[0], listing[1], &mut after)?;
            read(c, &id)
        })?;
        self.accounts.flush(after)?;
        Ok(o)
    }

    /// The issuer's group, the stricter of their stored rank (a player's while banned), locked `FOR SHARE`, and
    /// `session_group`: refused below the `auction` capability, or once their user is gone.
    fn allowed(&self, c: &mut Conn, user: i64, session_group: i32, name: &str) -> Result<i32, Error> {
        let found = c.query("SELECT rank, banned_until_ms FROM users WHERE id = ? FOR SHARE", &[P::Long(user)])?;
        let stored = match found.first() {
            None => None,
            Some(rs) => {
                Some(if self.accounts.banned_now(get::long(rs, 2)?) { staff_rules::USER } else { get::int(rs, 1)? })
            }
        };
        let Some(stored) = stored else {
            return Err(Refused::new(Refusal::Denied, "no such staff member").into());
        };
        let rank = stored.max(session_group);
        if !staff_rule_rows::read_in(c)?.allows(rank, Capability::Auction) {
            return Err(Refused::new(Refusal::Forbidden, format!("{name} may not manage the auction house")).into());
        }
        Ok(rank)
    }

    /// The live world of the realm that takes the website's auction house requests, the lowest numbered; none for
    /// none.
    fn live_world(&self, c: &mut Conn, realm_id: i16) -> Result<Option<Live>, Error> {
        let found = c.query(
            "SELECT number, instance FROM worlds WHERE realm = ? AND up AND heartbeat > now() - make_interval(secs => ?) AND staff_auction IS NOT DISTINCT FROM instance ORDER BY number LIMIT 1",
            &[P::Short(realm_id), P::Double(self.accounts.deployment().expiry().as_millis() as i64 as f64 / 1000.0)],
        )?;
        match found.first() {
            None => Ok(None),
            Some(rs) => Ok(Some(Live { number: get::int(rs, 1)?, instance: get::long(rs, 2)? })),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn post(
        &self,
        c: &mut Conn,
        id: &str,
        world: i32,
        issuer: &str,
        group: i32,
        auction: i32,
        version: i32,
        after: &mut Vec<Message>,
    ) -> Result<(), Error> {
        let order = AuctionDelete {
            request_id: id.to_string(),
            world,
            issuer_name: issuer.to_string(),
            issuer_group: group,
            auction,
            version,
        };
        let body = wire::staff(&Staff { realm: String::new(), order: StaffOrder::AuctionDelete(order) })?;
        self.accounts.within(c, after, Message::of(world, wire::STAFF, body))?;
        Ok(())
    }

    /// The request `request_id` as it stands, the asker's alone; none for none.
    pub fn outcome(&self, staff: &StaffActor, request_id: Option<&str>) -> Result<Option<Outcome>, Error> {
        let id = staff_edits::uuid(request_id)?;
        accounts::snapshot(&self.db, |c| match read(c, &id)? {
            None => Ok(None),
            Some(o) => mine(c, staff, &id, o).map(Some),
        })
    }

    /// The pending requests unanswered past [`REPOST_MS`], each looked at again in a transaction of its own under
    /// its row's lock: refused when its issuer no longer holds the capability, or no live world of its realm takes it
    /// ("world offline"); else posted again, to its world while that is still the live one, else to the realm's live
    /// one. Posting a request twice, or to two worlds, makes it once: the removal's transaction marks it made only
    /// while it is pending. How many were looked at.
    pub fn sweep(&self, log: &dyn Fn(&str)) -> Result<usize, Error> {
        let due = accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for rs in c.query(
                "SELECT request_id FROM staff_auction_ops WHERE status = 'pending' AND updated_at < now() - make_interval(secs => ?) ORDER BY updated_at LIMIT 200",
                &[P::Double(REPOST_MS as f64 / 1000.0)],
            )? {
                out.push(get::opt_uuid(&rs, 1)?.unwrap_or_default());
            }
            Ok(out)
        })?;
        for id in &due {
            match self.settle(id) {
                Ok(()) => {}
                Err(e) if staff_edits::runtime(&e) => {
                    log(&format!("staff auction: request {id} to be tried again: {}", staff_edits::java_string(&e)));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(due.len())
    }

    /// The pending request `id` looked at again ([`StaffAuctions::sweep`]).
    pub(crate) fn settle(&self, id: &str) -> Result<(), Error> {
        let mut after = Vec::new();
        accounts::tx(&self.db, |c| {
            after.clear();
            let found = c.query(
                "SELECT issuer_user, issuer_name, issuer_group, realm, auction_id, version FROM staff_auction_ops WHERE request_id = ?::uuid AND status = 'pending' FOR UPDATE",
                &[P::str(id)],
            )?;
            let Some(rs) = found.first() else {
                return Ok(());
            };
            let user = get::opt_long(rs, 1)?;
            let issuer = get::string(rs, 2)?;
            let mut group = get::int(rs, 3)?;
            let realm_id = get::short(rs, 4)?;
            let auction = get::int(rs, 5)?;
            let version = get::int(rs, 6)?;
            let checked = match user {
                None => Err(Refused::new(Refusal::Denied, format!("{issuer}'s user is gone")).into()),
                Some(user) => self.allowed(c, user, group, &issuer),
            };
            match checked {
                Ok(rank) => group = group.max(rank),
                Err(Error::Refused(r)) => {
                    let _ = auction_ops::staff_refused(c, id, r.message())?;
                    return Ok(());
                }
                Err(e) => return Err(e),
            }
            let Some(world) = self.live_world(c, realm_id)? else {
                let _ = auction_ops::staff_refused(c, id, "world offline")?;
                return Ok(());
            };
            c.update(
                "UPDATE staff_auction_ops SET world = ?, instance = ?, updated_at = now() WHERE request_id = ?::uuid",
                &[P::Int(world.number), P::Long(world.instance), P::str(id)],
            )?;
            self.post(c, id, world.number, &issuer, group, auction, version, &mut after)
        })?;
        self.accounts.flush(after)?;
        Ok(())
    }
}

/// `known`, a request asked for again: the asker's alone.
fn mine(c: &mut Conn, staff: &StaffActor, id: &str, known: Outcome) -> Result<Outcome, Error> {
    let found = c.query("SELECT issuer_user FROM staff_auction_ops WHERE request_id = ?::uuid", &[P::str(id)])?;
    if let Some(rs) = found.first() {
        // `getLong` of a null is 0.
        if get::opt_long(rs, 1)?.unwrap_or(0) != staff.user_id() {
            return Err(Refused::new(Refusal::Rules, "that request id is another staff member's").into());
        }
    }
    Ok(known)
}

fn read(c: &mut Conn, id: &str) -> Result<Option<Outcome>, Error> {
    let found = c.query(
        "SELECT o.request_id, o.status, o.result, o.world, r.name, o.issuer_name, (extract(epoch FROM o.created_at) * 1000)::bigint FROM staff_auction_ops o JOIN realms r ON r.id = o.realm WHERE o.request_id = ?::uuid",
        &[P::str(id)],
    )?;
    let Some(rs) = found.first() else {
        return Ok(None);
    };
    Ok(Some(Outcome {
        request_id: get::opt_uuid(rs, 1)?.unwrap_or_default(),
        status: get::string(rs, 2)?,
        line: get::opt_string(rs, 3)?,
        world: get::opt_int(rs, 4)?,
        realm: get::string(rs, 5)?,
        issuer: get::string(rs, 6)?,
        at_ms: get::long(rs, 7)?,
    }))
}
