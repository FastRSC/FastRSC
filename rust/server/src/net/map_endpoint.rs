//! `MapEndpoint` (server's test fixture MapEndpoint.java): a JVM's WebSocket endpoint that serves map links alone
//! (docs/2026-11-24-world-map.md §7), for a test of the pages and the links that read it. A bot transport of its realm
//! on loopback, its endpoint `/ws/<name>`, its worlds' rows fed by the test frame by frame ([`MapEndpoint::publish`])
//! or from a JSON-lines feed such as the web module's `e2e/fakes.py` ([`MapEndpoint::read`]), whose watch the hub's is
//! passed on to. Tokens are checked with the keys `keys` gives by id.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use fastrsc_bot_transport::bot_transport::KeyThen;
use fastrsc_bot_transport::session::{Kind, Opens};
use fastrsc_bot_transport::{BotSettings, BotTransport, Hooks, WebSockets};
use fastrsc_map::feed_world::{Asker, FeedWorld};
use fastrsc_map::json::Node;
use fastrsc_map::map_hub::MapHub;
use fastrsc_net::event::Connection;
use fastrsc_net::trusted::TrustedPeers;

use crate::net::map_links::MapLinks;

/// A map token key's secret by id, to `then`: none for a key there is not, an error where it cannot be read.
pub type Keys = dyn Fn(i64, KeyThen) + Send + Sync;
/// Where the transport's lines go.
pub type Log = Arc<dyn Fn(&str) + Send + Sync>;

/// How long a feed that ended or could not be reached waits before it is read again (MapEndpoint.java:184).
const AGAIN: Duration = Duration::from_millis(500);

/// The endpoint's hooks (MapEndpoint.java:55-109): world 0, no config frame, no reattach, every login token unknown,
/// a log-out a close, its own thread the game thread, no one online, the keys by id, no TLS, no trusted peer.
struct EndpointHooks {
    keys: Arc<Keys>,
    log: Log,
}

impl Hooks for EndpointHooks {
    fn world(&self) -> i32 {
        0
    }
    fn config_frame(&self) -> Vec<u8> {
        Vec::new()
    }
    fn reattach(&self, _c: Arc<dyn Connection>, done: Box<dyn FnOnce(bool) + Send>) {
        done(false);
    }
    fn token_kind(&self, _hash: &[u8], then: Box<dyn FnOnce(Result<Opens, String>) + Send>) {
        then(Ok(Opens::of(Kind::None)));
    }
    fn log_out(&self, c: Arc<dyn Connection>) {
        c.close();
    }
    fn log(&self, line: &str) {
        (self.log)(line);
    }
    fn client_version(&self) -> i32 {
        10009
    }
    fn idle_ms(&self) -> i32 {
        300_000
    }
    fn map_limits(&self) -> Vec<u8> {
        Vec::new()
    }
    fn on_game_thread(&self, r: Box<dyn FnOnce() + Send>) {
        r();
    }
    fn online(&self, _hash: i64) -> Option<Arc<dyn Connection>> {
        None
    }
    fn queue(&self, _c: Arc<dyn Connection>, _f: fastrsc_net::frame::Frame) {}
    fn map_key(&self, id: i64, then: KeyThen) {
        (self.keys)(id, then);
    }
    fn tls(&self) -> Option<Arc<rustls::ServerConfig>> {
        None
    }
    fn trusted_peer(&self, _peer: IpAddr) -> bool {
        false
    }
}

/// Where an endpoint listens: a port of its own, or the path of a port `sockets` has open on loopback.
pub enum Port {
    Own,
    Shared(Arc<WebSockets>, u16),
}

/// A feed being read: stopped at the endpoint's close, its socket shut so that a read waiting on it ends.
#[derive(Default)]
struct Feed {
    stopped: AtomicBool,
    socket: Mutex<Option<TcpStream>>,
}

pub struct MapEndpoint {
    transport: Arc<BotTransport>,
    maps: Arc<MapLinks>,
    port: u16,
    feeds: Mutex<Vec<Arc<Feed>>>,
}

impl MapEndpoint {
    /// `realm`'s endpoint `/ws/<name>` (the worlds table's `link`), on a port of its own.
    pub fn new(realm: &str, name: &str, keys: Arc<Keys>, log: Log) -> io::Result<MapEndpoint> {
        MapEndpoint::open(realm, name, keys, log, Arc::new(fastrsc_net::trusted::NoPeers), &[], Port::Own)
    }

