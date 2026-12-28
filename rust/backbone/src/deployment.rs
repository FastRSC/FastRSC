//! `fastrsc.backbone.Deployment`: one deployment (design §8): the database every world shares, and the bus between
//! them. A world registers here at boot and gets its [`Node`]; realms are declared before any world of theirs boots.
//!
//! A world instance is up while its heartbeat is younger than [`Deployment::expiry`]. Once older, any world's
//! heartbeat reaps it: the instance is marked down, its sessions are freed, and every world is told, so its players
//! go offline everywhere. Its characters keep their last save.

use crate::bus::endpoint::{Bus, Endpoint};
use crate::database::Database;
use crate::realm_players_per_ip::RealmPlayersPerIp;
use crate::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_server::persist::StoreError;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use crate::world_node::Node;

/// What a host wraps every endpoint a world joins with from now on: one that records what each world posts.
pub type Wrap = Arc<dyn Fn(Arc<dyn Endpoint>) -> Arc<dyn Endpoint> + Send + Sync>;

struct Shared {
    /// `endpoints`: identity unless a host wraps them.
    wrap: Mutex<Option<Wrap>>,
    /// Each realm's players per host across its worlds in this process.
    players_per_ip: Mutex<HashMap<String, Arc<RealmPlayersPerIp>>>,
}

/// One deployment: its database, its bus, how stale a world's heartbeat may grow before its sessions are let go, and
/// how long the bus keeps a message (a world away longer starts over from a snapshot).
#[derive(Clone)]
pub struct Deployment {
    db: Database,
    bus: Arc<dyn Bus>,
    expiry: Duration,
    bus_retention: Duration,
    shared: Arc<Shared>,
}

/// A key map link tokens are signed with (`map_token_keys`, docs/2026-11-24-world-map.md §7.2): its id, its secret
/// and when it was made, in ms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapTokenKey {
    pub id: i64,
    pub secret: Vec<u8>,
    pub created_ms: i64,
}

/// `Deployment.seconds`.
pub fn seconds(d: Duration) -> f64 {
    d.as_millis() as f64 / 1000.0
}

impl Deployment {
    pub fn new(db: Database, bus: Arc<dyn Bus>, expiry: Duration, bus_retention: Duration) -> Deployment {
        Deployment {
            db,
            bus,
            expiry,
            bus_retention,
            shared: Arc::new(Shared { wrap: Mutex::new(None), players_per_ip: Mutex::new(HashMap::new()) }),
        }
    }

    pub fn db(&self) -> &Database {
        &self.db
    }

    pub fn bus(&self) -> &Arc<dyn Bus> {
        &self.bus
    }

    pub fn expiry(&self) -> Duration {
        self.expiry
    }

    pub fn bus_retention(&self) -> Duration {
        self.bus_retention
    }

    /// Every endpoint a world joins from now on as `wrap` makes it: a host that records what each world posts.
    pub fn wrap_endpoints(&self, wrap: Wrap) {
        *self.shared.wrap.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(wrap);
    }

    /// The players per host that the worlds of `realm` in this process count against `max_players_per_ip`.
    pub fn players_per_ip(&self, realm: &str) -> Arc<RealmPlayersPerIp> {
        self.shared
            .players_per_ip
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(realm.to_string())
            .or_insert_with(|| Arc::new(RealmPlayersPerIp::new(realm)))
            .clone()
    }

    /// What this process keeps of `realm` let go of, its worlds stopped: its players per host, which its next worlds
    /// count afresh.
    pub fn forget_realm(&self, realm: &str) {
        self.shared.players_per_ip.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(realm);
    }

    /// Declares the realm `name`, if it is not yet.
    pub fn define_realm(&self, name: &str) -> Result<(), StoreError> {
        self.db.tx(|c| {
            c.update("INSERT INTO realms (name) VALUES (?) ON CONFLICT DO NOTHING", &[P::str(name)])?;
            Ok(())
        })
    }

