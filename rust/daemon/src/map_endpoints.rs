//! The game process as a test of the website gives it: map endpoints (`MapEndpoint`, server's test fixture
//! MapEndpoint.java) of its fake worlds, each `/ws/<name>`, and the process's own routes ([`fastrsc_realm_http`])
//! over their worlds, all on one WebSocket port on loopback, as the deployment serves them ([`crate::realm_site`]).
//!
//! ```text
//! fastrsc-map-endpoint
//! ```
//!
//! It writes `listening on <port>` once its port is open, then takes commands on standard input, a line each, and
//! answers each with `ok` or `error <why>` on standard output:
//!
//! - `site <file>`: the routes, from the game process's settings at `<file>`: its deployment's keys (the realms, their
//!   worlds and confs, the database) and its `site.` keys ([`fastrsc_realm_http::settings`]). The worlds' links are
//!   the database's endpoint names, and the map token keys its own, as the deployment's are. A world of the
//!   deployment that no fake world's endpoint serves is the process's still, never heard from.
//! - `endpoint <name> <realm>`: the endpoint `/ws/<name>` of `<realm>`.
//! - `world <name> <number>`: world `<number>` on endpoint `<name>`, its rows as `publish` gives them.
//! - `publish <name> <number> <json>`: a feed frame applied to the world and sent to its viewers.
//! - `read <name> <number> <host>:<port>`: the world read from a JSON-lines feed (`e2e/fakes.py`), its watch the hub's.
//! - `memory <name>`: the website's memory asks of the endpoint's worlds written out, `ask <id> <json>`, each
//!   answered by a line `answer <id> <json>` in.
//! - `player <name> <number> <player>`: the key of the world's player of that name as the endpoint shows the world
//!   now, answered `ok <key>`, -1 for none.
//! - `asks <name> <number>`: the players world `<number>`'s viewers inspect written out, `asked <name> <number>
//!   <keys>`, the keys a JSON list, each time they change (FeedWorld.java:377, `askWith`).
//! - `tap <name> <number>`: world `<number>`'s owner taps the test's (OwnTaps.java): each change of what a link asks of
//!   them written out, `tap <name> <number> <viewer> <reseed> <names>`, `<reseed>` 1 for a reseed, `<names>` the
//!   names by slot as a JSON list, `null` for a link gone or watching another world; and each line `own <viewer>
//!   <world> <slot> <kind> <payload>` in, the payload in base64, handed to that viewer's link, with no answer.
//! - `owners <name> <realm id>`: the owners' watch of the realm's bots from the database's hosted bots, as the
//!   deployment's worlds give it (HostedOwners.java, [`HostedOwners`]).
//! - `bots <name> <json>`: the bots of the list, `{"name", "world", "state", "why"}` each, watched on the endpoint's
//!   links as the engine hub posts them ([`fake_bots`], FakeBots.java); their memory asks are the `memory` command's.
//!
//! The end of its input ends it. The transports' and the routes' lines go to standard error.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::deployment_config::DeploymentConfig;
use fastrsc_backbone::hosted_owners::HostedOwners;
use fastrsc_bot_transport::bot_transport::KeyThen;
use fastrsc_bot_transport::{Listener, Opening, WebSockets};
use fastrsc_map::json::{Node, Value};
use fastrsc_map::own::{Taps, Viewer};
use fastrsc_net::ws::HttpService;
use fastrsc_realm_http::live::Live;
use fastrsc_realm_http::process_live::{self, ProcessLive};
use fastrsc_server::net::bot_watch::BotWatch;
use fastrsc_server::net::map_endpoint::{self, MapEndpoint, Port};
use fastrsc_server::net::map_links::{self, MapLinks, Owners};

use crate::fake_bots::{self, FakeBots};
use crate::realm_site;

/// The lines out, one writer at a time.
type Out = Arc<dyn Fn(&str) + Send + Sync>;
/// What takes a memory ask's answer, the `memory` event's data.
type Answer = Box<dyn FnOnce(String) + Send>;

/// An endpoint and its realm, in the order made.
struct Endpoint {
    name: String,
    realm: String,
    endpoint: MapEndpoint,
    /// The deployment's own: its realm's worlds that no fake world's endpoint serves, never fed.
    deployment: bool,
}

#[derive(Default)]
struct Endpoints(Mutex<Vec<Endpoint>>);

impl Endpoints {
    fn with<T>(&self, name: &str, f: impl FnOnce(&MapEndpoint) -> T) -> Result<T, String> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let e = all.iter().find(|e| e.name == name).ok_or_else(|| format!("no endpoint {name}"))?;
        Ok(f(&e.endpoint))
    }
}

/// The endpoints' worlds, each endpoint's in the order its hub has them: the fake worlds', then the deployment's that
/// none of them serves.
struct EndpointWorlds(Arc<Endpoints>);

