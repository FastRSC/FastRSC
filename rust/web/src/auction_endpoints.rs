//! `AuctionEndpoints`: a realm's auction house (docs/staff-pages.md, Auction house; docs/web-frontend.md): its
//! listings for anyone, read at most once each [`FRESH`] a realm however many ask, and a staff member's delete of one
//! behind `StaffGuard`, handed to a world of the realm (`StaffAuctions`). A delete is answered once the world makes or
//! refuses it, or as pending (202) after [`WAIT`], its page asking again by the id it drew until it is.
//!
//! A listing's `Map.of` iterates in an order each JVM draws at its start: written here in the order given.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use fastrsc_admin::accounts::{self, MapPolicy, Refusal, Refused};
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_admin::staff_auctions::Outcome;
use fastrsc_map::json::Value;

use crate::backend::Backend;
use crate::http::{Entity, Failure, Reply, Request, Site, bind, date};
use crate::logger::Logger;
use crate::map::map_settings::MapSettings;
use crate::map::shared_cache;
use crate::map::staff_auth::StaffAuth;
use crate::records::{opt_int, opt_str};
use crate::site_endpoints::json;
use crate::staff_edits_hub::StaffEditsHub;
use crate::staff_errors::{self, Error};
use crate::staff_sessions;

/// How long the listings read for a realm are served before they are read again.
pub const FRESH: Duration = Duration::from_secs(5);
/// How long a delete waits for its world.
pub const WAIT: Duration = Duration::from_secs(5);

/// The listings as read: when (since the endpoints' start), and the body.
#[derive(Clone)]
struct Read {
    at: Duration,
    body: String,
}

pub struct AuctionEndpoints {
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    map: Arc<MapSettings>,
    policy: MapPolicy,
    edits: Arc<StaffEditsHub>,
    read: Mutex<HashMap<String, Read>>,
    /// The one reader at a time (`synchronized (read)`).
    reading: Mutex<()>,
    started: Instant,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

impl AuctionEndpoints {
    pub fn new(
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        map: Arc<MapSettings>,
        policy: MapPolicy,
        edits: Arc<StaffEditsHub>,
        errors_log: Logger,
    ) -> AuctionEndpoints {
        AuctionEndpoints {
            backend,
            auth,
            map,
            policy,
            edits,
            read: Mutex::new(HashMap::new()),
            reading: Mutex::new(()),
            started: Instant::now(),
            errors_log,
        }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/auctions/{realm}"], move |req, _| me.listings(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/staff/auctions/{realm}/deletes"], move |req, _| me.delete(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/auctions/deletes/{id}"], move |req, _| me.outcome(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    fn actor(&self, request: &Request) -> Result<StaffActor, Error> {
        staff_sessions::actor(&self.backend, &self.auth, &self.map, &self.policy, request)
    }

    fn cached(&self, realm: &str) -> Option<Read> {
        self.read.lock().unwrap_or_else(PoisonError::into_inner).get(realm).cloned()
    }

    fn stale(&self, r: Option<&Read>) -> bool {
        r.is_none_or(|r| self.started.elapsed().saturating_sub(r.at) > FRESH)
    }

    /// The realm's listings as the game's auction house shows them to players, for anyone: `{"listings": [{"handle",
    /// "item", "amount", "price", "seller"}]}`, `price` the whole listing's, in the order listed; none for a realm
    /// without the auction house; 404 for a realm the site does not serve.
    fn listings(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        (|| {
            if !self.map.realms.iter().any(|r| r.key == realm) {
                return Err(Refused::new(Refusal::NotFound, format!("no realm {realm}")).into());
            }
            let mut r = self.cached(&realm);
            if self.stale(r.as_ref()) {
                let _one = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
                r = self.cached(&realm);
                if self.stale(r.as_ref()) {
                    let ls = self.backend.call(|op| op.staff_auctions().listings(&realm))?;
                    let mut rows = Vec::with_capacity(ls.len());
                    for l in &ls {
                        // `Map.of` takes no null.
                        let Some(seller) = &l.seller else {
                            return Err(Error::Thrown("java.lang.NullPointerException".to_string()));
                        };
                        rows.push(Value::object(vec![
                            ("handle", Value::str(l.handle.as_str())),
                            ("item", Value::Int(l.item.into())),
                            ("amount", Value::Int(l.amount.into())),
                            ("price", Value::Int(l.price.into())),
                            ("seller", Value::str(seller.as_str())),
                        ]));
                    }
                    let fresh = Read {
                        at: self.started.elapsed(),
                        body: Value::object(vec![("listings", Value::Array(rows))]).to_json(),
                    };
                    self.read.lock().unwrap_or_else(PoisonError::into_inner).insert(realm.clone(), fresh.clone());
                    r = Some(fresh);
                }
            }
            let r = r.expect("read or made above");
            Ok(Reply::Entity(
                Entity::new(200)
                    .header("Cache-Control", "no-store")
                    .header(shared_cache::HEADER, &shared_cache::keep(FRESH.as_secs() as i32))
                    .body(crate::http::Body::Json(r.body)),
            ))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The listing deleted by the world (`StaffAuctions#delete`).
    fn delete(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            Some(p) => Some((p.string("id")?, p.string("listing")?)),
            None => None,
        };
        (|| {
            let a = self.actor(request)?;
            let Some((Some(id), Some(listing))) = body else {
                return Err(Refused::new(Refusal::Rules, "a delete names its id and the listing").into());
            };
            let asked = self.backend.call(|op| op.staff_auctions().delete(&a, Some(&id), &realm, &listing))?;
            let Some(asked) = asked else {
                return Err(Error::Thrown("java.lang.NullPointerException".to_string()));
            };
            let mut o = asked.clone();
            if !asked.done() {
                o = self.awaited(&a, &asked.request_id)?.unwrap_or(asked);
            }
            if o.status == "applied" {
                self.read.lock().unwrap_or_else(PoisonError::into_inner).remove(&realm);
            }
            Ok(answer(&o))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The delete `id` once it is made or refused, or as it stands after [`WAIT`].
    fn outcome(&self, request: &mut Request) -> Result<Reply, Failure> {
        let id = request.var("id").unwrap_or_default().to_string();
        (|| {
            let a = self.actor(request)?;
            let Some(o) = self.awaited(&a, &id)? else {
                return Err(Refused::new(Refusal::NotFound, "no such delete").into());
            };
            if o.status == "applied" {
                self.read.lock().unwrap_or_else(PoisonError::into_inner).remove(&o.realm);
            }
            Ok(answer(&o))
        })()
        .map_err(|e| self.fail(e))
    }

    /// `backend.call(op -> edits.bell().awaitAuction(a, id, WAIT))`.
    fn awaited(&self, a: &StaffActor, id: &str) -> Result<Option<Outcome>, Error> {
        let o = self.backend.call(|_| match self.edits.bell() {
            Ok(bell) => bell.await_auction(a, Some(id), WAIT).map(Ok),
            Err(u) => Ok::<_, accounts::Error>(Err(u)),
        })??;
        Ok(o)
    }
}

fn answer(o: &Outcome) -> Reply {
    let out = Value::object(vec![
        ("id", Value::str(o.request_id.as_str())),
        ("status", Value::str(o.status.as_str())),
        ("line", opt_str(o.line.as_deref())),
        ("world", opt_int(o.world)),
        ("issuer", Value::str(o.issuer.as_str())),
        ("atMs", Value::Int(o.at_ms)),
    ]);
    let status = if o.done() { 200 } else { 202 };
    Reply::Entity(Entity::new(status).header("Cache-Control", "no-store").body(json(out)))
}
