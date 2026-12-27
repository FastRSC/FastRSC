//! The HTTP upgrade: a request's head read out of what the socket has given so far, and the answer to it, 101 and the
//! upgrade or one of the refusals, after which the connection closes.

use super::deflate::Deflate;
use super::{BOT_SUBPROTOCOL, MAP_SUBPROTOCOL};
use base64::Engine;
use fastrsc_java::string as jstr;
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `HttpServerCodec`'s header limits: an initial line of 4096, headers of 8192.
const MAX_HEAD: usize = 4096 + 8192;
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// A count of permits, each held by one link's compressor.
pub struct Permits {
    free: AtomicUsize,
}

impl Permits {
    pub fn new(permits: usize) -> Permits {
        Permits { free: AtomicUsize::new(permits) }
    }

    pub fn try_acquire(&self) -> bool {
        self.free.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok()
    }

    pub fn release(&self) {
        self.free.fetch_add(1, Ordering::SeqCst);
    }

    pub fn available(&self) -> usize {
        self.free.load(Ordering::SeqCst)
    }
}

/// What a deployment sets of the upgrade.
#[derive(Clone)]
pub struct Options {
    /// The request path it is served on, any case; upstream's is `/`.
    pub path: String,
    /// The headers, by lower-case name, each connection keeps for [`crate::trusted::TrustedPeers`]; the rest are let
    /// go after the upgrade.
    pub kept_headers: BTreeSet<String>,
    /// The `Origin`s, lower case, a browser's upgrade is taken from; none for any.
    pub origins: BTreeSet<String>,
    /// The subprotocol `fastrsc-bot.1` is offered, its links the bot transport's (docs/bot-transport.md §3.1),
    /// a deliberate deviation (design §2, D-bot-transport).
    pub bot_transport: bool,
    /// An upgrade that does not ask for `fastrsc-bot.1` is refused: the game's own WebSocket wire is not served
    /// (`upstream_websocket: false`), a deliberate deviation (design §2, D-ws-bot-links-only).
    pub bot_links_only: bool,
    /// A permit for each bot link granted `permessage-deflate`, held until its compressor is let go
    /// (`bot_transport_max_deflate_links`, every port of the transport's sharing one); none grants it to no bot link.
    /// A deliberate deviation (design §2, D-browser-link).
    pub bot_deflates: Option<Arc<Permits>>,
    /// The paths the port serves, each its own service ([`Routes`]): `path`, `bot_transport`, `bot_links_only` and
    /// `bot_deflates` are then each route's own. None serves `path` alone.
    pub routes: Option<Arc<Routes>>,
}

/// What one path of a port serves: the WebSockets that ask for one of its subprotocols, opened as bot links are (the
/// strict request, `permessage-deflate` while a permit is free), each handed to its taker.
pub struct Route {
    /// The subprotocols it takes, the first a client offers of them settled on; the bot transport's
    /// ([`super::BOT_SUBPROTOCOL`], [`super::MAP_SUBPROTOCOL`]) as its own port takes them.
    pub subprotocols: Vec<String>,
    /// As [`Options::bot_deflates`], for this route's links.
    pub deflates: Option<Arc<Permits>>,
    pub links: Arc<dyn crate::socket::BotLinks>,
}

impl Route {
    /// The bot transport's: its links and its map links, to `links`.
    pub fn bot_transport(deflates: Option<Arc<Permits>>, links: Arc<dyn crate::socket::BotLinks>) -> Route {
        Route { subprotocols: vec![BOT_SUBPROTOCOL.into(), MAP_SUBPROTOCOL.into()], deflates, links }
    }

    fn transport(&self) -> bool {
        self.subprotocols.iter().all(|p| super::transport_link(Some(p)))
    }

    /// The subprotocol of the route's that `protocols` offers: a bot link's before a map link's on the transport's
    /// route, else the client's first.
    fn offered(&self, protocols: &str) -> Option<String> {
        if self.transport() {
            return offered(protocols).filter(|p| self.subprotocols.iter().any(|s| s == p)).map(str::to_string);
        }
        split(protocols, ',')
            .iter()
            .map(|p| jstr::trim(p))
            .find(|p| self.subprotocols.iter().any(|s| s == p))
            .map(str::to_string)
    }
}