impl process_live::Worlds for EndpointWorlds {
    fn each(&self, f: &mut dyn FnMut(&str, i32, &Arc<MapLinks>)) {
        let all = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut served = Vec::new();
        for e in all.iter().filter(|e| !e.deployment) {
            for n in e.endpoint.hub().worlds() {
                served.push(n);
                f(&e.realm, n, e.endpoint.maps());
            }
        }
        for e in all.iter().filter(|e| e.deployment) {
            for n in e.endpoint.hub().worlds().into_iter().filter(|n| !served.contains(n)) {
                f(&e.realm, n, e.endpoint.maps());
            }
        }
    }
}

/// The memory asks written out, each answered by its `answer` line.
struct Asks {
    out: Out,
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, Answer>>,
}

impl Asks {
    fn answer(&self, id: u64, data: String) -> Result<(), String> {
        let answer = self.waiting.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
        answer.map(|a| a(data)).ok_or_else(|| format!("no ask {id}"))
    }
}

struct Forward(Arc<Asks>);

impl map_links::Memory for Forward {
    fn ask(&self, msg: &Node, answer: Answer) {
        let id = self.0.next.fetch_add(1, Ordering::SeqCst);
        self.0.waiting.lock().unwrap_or_else(PoisonError::into_inner).insert(id, answer);
        (self.0.out)(&format!("ask {id} {}", msg.to_json()));
    }
}

/// The links' viewers of the test's owner taps, each by the id the test knows it by.
#[derive(Default)]
struct TapViewers {
    next: u64,
    by_viewer: HashMap<usize, u64>,
    by_id: HashMap<u64, std::sync::Weak<Viewer>>,
}

/// World `world`'s owner taps on endpoint `name`, the test's: each viewer's asks written out as they change.
struct TapBridge {
    name: String,
    world: i32,
    out: Out,
    viewers: Arc<Mutex<TapViewers>>,
}

impl Taps for TapBridge {
    fn world(&self) -> i32 {
        self.world
    }

    fn due(&self, v: &Arc<Viewer>) {
        let wanted = v.wanted(self.world);
        let reseed = v.take_reseed();
        let at = Arc::as_ptr(v) as usize;
        let id = {
            let mut all = self.viewers.lock().unwrap_or_else(PoisonError::into_inner);
            let id = match all.by_viewer.get(&at) {
                Some(&id) => id,
                None => {
                    all.next += 1;
                    let id = all.next;
                    all.by_viewer.insert(at, id);
                    all.by_id.insert(id, Arc::downgrade(v));
                    id
                }
            };
            if wanted.is_none() {
                all.by_viewer.remove(&at);
                all.by_id.remove(&id);
            }
            id
        };
        let names = match wanted {
            None => "null".to_string(),
            Some(names) => {
                Value::Array(names.into_iter().map(|n| n.map_or(Value::Null, Value::Str)).collect()).to_json()
            }
        };
        (self.out)(&format!("tap {} {} {id} {} {names}", self.name, self.world, u8::from(reseed)));
    }
}

impl TapViewers {
    /// `line`, `<viewer> <world> <slot> <kind> <payload>`, handed to the viewer's link; nothing for a viewer gone.
    fn own(&self, line: &str) -> Result<(), String> {
        let parts: Vec<&str> = line.split(' ').collect();
        // An empty payload's line ends at its kind, its space trimmed.
        let (id, world, slot, kind, payload) = match parts[..] {
            [id, world, slot, kind, payload] => (id, world, slot, kind, payload),
            [id, world, slot, kind] => (id, world, slot, kind, ""),
            _ => return Err(format!("own: {line}")),
        };
        let bad = |what: &str| format!("own: no {what} in {line}");
        let id: u64 = id.parse().map_err(|_| bad("viewer"))?;
        let world = number(world)?;
        let slot: usize = slot.parse().map_err(|_| bad("slot"))?;
        let kind = number(kind)?;
        let payload =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, payload).map_err(|_| bad("payload"))?;
        if let Some(v) = self.by_id.get(&id).and_then(std::sync::Weak::upgrade) {
            v.out.own(world, slot, kind, &payload);
        }
        Ok(())
    }
}

struct Twin {
    listener: Arc<Listener>,
    sockets: Arc<WebSockets>,
    endpoints: Arc<Endpoints>,
    /// The game process's deployment, once its settings are given: the map token keys and the worlds' links.
    deployment: Arc<Mutex<Option<Arc<Deployment>>>>,
    asks: Arc<Asks>,
    taps: Arc<Mutex<TapViewers>>,
    /// The `bots` commands' bots, ticking until the end.
    bots: Mutex<Vec<FakeBots>>,
    log: map_endpoint::Log,
}

