//! A world's bot transport as its host starts it (`GameServer.botTransport`, GameServer.java:912-1003, and
//! `openSockets`, GameServer.java:697-752): the transport, the world attached with what it asks of the world
//! ([`WorldHooks`]), its links on the JVM's WebSocket endpoint and on `bot_transport_port`, and the map links on it,
//! whose controls the world tells of its players' comings and goings ([`Told`]).
//! A deliberate deviation (design §2, D-bot-transport).

use super::host_settings::HostSettings;
use super::inbox::Inbox;
use super::server_log::ServerLog;
use super::world_thread::{HostedOwners, Item, on_game_thread, to_engine};
use crate::feed::map_feed::MapFeed;
use crate::feed::own_taps::OwnTaps;
use crate::feed::world_feed::WorldFeed;
use crate::net::BotWorld;
use crate::net::engine_links::EngineLinks;
use crate::net::map_controls::{MapControls, with_controls};
use crate::net::map_links::MapLinks;
use crate::ops::world_metrics::{LinkTotals, WorldMetrics};
use crate::persist::character_store::{CharacterStore, TokenKind};
use fastrsc_addresses::client_addresses::ClientAddresses;
use fastrsc_bot_transport::session::{Kind, Opens};
use fastrsc_bot_transport::{BotSettings, BotTransport, Hooks, World};
use fastrsc_map::own::Taps;
use fastrsc_net::event::{Connection, NetEvent as NetEventIn, Sink};
use fastrsc_net::frame::Frame;
use fastrsc_net::tls::Tls;
use fastrsc_net::trusted::TrustedPeers;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

/// What the bot transport asks of the world (`BotTransport.Hooks`, GameServer.java:921-998): what reaches the world's
/// state goes through its inbox, in order with what the network read, and never runs in place.
pub(super) struct WorldHooks {
    pub world: i32,
    pub inbox: Arc<Inbox<Item>>,
    pub log: Arc<ServerLog>,
    pub client_version: i32,
    pub hosted_client_version: i32,
    pub idle_ms: i32,
    pub config_frame: Vec<u8>,
    pub map_limits: Vec<u8>,
    pub tls: Option<Arc<Tls>>,
    pub peers: ClientAddresses,
}

impl WorldHooks {
    /// `work` with the world's store, on the game thread: none for a world that has failed.
    fn with_store(&self, work: impl FnOnce(Option<Arc<dyn CharacterStore>>) + Send + 'static) {
        self.inbox.add(Item::Call(Box::new(move |server, failed| {
            work(failed.is_none().then(|| server.logins.store().clone()));
        })));
    }
}

impl Hooks for WorldHooks {
    fn world(&self) -> i32 {
        self.world
    }

    fn config_frame(&self) -> Vec<u8> {
        self.config_frame.clone()
    }

    fn reattach(&self, c: Arc<dyn Connection>, done: Box<dyn FnOnce(bool) + Send>) {
        let log = self.log.clone();
        self.inbox.add(Item::Call(Box::new(move |server, failed| {
            if failed.is_some() {
                done(false);
                return;
            }
            let ordinal = c.ordinal();
            let ok = match server.reattach(ordinal) {
                Ok(ok) => ok,
                Err(e) => {
                    log.line(&format!("the reattach of {} failed: {e}", c.describe()));
                    false
                }
            };
            done(ok);
        })));
    }

    fn token_kind(&self, hash: &[u8], then: Box<dyn FnOnce(Result<Opens, String>) + Send>) {
        let hash = hash.to_vec();
        self.with_store(move |store| {
            let Some(store) = store else {
                then(Err("the world has failed".to_string()));
                return;
            };
            store.token_kind(&hash).when_complete(move |kind| {
                then(
                    kind.map(|(k, user)| Opens {
                        kind: match k {
                            TokenKind::None => Kind::None,
                            TokenKind::Session => Kind::Session,
                            TokenKind::Browser => Kind::Browser,
                        },
                        user,
                    })
                    .map_err(|e| e.to_string()),
                );
            });
        });
    }

    fn map_key(&self, id: i64, then: fastrsc_bot_transport::bot_transport::KeyThen) {
        self.with_store(move |store| match store {
            Some(store) => store.map_token_key(id).when_complete(move |key| then(key.map_err(|e| e.to_string()))),
            None => then(Err("the world has failed".to_string())),
        });
    }

    fn log_out(&self, c: Arc<dyn Connection>) {
        let log = self.log.clone();
        self.inbox.add(Item::Call(Box::new(move |server, failed| {
            if failed.is_some() {
                c.close();
                return;
            }
            if let Err(e) = server.log_out_session(c.ordinal()) {
                log.line(&format!("Error executing login executor run(): {e}"));
            }
        })));
    }