/// A connection handed to an [`HttpService`]: the accepted socket, its TLS ended where it had any, read and written
/// blocking.
pub trait HttpConn: std::io::Read + std::io::Write + Send {
    /// How long a read waits before it fails with `TimedOut` or `WouldBlock`; none waits for ever.
    fn set_read_timeout(&mut self, timeout: Option<std::time::Duration>) -> std::io::Result<()>;
    /// How long a write waits for the peer to take its bytes before it fails; none waits for ever.
    fn set_write_timeout(&mut self, timeout: Option<std::time::Duration>) -> std::io::Result<()>;
    /// Ends the sending side, what was written sent first.
    fn shutdown_write(&mut self) -> std::io::Result<()>;
    fn local_addr(&self) -> Option<std::net::SocketAddr>;
    /// The connection's own peer, before any proxy's header names a client.
    fn peer_addr(&self) -> Option<std::net::SocketAddr>;
}

/// A plain HTTP service behind a routed port: each request that is no WebSocket upgrade, whose path starts with the
/// service's prefix, is handed to it with its connection, which it keeps from then on (its keep-alive included).
pub trait HttpService: Send + Sync {
    /// Serves `conn`, on a thread of its own that it may block; `head` is every byte read of it already, the first
    /// request's head and whatever came behind it.
    fn serve(&self, conn: Box<dyn HttpConn>, head: Vec<u8>);
}

/// The paths one port serves, any case, each to its own [`Route`]: several bot transports, and other services, behind
/// one port; and the path prefixes whose plain requests go to an [`HttpService`]. Both come and go while the port is
/// open.
#[derive(Default)]
pub struct Routes {
    by_path: std::sync::RwLock<std::collections::HashMap<String, Arc<Route>>>,
    /// Prefix and service, longest prefix first.
    http: std::sync::RwLock<Vec<(String, Arc<dyn HttpService>)>>,
    /// The prefixes whose service is to come ([`Routes::await_http`]).
    awaited: std::sync::RwLock<Vec<String>>,
}

/// The answer to a plain request under an awaited prefix with no service yet: an error no cache keeps, so that no
/// cache in front of the port holds an empty answer for the list the service gives once it is there.
pub const STARTING: &str =
    "HTTP/1.1 503 Service Unavailable\r\ncache-control: no-store\r\nretry-after: 1\r\ncontent-length: 0\r\n\r\n";

impl Routes {
    /// Serves `path` by `route`; refused for a path served already.
    pub fn add(&self, path: &str, route: Route) -> Result<(), String> {
        let mut by_path = self.by_path.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        let key = jstr::to_lower_case(path);
        if by_path.contains_key(&key) {
            return Err(format!("the path {path} is served already"));
        }
        by_path.insert(key, Arc::new(route));
        Ok(())
    }

    /// Stops serving `path`; whether any path or prefix is left.
    pub fn remove(&self, path: &str) -> bool {
        self.by_path.write().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&jstr::to_lower_case(path));
        self.any()
    }

    /// Hands the plain requests whose path starts with `prefix` (as sent, case kept) to `service`; refused for a prefix
    /// served already. Of prefixes that both match, the longer one serves.
    pub fn add_http(&self, prefix: &str, service: Arc<dyn HttpService>) -> Result<(), String> {
        if !prefix.starts_with('/') {
            return Err(format!("the prefix {prefix} is no path"));
        }
        let mut http = self.http.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        if http.iter().any(|(p, _)| p == prefix) {
            return Err(format!("the prefix {prefix} is served already"));
        }
        http.push((prefix.to_string(), service));
        http.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
        Ok(())
    }

    /// Stops handing `prefix`'s requests on; whether any path or prefix is left.
    pub fn remove_http(&self, prefix: &str) -> bool {
        self.http.write().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|(p, _)| p != prefix);
        self.any()
    }

    /// The service of the longest prefix `uri`'s path starts with.
    pub fn http_for(&self, uri: &str) -> Option<Arc<dyn HttpService>> {
        let http = self.http.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        http.iter().find(|(p, _)| uri.starts_with(p.as_str())).map(|(_, s)| s.clone())
    }

    /// Answers the plain requests under `prefix` with [`STARTING`] while no service serves them: before
    /// [`Routes::add_http`] routes one there, and after [`Routes::remove_http`] takes it away.
    pub fn await_http(&self, prefix: &str) {
        let mut awaited = self.awaited.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !awaited.iter().any(|p| p == prefix) {
            awaited.push(prefix.to_string());
        }
    }

    /// Whether `uri`'s path starts with an awaited prefix.
    pub fn awaits_http(&self, uri: &str) -> bool {
        self.awaited
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|p| uri.starts_with(p.as_str()))
    }

    fn any(&self) -> bool {
        !self.by_path.read().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty()
            || !self.http.read().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty()
    }

    pub fn get(&self, path: &str) -> Option<Arc<Route>> {
        self.by_path.read().unwrap_or_else(std::sync::PoisonError::into_inner).get(&jstr::to_lower_case(path)).cloned()
    }

    /// The paths served, sorted.
    pub fn paths(&self) -> Vec<String> {
        let mut paths: Vec<String> =
            self.by_path.read().unwrap_or_else(std::sync::PoisonError::into_inner).keys().cloned().collect();
        paths.sort();
        paths
    }
}