    /// Registers a new boot of world `number` in `realm`: a new instance, up from now. Refused while the number is up
    /// with a fresh heartbeat, unless `take_over` (`Deployment.WorldRunning`); a previous instance still marked up is
    /// reaped first.
    pub fn register(&self, number: i32, name: &str, realm: &str, take_over: bool) -> Result<Node, StoreError> {
        let expiry = self.expiry;
        let mut reaped: Vec<(i32, i64)> = Vec::new();
        let (realm_id, instance) = self.db.tx(|c| {
            let rows = c.query("SELECT id FROM realms WHERE name = ?", &[P::str(realm)])?;
            let Some(row) = rows.first() else {
                return Err(Failure::Thrown(StoreError::IllegalArgument(format!("realm {realm} is not declared"))));
            };
            let realm_id = get::short(row, 1)?;
            reaped.clear();
            let rows = c.query(
                "SELECT instance, up, heartbeat > now() - make_interval(secs => ?) FROM worlds WHERE number = ? FOR UPDATE",
                &[P::Double(seconds(expiry)), P::Int(number)],
            )?;
            if let Some(row) = rows.first()
                && get::bool(row, 2)?
            {
                if get::bool(row, 3)? && !take_over {
                    return Err(Failure::Thrown(StoreError::WorldRunning { number }));
                }
                reaped.push((number, get::long(row, 1)?));
            }
            let next = get::long(&c.query("SELECT nextval('world_instances')", &[])?[0], 1)?;
            for &(world, instance) in &reaped {
                self.down(c, world, instance)?;
            }
            // staff_edits and staff_auction name this instance: a server that takes the website's staff edits
            // (StaffOrder::CharacterEdit) and its auction house requests (StaffOrder::AuctionDelete).
            c.update(
                "INSERT INTO worlds (number, name, realm, instance, up, heartbeat, booted_at, staff_edits, staff_auction) VALUES (?, ?, ?, ?, true, now(), now(), ?, ?) ON CONFLICT (number) DO UPDATE SET name = EXCLUDED.name, realm = EXCLUDED.realm, instance = EXCLUDED.instance, up = true, heartbeat = now(), booted_at = now(), bus_batch = 0, bus_read = NULL, clan_item = 0, link = NULL, staff_edits = EXCLUDED.staff_edits, staff_auction = EXCLUDED.staff_auction",
                &[P::Int(number), P::str(name), P::Short(realm_id), P::Long(next), P::Long(next), P::Long(next)],
            )?;
            Ok((realm_id, next))
        })?;
        for (world, instance) in reaped {
            self.down_after_commit(world, instance);
        }
        let joined = self.bus.join(number, instance)?;
        let wrap = self.shared.wrap.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let endpoint = match wrap {
            Some(w) => w(joined),
            None => joined,
        };
        Ok(Node::new(self.clone(), number, name, realm, realm_id, instance, endpoint))
    }

    /// The WebSocket endpoint serving world `number`'s links (`worlds.link`), `<name>` or `<name>:<port>`, written for its
    /// instance alone: a boot of the number since then keeps its own.
    pub fn link(&self, number: i32, instance: i64, name: &str) -> Result<(), StoreError> {
        self.db.tx(|c| {
            c.update(
                "UPDATE worlds SET link = ? WHERE number = ? AND instance = ?",
                &[P::str(name), P::Int(number), P::Long(instance)],
            )?;
            Ok(())
        })
    }

    /// The key to sign map link tokens with now: the newest, or a new one when the newest is a day old or there is
    /// none; keys two days old deleted, which no token still in its lifetime names. `secret` makes a new key's 32
    /// bytes (`SecureRandom`).
    pub fn map_token_key(&self, secret: &dyn Fn() -> [u8; 32]) -> Result<MapTokenKey, StoreError> {
        self.db.tx(|c| {
            c.update("DELETE FROM map_token_keys WHERE created < now() - interval '2 days'", &[])?;
            let rows = c.query(
                "SELECT id, secret, created FROM map_token_keys WHERE created > now() - interval '1 day' ORDER BY created DESC LIMIT 1",
                &[],
            )?;
            if let Some(r) = rows.first() {
                return Ok(MapTokenKey {
                    id: get::long(r, 1)?,
                    secret: get::bytes(r, 2)?.unwrap_or_default(),
                    created_ms: get::opt_timestamp_ms(r, 3)?.unwrap_or(0),
                });
            }
            let s = secret().to_vec();
            let rows = c.query(
                "INSERT INTO map_token_keys (secret) VALUES (?) RETURNING id, created",
                &[P::Bytes(Some(s.clone()))],
            )?;
            Ok(MapTokenKey { id: get::long(&rows[0], 1)?, secret: s, created_ms: get::opt_timestamp_ms(&rows[0], 2)?.unwrap_or(0) })
        })
    }