    fn log(&self, line: &str) {
        self.log.line(line);
    }

    fn client_version(&self) -> i32 {
        self.client_version
    }

    fn hosted_client_version(&self) -> i32 {
        self.hosted_client_version
    }

    fn idle_ms(&self) -> i32 {
        self.idle_ms
    }

    fn map_limits(&self) -> Vec<u8> {
        self.map_limits.clone()
    }

    fn on_game_thread(&self, r: Box<dyn FnOnce() + Send>) {
        self.inbox.add(Item::Hook(r));
    }

    fn online(&self, hash: i64) -> Option<Arc<dyn Connection>> {
        on_game_thread(|server, connections| Ok(server.online_session(hash).and_then(|s| connections.get(&s).cloned())))
            .flatten()
    }

    fn queue(&self, c: Arc<dyn Connection>, f: Frame) {
        on_game_thread(|server, _| server.received(to_engine(NetEventIn::Read(c, f))).map_err(|e| e.to_string()));
    }

    fn tls(&self) -> Option<Arc<rustls::ServerConfig>> {
        self.tls.as_ref().map(|t| t.get())
    }

    fn trusted_peer(&self, peer: IpAddr) -> bool {
        self.peers.trusts(peer)
    }
}

/// What the world tells its bot transport (`BotTransport.World`): its ticks, and its players' comings and goings to
/// its map controls.
struct Told {
    world: Arc<World>,
    controls: Arc<Mutex<MapControls>>,
    maps: Arc<MapLinks>,
}

impl BotWorld for Told {
    fn tick_started(&self) {
        self.world.tick_started();
    }

    fn at_tick(&self, tick: i64) {
        self.world.at_tick(tick as i32);
    }

    fn flush_point(&self, seats: &mut dyn crate::net::hosted_engine::TickHooks) {
        self.world.flush_point_with(&mut Seats(seats));
    }

    fn joined(&self, hash: i64) {
        with_controls(&self.controls, |c| c.joined(hash));
    }

    fn left(&self, hash: i64) {
        with_controls(&self.controls, |c| c.left(hash));
    }

    fn taken_over(&self, hash: i64, elsewhere: bool) {
        with_controls(&self.controls, |c| c.taken_over(hash, elsewhere));
    }

    fn map_session(&self, s: crate::social::map_session::MapSession) {
        self.maps.session(s);
    }
}

/// The game's answers for the world's hosted-family channels, as a hosted seat's tick asks them. D-hosted-family.
struct Seats<'a>(&'a mut dyn crate::net::hosted_engine::TickHooks);

impl fastrsc_bot_transport::Seats for Seats<'_> {
    fn self_of(&mut self, ordinal: u32, out: &mut [i32; 4]) -> bool {
        self.0.self_of(ordinal, out)
    }

    fn interests(&mut self, ordinal: u32, interests: i32) {
        self.0.interests(ordinal, interests);
    }

    fn free_slots(&mut self) -> i64 {
        self.0.free_slots()
    }
}

/// A transport and its map links, by realm and endpoint name.
type ByEndpoint = std::collections::HashMap<(String, Option<String>), (Arc<BotTransport>, Arc<MapLinks>)>;

/// Where a world publishes its endpoint, by name and port.
pub type LinkEndpoint = Arc<dyn Fn(&str, u16) -> Result<(), String> + Send + Sync>;

/// The bot transports of a process of many worlds (`BotTransport.Shared`, Worlds.java:60), and the WebSocket ports
/// their endpoints share. A realm's worlds that name the same endpoint (`fastrsc_websocket_name`), or none, share one
/// transport, so one link carries all of them; a world naming an endpoint of its own has a transport of its own. Its
/// endpoints are paths on the process's ports, so that every realm and world may share one port, or each take its own.
/// A deliberate deviation (design §2, D-bot-transport): a JVM's realm has one transport and one endpoint, a world
/// naming another warned of.
#[derive(Default)]
pub struct BotTransports {
    by_endpoint: Mutex<ByEndpoint>,
    web_sockets: Arc<fastrsc_bot_transport::WebSockets>,
}

impl BotTransports {
    pub fn new() -> Arc<BotTransports> {
        Arc::new(BotTransports::default())
    }

    /// The process's WebSocket ports, for whatever else serves paths beside the transports' endpoints.
    pub fn web_sockets(&self) -> &Arc<fastrsc_bot_transport::WebSockets> {
        &self.web_sockets
    }

    fn get(
        &self,
        realm: &str,
        endpoint: Option<&str>,
        make: impl FnOnce() -> Arc<BotTransport>,
    ) -> (Arc<BotTransport>, Arc<MapLinks>) {
        let mut by = self.by_endpoint.lock().unwrap_or_else(PoisonError::into_inner);
        by.entry((realm.to_string(), endpoint.map(str::to_string)))
            .or_insert_with(|| {
                let t = make();
                t.web_sockets(self.web_sockets.clone());
                let maps = MapLinks::install(&t);
                (t, maps)
            })
            .clone()
    }

