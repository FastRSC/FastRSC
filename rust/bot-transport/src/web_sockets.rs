//! The process's WebSocket ports. Each serves the paths routed to it ([`Routes`]): the bot transports' endpoints
//! (`/ws/<fastrsc_websocket_name>`) and any other service's. One port for the process, a port a realm and a port a
//! world are each only a configuration: the realms' and the worlds' `fastrsc_websocket_port`s, the same or not.

use crate::Locked;
use fastrsc_net::Log;
use fastrsc_net::event::Transport;
use fastrsc_net::socket::{SocketTransport, TlsSupplier, WebSocketWire};
use fastrsc_net::trusted::TrustedPeers;
use fastrsc_net::ws::{HttpService, Options, Route, Routes};
use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, Weak};

/// One open port and the paths it serves. It closes once the last holder lets it go.
pub struct Listener {
    sockets: SocketTransport,
    routes: Arc<Routes>,
    port: u16,
    address: Option<IpAddr>,
}

impl Listener {
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Serves `path` by `route`; refused for a path the port serves already.
    pub fn route(&self, path: &str, route: Route) -> Result<(), String> {
        self.routes.add(path, route).map_err(|e| format!("{e} on port {}", self.port))
    }

    pub fn unroute(&self, path: &str) {
        self.routes.remove(path);
    }

    /// Hands each plain request (no WebSocket upgrade) whose path starts with `prefix` to `service`, with its
    /// connection and the bytes read of it, once the listener has read its head within its limits and time; refused for
    /// a prefix served already. Any other plain request is answered as before: a 200 with no body, then a close.
    pub fn route_http(&self, prefix: &str, service: Arc<dyn HttpService>) -> Result<(), String> {
        self.routes.add_http(prefix, service).map_err(|e| format!("{e} on port {}", self.port))
    }

    pub fn unroute_http(&self, prefix: &str) {
        self.routes.remove_http(prefix);
    }

    /// The paths it serves, sorted.
    pub fn paths(&self) -> Vec<String> {
        self.routes.paths()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.sockets.close();
    }
}

/// What a port is opened with. The first opener's hold for every path of the port: its address, its certificate, the
/// proxies it trusts and the headers that name a client behind them, the origins a browser's upgrade is taken from.
pub struct Opening {
    pub address: Option<IpAddr>,
    pub port: u16,
    pub tls: TlsSupplier,
    pub peers: Arc<dyn TrustedPeers>,
    pub headers: Vec<String>,
    pub origins: Vec<String>,
    pub log: Log,
}

/// The process's open WebSocket ports, by number.
#[derive(Default)]
pub struct WebSockets {
    by_port: Mutex<HashMap<u16, Weak<Listener>>>,
    /// The prefixes every port awaits a service for ([`WebSockets::await_http`]).
    awaited: Mutex<Vec<String>>,
}

impl WebSockets {
    pub fn new() -> Arc<WebSockets> {
        Arc::new(WebSockets::default())
    }

    /// Each port, open now or opened later, answers the plain requests under `prefixes` with a 503 no cache keeps
    /// while no service serves them there ([`Routes::await_http`]): a port opens with the first endpoint on it, before
    /// the services routed beside the endpoints are made.
    pub fn await_http(&self, prefixes: &[&str]) {
        let by_port = self.by_port.locked();
        let mut awaited = self.awaited.locked();
        for p in prefixes {
            if !awaited.iter().any(|a| a == p) {
                awaited.push(p.to_string());
            }
            for l in by_port.values().filter_map(Weak::upgrade) {
                l.routes.await_http(p);
            }
        }
    }

    /// The port `o` names: the process's listener there when one is open, else one opened now. Port 0 opens one on
    /// a free port. A port open on another address is refused.
    pub fn listen(&self, o: Opening) -> io::Result<Arc<Listener>> {
        let mut by_port = self.by_port.locked();
        by_port.retain(|_, l| l.strong_count() > 0);
        if o.port != 0
            && let Some(l) = by_port.get(&o.port).and_then(Weak::upgrade)
        {
            if l.address != o.address {
                return Err(io::Error::other(format!(
                    "port {} is open on {} already, not {}",
                    o.port,
                    l.address.map_or("every interface".into(), |a| a.to_string()),
                    o.address.map_or("every interface".into(), |a| a.to_string())
                )));
            }
            return Ok(l);
        }
        let sockets = SocketTransport::new(false, o.log);
        sockets.trust(o.peers);
        sockets.bind_to(o.address);
        let routes = Arc::new(Routes::default());
        for p in self.awaited.locked().iter() {
            routes.await_http(p);
        }
        let mut options = Options::new("/", &[], &[]);
        options.kept_headers = o.headers.iter().map(|h| fastrsc_java::string::to_lower_case(h)).collect();
        options.origins = o.origins.iter().map(|h| fastrsc_java::string::to_lower_case(h)).collect();
        options.routes = Some(routes.clone());
        let port = sockets.listen(o.port, WebSocketWire::new(o.tls, options))?;
        let l = Arc::new(Listener { sockets, routes, port, address: o.address });
        by_port.insert(port, Arc::downgrade(&l));
        Ok(l)
    }

    /// The listener open on `port`, if any.
    pub fn on(&self, port: u16) -> Option<Arc<Listener>> {
        self.by_port.locked().get(&port).and_then(Weak::upgrade)
    }

    /// The listeners open, by port.
    pub fn open(&self) -> Vec<Arc<Listener>> {
        let mut open: Vec<_> = self.by_port.locked().values().filter_map(Weak::upgrade).collect();
        open.sort_by_key(|l| l.port);
        open
    }
}