    /// An endpoint that takes `peers`' word on who a link's client is, from the request headers named `headers`
    /// (MapEndpoint.java:52-111), on `port`.
    pub fn open(
        realm: &str,
        name: &str,
        keys: Arc<Keys>,
        log: Log,
        peers: Arc<dyn TrustedPeers>,
        headers: &[String],
        port: Port,
    ) -> io::Result<MapEndpoint> {
        let transport = BotTransport::new(BotSettings::off(), realm);
        transport.attach(Arc::new(EndpointHooks { keys, log }), Arc::new(|_| {}), Box::new(|| 0));
        let at = match port {
            Port::Own => 0,
            Port::Shared(sockets, at) => {
                transport.web_sockets(sockets);
                at
            }
        };
        let maps = MapLinks::install(&transport);
        let port =
            match transport.listen_web_socket(Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), at, name, peers, headers, &[]) {
                Ok(p) => p,
                Err(e) => {
                    transport.close();
                    return Err(e);
                }
            };
        Ok(MapEndpoint { transport, maps, port, feeds: Mutex::new(Vec::new()) })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The endpoint's map links.
    pub fn maps(&self) -> &Arc<MapLinks> {
        &self.maps
    }

    /// The endpoint's map hub, which its worlds' frames are published to.
    pub fn hub(&self) -> &Arc<MapHub> {
        self.maps.hub()
    }

    /// World `number`, from now on on the map: its rows as the test publishes them.
    pub fn world(&self, number: i32) {
        self.maps.attach(FeedWorld::new(number));
    }

    /// `frame`, a feed frame as JSON, applied to world `number` and sent to its viewers; an error for a frame the
    /// world refuses or one of no world here.
    pub fn publish(&self, number: i32, frame: &Node) -> Result<(), String> {
        publish(self.hub(), number, frame)
    }

    /// World `number` from now on read from the JSON-lines feed at `feed` (`GET /v1/feed`), the players its viewers
    /// inspect watched there (`PUT /v1/feed/watch`); read again half a second after it ends or cannot be reached, until
    /// the endpoint is closed (MapEndpoint.java:159-192).
    pub fn read(&self, number: i32, feed: SocketAddr) {
        self.world(number);
        let f = Arc::new(Feed::default());
        self.feeds.lock().unwrap_or_else(PoisonError::into_inner).push(f.clone());
        let hub = self.hub().clone();
        let started = std::thread::Builder::new().name(format!("map endpoint feed {number}")).spawn(move || {
            while !f.stopped.load(Ordering::SeqCst) {
                // The feed down: read again.
                let _ = read_once(&hub, number, feed, &f);
                let _ = hub.lost(number);
                std::thread::sleep(AGAIN);
            }
        });
        if let Err(e) = started {
            panic!("a feed's thread: {e}");
        }
    }
}

impl Drop for MapEndpoint {
    fn drop(&mut self) {
        for f in self.feeds.lock().unwrap_or_else(PoisonError::into_inner).drain(..) {
            f.stopped.store(true, Ordering::SeqCst);
            if let Some(s) = f.socket.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
        self.transport.close();
    }
}

fn publish(hub: &MapHub, number: i32, frame: &Node) -> Result<(), String> {
    hub.apply_json(number, frame, crate::net::map_links::epoch_ms()).map_err(|e| match e {
        Ok(bad) => format!("{bad:?}"),
        Err(failed) => format!("{failed:?}"),
    })
}

/// One read of the feed, to its end: its frames published to world `number`, its watch asked as the hub's changes.
fn read_once(hub: &Arc<MapHub>, number: i32, feed: SocketAddr, f: &Feed) -> io::Result<()> {
    let mut s = TcpStream::connect(feed)?;
    *f.socket.lock().unwrap_or_else(PoisonError::into_inner) = Some(s.try_clone()?);
    if f.stopped.load(Ordering::SeqCst) {
        return Ok(());
    }
    write!(s, "GET /v1/feed HTTP/1.1\r\nHost: {feed}\r\nConnection: close\r\n\r\n")?;
    let mut r = BufReader::new(s);
    let mut reader = String::new();
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("Feed-Reader")
        {
            reader = value.trim().to_string();
        }
    }
    let ask: Asker = Arc::new(move |keys: &[i64]| {
        let players = keys.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let body = format!("{{\"reader\":\"{reader}\",\"players\":[{players}]}}");
        std::thread::spawn(move || {
            let _ = put(feed, "/v1/feed/watch", &body);
        });
    });
    let watched = hub.with_world(number, |w| {
        w.ask_with(ask.clone());
        w.watched().to_vec()
    });
    ask(&watched.unwrap_or_default());
    for line in r.lines() {
        let line = line?;
        if let Ok(frame) = Node::parse(&line) {
            let _ = publish(hub, number, &frame);
        }
    }
    Ok(())
}

/// `PUT path` with `body` as JSON, its answer read and let go.
fn put(to: SocketAddr, path: &str, body: &str) -> io::Result<()> {
    let mut s = TcpStream::connect(to)?;
    write!(
        s,
        "PUT {path} HTTP/1.1\r\nHost: {to}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    let mut sink = Vec::new();
    s.read_to_end(&mut sink)?;
    Ok(())
}