    /// The secret of map token key `id`; none for a key there is not.
    pub fn map_token_secret(&self, id: i64) -> Result<Option<Vec<u8>>, StoreError> {
        self.db.tx(|c| {
            let rows = c.query("SELECT secret FROM map_token_keys WHERE id = ?", &[P::Long(id)])?;
            Ok(match rows.first() {
                Some(r) => get::bytes(r, 1)?,
                None => None,
            })
        })
    }

    /// Each world's process endpoint name, by number: the worlds whose last boot published one ([`Deployment::link`]).
    pub fn links(&self) -> Result<BTreeMap<i32, String>, StoreError> {
        self.db.tx(|c| {
            let mut out = BTreeMap::new();
            for r in c.query("SELECT number, link FROM worlds WHERE link IS NOT NULL", &[])? {
                out.insert(get::int(&r, 1)?, get::string(&r, 2)?);
            }
            Ok(out)
        })
    }

    /// Marks the instance down inside `c`'s transaction: its sessions freed, each freed session's character no longer
    /// held at the freed epoch (docs/schema.md §2.3), the login history's sessions it left open closed, and, on a bus
    /// in this database, the world-down written. Lock order everywhere: worlds, then sessions, then characters, then
    /// the bus.
    pub fn down(&self, c: &mut Conn, world: i32, instance: i64) -> Result<(), SqlError> {
        c.update(
            "UPDATE worlds SET up = false WHERE number = ? AND instance = ?",
            &[P::Int(world), P::Long(instance)],
        )?;
        close_history(c, world, instance)?;
        c.update(
            "WITH f AS (UPDATE game_sessions SET world = NULL, instance = NULL WHERE world = ? AND instance = ? RETURNING account_id, realm, epoch) UPDATE characters ch SET holder = 0 FROM f WHERE ch.account_id = f.account_id AND ch.realm = f.realm AND ch.holder = f.epoch",
            &[P::Int(world), P::Long(instance)],
        )?;
        self.bus.world_down_within(c, world, instance)
    }

    /// The instance reaped as a heartbeat reaps it, in a transaction of its own, when it is still up with a heartbeat
    /// older than the expiry, tested under its row's lock: what a claim of a session the instance holds does first,
    /// so that every save the instance makes after it is refused, not only the claimed character's, and no group of
    /// its commits one member alone. Whether it was reaped; a fresh instance never is.
    pub fn reap_stale(&self, world: i32, instance: i64) -> Result<bool, StoreError> {
        let expiry = self.expiry;
        let reaped = self.db.tx(|c| {
            let rows = c.query(
                "SELECT 1 FROM worlds WHERE number = ? AND instance = ? AND up AND heartbeat < now() - make_interval(secs => ?) FOR UPDATE",
                &[P::Int(world), P::Long(instance), P::Double(seconds(expiry))],
            )?;
            if rows.is_empty() {
                return Ok(false);
            }
            self.down(c, world, instance)?;
            Ok(true)
        })?;
        if reaped {
            self.down_after_commit(world, instance);
        }
        Ok(reaped)
    }

    /// On a bus outside the database, the world-down once the transaction that marked it has committed.
    pub fn down_after_commit(&self, world: i32, instance: i64) {
        self.bus.world_down_after_commit(world, instance);
    }

    pub fn close(&self) {
        self.bus.close();
        self.db.close();
    }
}

/// The login history's sessions the instance left open (V6__login_history.sql): its stop's own closes were written
/// before it, so these are a crash's, a kill's or a partition's, closed at the instance's last heartbeat, the
/// database's clock, as `server_stop`, `logout_estimated`.
pub fn close_history(c: &mut Conn, world: i32, instance: i64) -> Result<(), SqlError> {
    c.update(
        "UPDATE game_session_log SET logout_ms = greatest(login_ms, coalesce((SELECT (extract(epoch FROM heartbeat) * 1000)::bigint FROM worlds WHERE number = ? AND instance = ?), (extract(epoch FROM now()) * 1000)::bigint)), logout_reason = 'server_stop', logout_estimated = true WHERE world = ? AND instance = ? AND logout_ms IS NULL",
        &[P::Int(world), P::Long(instance), P::Int(world), P::Long(instance)],
    )?;
    Ok(())
}