    pub fn close(&self) {
        let all: Vec<_> = self.by_endpoint.lock().unwrap_or_else(PoisonError::into_inner).drain().collect();
        for (_, (t, _)) in all {
            t.close();
        }
    }

    /// The transports of `realm` closed, its worlds stopped, their endpoints taken off the process's ports: the next
    /// world of the realm makes its own.
    pub fn close_realm(&self, realm: &str) {
        let of: Vec<_> = {
            let mut by = self.by_endpoint.lock().unwrap_or_else(PoisonError::into_inner);
            let keys: Vec<_> = by.keys().filter(|(r, _)| r == realm).cloned().collect();
            keys.into_iter().filter_map(|k| by.remove(&k)).collect()
        };
        for (t, _) in of {
            t.close();
        }
    }
}

/// Where a world of a process of many shares its bot transport ([`BotTransports`], by its realm) and publishes its
/// endpoint's name for the website's world list (`WorldHost.linkEndpoint`).
#[derive(Clone)]
pub struct BotHost {
    pub transports: Arc<BotTransports>,
    pub realm: String,
    pub link_endpoint: LinkEndpoint,
}

/// The world's bot transport, started.
pub(super) struct BotLinks {
    pub transport: Arc<BotTransport>,
    /// Whether the transport is the world's own, closed with it; a shared one closes with its process.
    own: bool,
    host: Option<BotHost>,
    pub world: Arc<World>,
    pub maps: Arc<MapLinks>,
    inbox: Arc<Inbox<Item>>,
    /// The world's feed read onto the map hub, and its owner taps as the map links reach them; none without a feed.
    map_feed: Mutex<Option<MapFeed>>,
    taps: Arc<Mutex<Option<Arc<dyn Taps>>>>,
}

impl BotLinks {
    /// The transport of the world's realm, the world's own (a host of one world shares none), the world attached, its
    /// reads to `sink`, its ordinals from `ordinals`; the map links installed on it; the world told to tell it on its
    /// game thread; its links' totals read by the world's metrics.
    pub fn start(
        settings: &BotSettings,
        hooks: WorldHooks,
        sink: Sink,
        ordinals: Box<dyn Fn() -> u32 + Send + Sync>,
        public_only: bool,
        metrics: &WorldMetrics,
        host: Option<BotHost>,
    ) -> BotLinks {
        let inbox = hooks.inbox.clone();
        // GameServer.java:915: the transport's realm, which WELCOME names, is the host's.
        let realm = host.as_ref().map_or_else(|| metrics.realm().to_string(), |h| h.realm.clone());
        let make = || BotTransport::new(settings.clone(), &realm);
        let endpoint = settings.endpoint_name.as_deref().filter(|_| settings.endpoint_port != 0);
        let (transport, maps, own) = match &host {
            Some(h) => {
                let (t, maps) = h.transports.get(&h.realm, endpoint, make);
                (t, maps, false)
            }
            None => {
                let t = make();
                let maps = MapLinks::install(&t);
                (t, maps, true)
            }
        };
        let world = transport.attach(Arc::new(hooks), sink, ordinals);
        world.public_clients_only(public_only);
        let told = Told { world: world.clone(), controls: maps.controls(&world), maps: maps.clone() };
        inbox.add(Item::Call(Box::new(move |server, _| {
            told.at_tick(server.world.tick());
            server.world.bot_transport = Some(Box::new(told));
        })));
        let totals = Arc::downgrade(&transport);
        metrics.bot_links(Box::new(move || {
            totals.upgrade().map(|t| {
                let n = t.link_totals();
                LinkTotals {
                    links: n.links as i32,
                    channels: n.channels as i32,
                    channels_max: n.channels_max as i32,
                    opens_in_flight: n.opens_in_flight,
                    queue_peak_max: n.queue_peak_max as i64,
                    writing_nanos_max: n.writing_nanos_max,
                    since_write_nanos_max: n.since_write_nanos_max,
                    read_bytes: n.read_bytes as i64,
                    written_bytes: n.written_bytes as i64,
                }
            })
        }));
        BotLinks { transport, own, host, world, maps, inbox, map_feed: Mutex::new(None), taps: Arc::default() }
    }