impl Options {
    /// Upstream's: served on `/`, from any origin, no header kept.
    pub fn upstream() -> Options {
        Options::new("/", &[], &[])
    }

    pub fn new(path: &str, kept_headers: &[&str], origins: &[&str]) -> Options {
        Options {
            path: path.to_string(),
            kept_headers: kept_headers.iter().map(|h| jstr::to_lower_case(h)).collect(),
            origins: origins.iter().map(|o| jstr::to_lower_case(o)).collect(),
            bot_transport: false,
            bot_links_only: false,
            bot_deflates: None,
            routes: None,
        }
    }
}

/// What a WebSocket's opening said of its client: whether it came over TLS, and its User-Agent, Origin and
/// X-Forwarded-For headers as sent (none where absent), for the login history; and the headers that name a client
/// ([`crate::trusted::TrustedPeers`]), by lower-case name, a repeated one's values joined by commas, which only a
/// trusted proxy's connection is read by.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Handshake {
    pub tls: bool,
    pub user_agent: Option<String>,
    pub origin: Option<String>,
    pub forwarded_for: Option<String>,
    pub headers: BTreeMap<String, String>,
}

/// What the handshake settled, and what its request said of the client.
pub struct Upgraded {
    pub deflate: Option<Deflate>,
    pub said: Handshake,
    pub subprotocol: Option<String>,
    /// The route of [`Options::routes`] it came by; none on a port of one path.
    pub route: Option<Arc<Route>>,
}

/// How far a request's head has been read.
pub enum Head {
    /// More bytes are needed.
    Incomplete,
    /// Past the codec's limits, or the stream ended inside it.
    None,
    /// Its lines up to the blank one, and how many of the bytes given they took: the frames follow them.
    Lines { lines: Vec<String>, used: usize },
}

/// A request's head out of `buf`, everything read so far; `ended` whether the stream has ended. Bytes are ISO-8859-1.
pub fn head(buf: &[u8], ended: bool) -> Head {
    HeadReader::new().more(buf, ended)
}

/// A request's head read as the socket gives it, each byte looked at once however the bytes arrive.
#[derive(Default)]
pub struct HeadReader {
    lines: Vec<String>,
    /// Where the line being read starts.
    from: usize,
    /// The bytes looked at so far.
    scanned: usize,
}

impl HeadReader {
    pub fn new() -> HeadReader {
        HeadReader::default()
    }

    /// [`head`] of `buf`, everything read so far, which starts with every byte earlier calls were given.
    pub fn more(&mut self, buf: &[u8], ended: bool) -> Head {
        while self.scanned < buf.len() {
            let i = self.scanned;
            if i + 1 > MAX_HEAD {
                return Head::None;
            }
            self.scanned += 1;
            if buf[i] == b'\n' {
                let mut line = &buf[self.from..i];
                if line.last() == Some(&b'\r') {
                    line = &line[..line.len() - 1];
                }
                self.from = i + 1;
                if line.is_empty() {
                    if self.lines.is_empty() {
                        continue;
                    }
                    return Head::Lines { lines: std::mem::take(&mut self.lines), used: i + 1 };
                }
                self.lines.push(line.iter().map(|c| *c as char).collect());
            }
        }
        if ended { Head::None } else { Head::Incomplete }
    }
}