impl Twin {
    /// `line` done: what its `ok` carries, if anything.
    fn command(&self, line: &str) -> Result<Option<String>, String> {
        let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
        let mut args = rest.splitn(3, ' ');
        let mut arg = || args.next().filter(|a| !a.is_empty()).ok_or_else(|| format!("{verb}: too few arguments"));
        if verb == "player" {
            let (name, number, player) = (arg()?, number(arg()?)?, arg()?);
            let key = self.endpoints.with(name, |e| e.hub().with_world(number, |w| w.player_named(player)))?;
            return Ok(Some(key.unwrap_or(-1).to_string()));
        }
        let done = match verb {
            "site" => self.site(Path::new(rest)),
            "endpoint" => {
                let (name, realm) = (arg()?, arg()?);
                self.endpoint(name, realm)
            }
            "world" => {
                let (name, number) = (arg()?, number(arg()?)?);
                self.endpoints.with(name, |e| e.world(number))
            }
            "publish" => {
                let (name, number, json) = (arg()?, number(arg()?)?, arg()?);
                let frame = Node::parse(json).map_err(|e| format!("{e:?}"))?;
                self.endpoints.with(name, |e| e.publish(number, &frame))?
            }
            "read" => {
                let (name, number, at) = (arg()?, number(arg()?)?, arg()?);
                let feed: SocketAddr = at.parse().map_err(|_| format!("no address: {at}"))?;
                self.endpoints.with(name, |e| e.read(number, feed))
            }
            "memory" => {
                let name = arg()?;
                let asks = self.asks.clone();
                self.endpoints.with(name, |e| e.maps().memory(Arc::new(Forward(asks))))
            }
            "asks" => {
                let (name, number) = (arg()?, number(arg()?)?);
                let (out, at) = (self.asks.out.clone(), name.to_string());
                let ask: fastrsc_map::feed_world::Asker = Arc::new(move |keys: &[i64]| {
                    let keys = keys.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
                    out(&format!("asked {at} {number} [{keys}]"));
                });
                let set = self.endpoints.with(name, |e| e.hub().with_world(number, |w| w.ask_with(ask)))?;
                set.ok_or_else(|| format!("no world {number} on {name}"))
            }
            "tap" => {
                let (name, number) = (arg()?, number(arg()?)?);
                let bridge = Arc::new(TapBridge {
                    name: name.to_string(),
                    world: number,
                    out: self.asks.out.clone(),
                    viewers: self.taps.clone(),
                });
                self.endpoints.with(name, |e| e.maps().tap(bridge))
            }
            "owners" => {
                let (name, realm) = (arg()?, arg()?);
                let realm: i16 = realm.parse().map_err(|_| format!("no realm id: {realm}"))?;
                let deployment = self.deployment.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let d = deployment.ok_or("the game process's settings are not given yet")?;
                let log = self.log.clone();
                let owners: Arc<dyn Owners> = Arc::new(
                    HostedOwners::start(d.db().clone(), realm, Arc::new(move |l: &str| log(l)))
                        .map_err(|e| e.to_string())?,
                );
                self.endpoints.with(name, |e| e.maps().owners(|| Some(owners)))
            }
            "bots" => {
                let (name, json) = rest.split_once(' ').ok_or("bots: too few arguments")?;
                let bots = fake_bots::Bot::list(json)?;
                let watch = Arc::new(BotWatch::new(self.log.clone()));
                self.endpoints.with(name, |e| e.maps().bots(watch.clone()))?;
                let started = FakeBots::start(watch, bots)?;
                self.bots.lock().unwrap_or_else(PoisonError::into_inner).push(started);
                Ok(())
            }
            _ => Err(format!("no command {verb}")),
        };
        done.map(|()| None)
    }

    fn endpoint(&self, name: &str, realm: &str) -> Result<(), String> {
        self.open(name, realm, false)
    }

    /// The endpoint `/ws/<name>` of `realm`; `own` for the deployment's own.
    fn open(&self, name: &str, realm: &str, own: bool) -> Result<(), String> {
        let deployment = self.deployment.clone();
        let keys: Arc<map_endpoint::Keys> = Arc::new(move |id: i64, then: KeyThen| {
            let deployment = deployment.lock().unwrap_or_else(PoisonError::into_inner).clone();
            fastrsc_bot_transport::link_io::blocking(move || match deployment {
                None => then(Err("the game process's settings are not given yet".to_string())),
                Some(d) => then(d.map_token_secret(id).map_err(|e| e.to_string())),
            });
        });
        let peers = Arc::new(fastrsc_net::trusted::NoPeers);
        let port = Port::Shared(self.sockets.clone(), self.listener.port());
        let endpoint = MapEndpoint::open(realm, name, keys, self.log.clone(), peers, &[], port)
            .map_err(|e| format!("endpoint {name}: {e}"))?;
        let mut all = self.endpoints.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(Endpoint { name: name.to_string(), realm: realm.to_string(), endpoint, deployment: own });
        Ok(())
    }