    /// `listenEndpoint` (GameServer.java:877-902): the world's WebSocket endpoint, `/ws/<fastrsc_websocket_name>` on the
    /// process's `fastrsc_websocket_port`, opened or joined, and its name published for the website's world list. A
    /// host of one world publishes none: it has no world list to publish it to.
    pub fn listen_endpoint(
        &self,
        settings: &BotSettings,
        host: &HostSettings,
        tls: bool,
        log: &ServerLog,
    ) -> Result<(), String> {
        let t = &self.transport;
        let (Ok(port), Some(name)) = (u16::try_from(settings.endpoint_port), &settings.endpoint_name) else {
            return Ok(());
        };
        if port == 0 {
            return Ok(());
        }
        let was = t.endpoint_port(name);
        let peers: Arc<dyn TrustedPeers> = Arc::new(host.client_addresses.clone());
        let took = t
            .listen_web_socket(host.bind_address, port, name, peers, &host.client_addresses.headers, &host.ws_origins)
            .map_err(|e| format!("the WebSocket endpoint on port {port} cannot be opened: {e}"))?;
        if was.is_none() {
            log.line(&format!(
                "the WebSocket endpoint {} listens on port {took}{}",
                BotSettings::endpoint_path(name),
                if tls { "" } else { ", in the clear alone" }
            ));
        }
        match &self.host {
            Some(h) => (h.link_endpoint)(name, took),
            None => Ok(()),
        }
    }

    /// The world on the JVM's map links (GameServer.java:712-721): its feed read onto the map hub (`MapFeed`), its
    /// owner taps (`OwnTaps`) the server's to run at each tick's cleanup and the links' to ask, the hosted bots the
    /// links watch, and what watches the owners' bots for their pages (`WorldHost.hostedOwners`). None of it without a feed, as a Java world without one serves no map.
    pub fn feed_the_map(
        &self,
        feed: Option<&Arc<WorldFeed>>,
        number: i32,
        engine: Option<&Arc<EngineLinks>>,
        owners: Option<&HostedOwners>,
        log: &Arc<ServerLog>,
    ) {
        let Some(feed) = feed else { return };
        let line = log.clone();
        let map_feed =
            MapFeed::new(feed.clone(), number, self.maps.hub().clone(), Arc::new(move |l: &str| line.line(l)));
        *self.map_feed.lock().unwrap_or_else(PoisonError::into_inner) = Some(map_feed);
        // The taps hold the game thread's state: they are made there, ahead of any tick.
        let (maps, tapped) = (self.maps.clone(), self.taps.clone());
        self.inbox.add(Item::Call(Box::new(move |server, _| {
            let own = OwnTaps::new(number);
            let taps = own.taps();
            server.own_taps = Some(own);
            maps.tap(taps.clone());
            *tapped.lock().unwrap_or_else(PoisonError::into_inner) = Some(taps);
        })));
        if let Some(links) = engine {
            self.maps.bots(links.watch().clone());
        }
        let line = log.clone();
        let made: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |l: &str| line.line(l));
        self.maps.owners(|| owners.and_then(|o| o(made)));
    }

    /// GameServer.java:720: the memory the map links ask, read and written through the world's store, once the host
    /// has attached it; a world without a feed or without hosted engine links has none to ask.
    pub fn store_attached(&self, engine: Option<&Arc<EngineLinks>>, store: Arc<dyn CharacterStore>) {
        if let Some(links) = engine
            && self.taps.lock().unwrap_or_else(PoisonError::into_inner).is_some()
        {
            self.maps.memory(links.memory(store));
        }
    }

    /// `bot_transport_port` (GameServer.java:722-732): the links over TCP.
    pub fn listen(
        &self,
        settings: &BotSettings,
        bind: Option<IpAddr>,
        tls: bool,
        log: &ServerLog,
    ) -> Result<(), String> {
        if settings.port == 0 {
            return Ok(());
        }
        let port = u16::try_from(settings.port).map_err(|_| format!("bot_transport_port {}", settings.port))?;
        let was = self.transport.port();
        let bots = self.transport.listen(bind, port).map_err(|e| format!("the bot transport's port {port}: {e}"))?;
        if was.is_none() {
            log.line(&format!(
                "the bot transport listens on port {bots}{}",
                if tls { "" } else { ", in the clear from loopback alone" }
            ));
        } else if bots != port {
            log.line(&format!(
                "WARNING the JVM's bot transport listens on port {bots}, for every world of its realm: this world's \
                 bot_transport_port {port} is not opened"
            ));
        }
        Ok(())
    }

    /// `stop` (GameServer.java:4118-4148): the world's channels closed, then the transport, its links and its ports;
    /// the map feed stopped, and the owner taps, which the server closes as it stops, untapped.
    pub fn close(&self) {
        self.world.close();
        if self.own {
            self.transport.close();
        }
        if let Some(mut feed) = self.map_feed.lock().unwrap_or_else(PoisonError::into_inner).take() {
            feed.close();
        }
        if let Some(taps) = self.taps.lock().unwrap_or_else(PoisonError::into_inner).take() {
            self.maps.untap(&taps);
        }
    }
}