/// The answer to a request.
pub enum Answer {
    /// 101: the bytes to send, and the link's terms.
    Upgraded { response: Vec<u8>, upgraded: Upgraded },
    /// A refusal to send, after which the connection closes.
    Refused { response: Vec<u8> },
    /// The connection closes with no answer.
    Dropped,
    /// A plain request on a routed port, its connection to go to `service` as it is, unanswered.
    Http { service: Arc<dyn HttpService> },
}

fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}

fn refused(response: &str) -> Answer {
    Answer::Refused { response: latin1(response) }
}

fn forbidden(message: &str) -> Answer {
    refused(&format!("HTTP/1.1 403 Forbidden\r\ncontent-length: {}\r\n\r\n{}", message.chars().count(), message))
}

/// `s` cut at each `sep` as Java's `String.split` cuts it: the empty strings at the end left out, a string with no
/// `sep` whole.
fn split(s: &str, sep: char) -> Vec<&str> {
    let mut parts: Vec<&str> = s.split(sep).collect();
    if parts.len() > 1 {
        while parts.last() == Some(&"") {
            parts.pop();
        }
    }
    parts
}

/// Whether a request's header lines ask for a WebSocket: an `Upgrade` header naming `websocket`.
fn asks_upgrade(headers: &[String]) -> bool {
    headers.iter().any(|line| {
        line.find(':').filter(|c| *c > 0).is_some_and(|colon| {
            jstr::equals_ignore_case(jstr::trim(&line[..colon]), "upgrade")
                && split(&line[colon + 1..], ',').iter().any(|v| jstr::equals_ignore_case(jstr::trim(v), "websocket"))
        })
    })
}