    /// The routes over the endpoints' worlds, as [`realm_site::serve`] serves the deployment's. Every world of the
    /// deployment is the process's, as the deployment's are each a world it runs: one no fake world's endpoint serves
    /// is on an endpoint of the deployment's own (`/ws/<realm>-deployment`), never fed, its feed still to be heard
    /// from.
    fn site(&self, file: &Path) -> Result<(), String> {
        if self.deployment.lock().unwrap_or_else(PoisonError::into_inner).is_some() {
            return Err("the site is served already".to_string());
        }
        let c = DeploymentConfig::read(file).map_err(|e| e.to_string())?;
        let settings = realm_site::settings(file)?;
        let realms = Arc::new(realm_site::realms(&c, &settings)?);
        let db = Database::open(c.database.clone()).map_err(|e| e.to_string())?;
        let deployment = Arc::new(Deployment::new(db, Arc::new(MemoryBus::new(Mode::Live)), c.expiry, c.bus_retention));
        let links = settings.link_origin.as_ref().map(|origin| {
            let d = deployment.clone();
            realm_site::world_links(origin, settings.link_ports, move || d.links().map_err(|e| e.to_string()))
        });
        let live: Arc<dyn Live> = Arc::new(ProcessLive::new(Box::new(EndpointWorlds(self.endpoints.clone())), links));
        let site =
            fastrsc_realm_http::RealmSite::new(realms, live, fastrsc_realm_http::log::console("fastrsc.realm-http"))?;
        let service: Arc<dyn HttpService> = Arc::new(site.service());
        *self.deployment.lock().unwrap_or_else(PoisonError::into_inner) = Some(deployment);
        for realm in &c.realms {
            let name = format!("{realm}-deployment");
            self.open(&name, realm, true)?;
            for w in c.worlds.iter().filter(|w| w.realm == *realm) {
                self.endpoints.with(&name, |e| e.world(w.number))?;
            }
        }
        realm_site::mount(&self.listener, &service)?;
        Ok(())
    }
}

fn number(v: &str) -> Result<i32, String> {
    v.parse().map_err(|_| format!("no number: {v}"))
}

pub fn main(args: &[String]) -> ExitCode {
    if !args.is_empty() {
        eprintln!("usage: fastrsc-map-endpoint");
        return ExitCode::from(2);
    }
    let stdout = Mutex::new(std::io::stdout());
    let out: Out = Arc::new(move |line| {
        let mut o = stdout.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = writeln!(o, "{line}").and_then(|()| o.flush());
    });
    let log: map_endpoint::Log = Arc::new(|line| eprintln!("{line}"));
    let sockets = WebSockets::new();
    let net_log = log.clone();
    let listener = match sockets.listen(Opening {
        address: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        port: 0,
        tls: Arc::new(|| None),
        peers: Arc::new(fastrsc_net::trusted::NoPeers),
        headers: Vec::new(),
        origins: Vec::new(),
        log: Arc::new(move |line| net_log(line)),
    }) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("the port: {e}");
            return ExitCode::from(1);
        }
    };
    let twin = Twin {
        listener,
        sockets,
        endpoints: Arc::default(),
        deployment: Arc::default(),
        asks: Arc::new(Asks { out: out.clone(), next: AtomicU64::new(1), waiting: Mutex::default() }),
        taps: Arc::default(),
        bots: Mutex::default(),
        log,
    };
    out(&format!("listening on {}", twin.listener.port()));
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        // An answer, and a tap's bytes, come in on their own, between the commands and their answers: none of their own
        // goes out.
        if let Some(own) = line.strip_prefix("own ") {
            if let Err(e) = twin.taps.lock().unwrap_or_else(PoisonError::into_inner).own(own) {
                eprintln!("{e}");
            }
            continue;
        }
        if let Some(answer) = line.strip_prefix("answer ") {
            let answered = match answer.split_once(' ') {
                Some((id, data)) => {
                    id.parse().map_err(|_| format!("no ask {id}")).and_then(|id| twin.asks.answer(id, data.to_string()))
                }
                None => Err("answer: too few arguments".to_string()),
            };
            if let Err(e) = answered {
                eprintln!("{e}");
            }
            continue;
        }
        match twin.command(line) {
            Ok(None) => out("ok"),
            Ok(Some(v)) => out(&format!("ok {v}")),
            Err(e) => out(&format!("error {}", e.replace('\n', " "))),
        }
    }
    // The endpoints closed; the feeds' threads and the transports' shards end with the process.
    twin.bots.lock().unwrap_or_else(PoisonError::into_inner).clear();
    twin.endpoints.0.lock().unwrap_or_else(PoisonError::into_inner).clear();
    ExitCode::SUCCESS
}