/// Answers the request whose head is `lines`; none for a head past the codec's limits, a bad request, whose URI Netty
/// gives as `/bad-request`, so it is answered as any other path is.
pub fn upgrade(options: &Options, lines: Option<&[String]>, tls: bool) -> Answer {
    let request = lines.and_then(|l| l.first()).map(|l| split(l, ' ')).filter(|r| r.len() == 3);
    let (Some(request), Some(lines)) = (request, lines) else {
        return refused("HTTP/1.1 200 OK\r\n\r\n");
    };
    let (method, uri, version) = (request[0], request[1], request[2]);
    // HttpRequestHandler.java:18-28: any other path is a 200 with no body, then a close.
    if let Some(routes) = options.routes.as_ref().filter(|_| !asks_upgrade(&lines[1..])) {
        if let Some(service) = routes.http_for(uri) {
            return Answer::Http { service };
        }
        if routes.awaits_http(uri) {
            return refused(STARTING);
        }
    }
    let route = match &options.routes {
        // A routed port's is kept by no cache: a cache in front of it would hold it for whatever the path serves later.
        Some(routes) => match routes.get(uri) {
            Some(route) => Some(route),
            None => return refused(&format!("{} 200 OK\r\ncache-control: no-store\r\n\r\n", version)),
        },
        None if !jstr::equals_ignore_case(&options.path, uri) => {
            return refused(&format!("{} 200 OK\r\n\r\n", version));
        }
        None => None,
    };
    // In the order first sent.
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in &lines[1..] {
        if let Some(colon) = line.find(':').filter(|c| *c > 0) {
            let name = jstr::to_lower_case(jstr::trim(&line[..colon]));
            let value = jstr::trim(&line[colon + 1..]);
            match headers.iter_mut().find(|(n, _)| *n == name) {
                Some((_, v)) => {
                    v.push(',');
                    v.push_str(value);
                }
                None => headers.push((name, value.to_string())),
            }
        }
    }
    let header = |name: &str| headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    if method != "GET" {
        return refused("HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n");
    }
    let protocols = header("sec-websocket-protocol");
    let transport: Option<String> = match &route {
        Some(r) => protocols.and_then(|p| r.offered(p)),
        None => protocols.filter(|_| options.bot_transport).and_then(offered).map(str::to_string),
    };
    let transport = transport.as_deref();
    let bot = transport.is_some();
    let map = transport == Some(MAP_SUBPROTOCOL);
    if !bot && (options.bot_links_only || route.is_some()) {
        let taken = match &route {
            Some(r) => r.subprotocols.join(" and "),
            None => format!("{} and {}", BOT_SUBPROTOCOL, MAP_SUBPROTOCOL),
        };
        return forbidden(&format!("this port takes the subprotocols {taken} alone"));
    }
    if map && tls {
        return forbidden("map links are served plain: through a proxy that ends TLS, or from loopback");
    }
    let ws_version = header("sec-websocket-version");
    if !matches!(ws_version, Some("13")) && !(!bot && matches!(ws_version, Some("8") | Some("7"))) {
        return refused("HTTP/1.1 426 Upgrade Required\r\nsec-websocket-version: 13\r\ncontent-length: 0\r\n\r\n");
    }
    // A browser always names the page it runs on; another client may name none, and could name any.
    let origin = header("origin");
    if !options.origins.is_empty() && origin.is_some_and(|o| !options.origins.contains(&jstr::to_lower_case(o))) {
        return refused("HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\n\r\n");
    }
    let key = header("sec-websocket-key");
    let bad = match key {
        None => Some("missing key"),
        Some(key) if bot => strict_request(&header, key),
        Some(_) => None,
    };
    let Some(key) = key.filter(|_| bad.is_none()) else {
        let message = format!("not a WebSocket request: {}", bad.unwrap_or_default());
        return refused(&format!("HTTP/1.1 400 Bad Request\r\ncontent-length: {}\r\n\r\n{}", message.len(), message));
    };
    let mut response =
        String::from("HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: upgrade\r\n");
    response.push_str(&format!("sec-websocket-accept: {}\r\n", accept(key)));
    let mut subprotocol = transport;
    if let Some(protocols) = protocols {
        if subprotocol.is_none() && split(protocols, ',').iter().any(|p| jstr::trim(p) == "binary") {
            subprotocol = Some("binary");
        }
        if let Some(s) = subprotocol {
            response.push_str(&format!("sec-websocket-protocol: {}\r\n", s));
        }
    }
    let mut deflate = None;
    // A browser's bot link has no zstd, and a browser offers permessage-deflate on every WebSocket; a bot link granted
    // zstd lets its compressor go (BotLink's HELLO). A link's compression is about 300 KB off the heap, so the
    // transport holds the links granted it to a count.
    let permits = match &route {
        Some(r) => r.deflates.as_ref(),
        None if bot => options.bot_deflates.as_ref(),
        None => None,
    };
    if let Some(extensions) = header("sec-websocket-extensions").filter(|_| !map && (!bot || permits.is_some())) {
        for offer in split(extensions, ',') {
            let n = match negotiate(jstr::trim(offer)) {
                Ok(n) => n,
                Err(NoName) => return Answer::Dropped,
            };
            if let Some((name, mut d)) = n.filter(|(_, d)| !bot || !d.per_frame) {
                if let Some(p) = permits {
                    if !p.try_acquire() {
                        break;
                    }
                    d.permits = Some(p.clone());
                }
                response.push_str(&format!("sec-websocket-extensions: {}\r\n", name));
                deflate = Some(d);
                break;
            }
        }
    }
    response.push_str("\r\n");
    let said = Handshake {
        tls,
        user_agent: header("user-agent").map(str::to_string),
        origin: origin.map(str::to_string),
        forwarded_for: header("x-forwarded-for").map(str::to_string),
        headers: headers.iter().filter(|(n, _)| options.kept_headers.contains(n)).cloned().collect(),
    };
    Answer::Upgraded {
        response: latin1(&response),
        upgraded: Upgraded { deflate, said, subprotocol: subprotocol.map(str::to_string), route },
    }
}

/// The bot transport's subprotocol `protocols` offers, a bot link's before a map link's; none for neither.
fn offered(protocols: &str) -> Option<&'static str> {
    let mut found = None;
    for p in split(protocols, ',') {
        match jstr::trim(p) {
            BOT_SUBPROTOCOL => return Some(BOT_SUBPROTOCOL),
            MAP_SUBPROTOCOL => found = Some(MAP_SUBPROTOCOL),
            _ => {}
        }
    }
    found
}

/// How many bytes `text` decodes to as Java's `Base64.getDecoder()` decodes it: padding taken where it ends the data
/// and not asked for; none for text it throws on.
fn base64_length(text: &str) -> Option<usize> {
    let src = latin1(text);
    if src.is_empty() {
        return Some(0);
    }
    if src.len() < 2 {
        return None;
    }
    let mut n = 0;
    let mut have = 0;
    let mut at = 0;
    while at < src.len() {
        let c = src[at];
        at += 1;
        if c == b'=' {
            // `xx=` is followed by another `=`; `=` and `x=` end nothing.
            if have == 2 && (at == src.len() || src[at] != b'=') || have < 2 {
                return None;
            }
            if have == 2 {
                at += 1;
            }
            break;
        }
        if !(c.is_ascii_alphanumeric() || c == b'+' || c == b'/') {
            return None;
        }
        have += 1;
        if have == 4 {
            n += 3;
            have = 0;
        }
    }
    match have {
        0 => {}
        1 => return None,
        h => n += h - 1,
    }
    (at == src.len()).then_some(n)
}

/// What RFC 6455 §4.2.1 asks of an opening that upstream's handshaker does not check, for a bot link: a `Host`,
/// `Upgrade: websocket`, a `Connection` naming `Upgrade`, and a key of 16 bytes in base64; none when it has them, else
/// what is wrong.
fn strict_request<'a>(header: &dyn Fn(&str) -> Option<&'a str>, key: &str) -> Option<&'static str> {
    if header("host").is_none() {
        return Some("missing host");
    }
    if !jstr::equals_ignore_case("websocket", jstr::trim(header("upgrade").unwrap_or(""))) {
        return Some("missing upgrade");
    }
    if !split(header("connection").unwrap_or(""), ',')
        .iter()
        .any(|t| jstr::equals_ignore_case(jstr::trim(t), "upgrade"))
    {
        return Some("missing connection: upgrade");
    }
    match base64_length(jstr::trim(key)) {
        Some(16) => None,
        Some(_) => Some("a key not of 16 bytes"),
        None => Some("a key not in base64"),
    }
}

/// An offer with no name at all, which closes the connection unanswered.
struct NoName;

/// One offered extension as `PerMessageDeflateServerExtensionHandshaker` (level 6, the client's window of 15) and
/// `DeflateFrameServerExtensionHandshaker` take it; none when declined. A server window under 15 is declined, as
/// RFC 7692 §7.1.2.1 has a server do with a window it cannot keep to (D-ws-close).
fn negotiate(offer: &str) -> Result<Option<(&str, Deflate)>, NoName> {
    let parts = split(offer, ';');
    let Some(first) = parts.first() else { return Err(NoName) };
    let name = jstr::trim(first);
    if name == "permessage-deflate" {
        for part in &parts[1..] {
            let mut kv = jstr::trim(part).splitn(2, '=');
            let k = jstr::trim(kv.next().unwrap_or(""));
            let v = kv.next().map(|v| jstr::trim(v).replace('"', ""));
            match k {
                "client_max_window_bits" | "client_no_context_takeover" => {}
                "server_max_window_bits" => {
                    if v.and_then(|v| fastrsc_java::number::parse_int(&v, 10).ok()) != Some(15) {
                        return Ok(None);
                    }
                }
                _ => return Ok(None),
            }
        }
        return Ok(Some(("permessage-deflate", Deflate::new(false))));
    }
    if (name == "x-webkit-deflate-frame" || name == "deflate-frame") && parts.len() == 1 {
        return Ok(Some((name, Deflate::new(true))));
    }
    Ok(None)
}

/// The `Sec-WebSocket-Accept` of a key.
pub fn accept(key: &str) -> String {
    let ascii: Vec<u8> = key.chars().chain(GUID.chars()).map(|c| if c.is_ascii() { c as u8 } else { b'?' }).collect();
    base64::engine::general_purpose::STANDARD.encode(Sha1::digest(&ascii))
}
