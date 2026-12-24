//! `MapLinkTest`'s translation: map links on a JVM's WebSocket endpoint (docs/2026-11-24-world-map.md §7.1), over a
//! real socket. A page signed in by a map token is welcomed, watches a world and is sent its frames as its audience; a
//! token that does not hold is refused; a map link never opens a channel, and a bot link never takes a map token; the
//! page's frames are held to their limits. A deliberate deviation (design §2, D-map-link).

use fastrsc_bot_transport::session::Kind;
use fastrsc_bot_transport::wire::{self, Frame, In, Out};
use fastrsc_bot_transport::{BotSettings, BotTransport, Hooks};
use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::{Node, Value};
use fastrsc_map::map_hub::Sink;
use fastrsc_map::map_token::{self, Audience, MapToken};
use fastrsc_map::own;
use fastrsc_map::row::{COLUMNS, Cell};
use fastrsc_map::world_wire::{self, Decoder};
use fastrsc_net::event::Connection;
use fastrsc_net::trusted::{ProxyProtocol, Resolved, TrustedPeers};
use fastrsc_server::feed::own_taps::OwnTaps;
use fastrsc_server::model::{GameWorld, Player, PlayerId};
use fastrsc_server::net::bot_watch::{self, BotWatch};
use fastrsc_server::net::engine_frames as ef;
use fastrsc_server::net::map_link::{self, MapLink};
use fastrsc_server::net::map_links::{self, MapLinks};
use fastrsc_server::protocol::outbound::{LogoutConfirm, Outbound};
use fastrsc_server::social::map_session::MapSession;
use fastrsc_server::view::view_seed;
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, TcpStream};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod support;

const KEY: &[u8; 32] = b"kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk";
const CLIENT_HEADER: &str = "x-test-client";
const WAIT: Duration = Duration::from_secs(10);

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}

/// What the endpoints' worlds logged, every test's.
static LOGGED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// `MapEndpoint`'s hooks: world 0, keys by id, every login token unknown. Key 30 fails in the store; key 31 is never
/// answered.
struct EndpointHooks;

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
    fn token_kind(&self, _hash: &[u8], then: Box<dyn FnOnce(Result<Kind, String>) + Send>) {
        then(Ok(Kind::None));
    }
    fn log_out(&self, c: Arc<dyn Connection>) {
        c.close();
    }
    fn log(&self, line: &str) {
        LOGGED.lock().unwrap().push(line.to_string());
    }
    fn client_version(&self) -> i32 {
        10009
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
    fn map_key(&self, id: i64, then: fastrsc_bot_transport::bot_transport::KeyThen) {
        match id {
            30 => then(Err("java.lang.IllegalStateException: the store is down".to_string())),
            31 => drop(then),
            _ => then(Ok((id == 7).then(|| KEY.to_vec()))),
        }
    }
    fn tls(&self) -> Option<Arc<rustls::ServerConfig>> {
        None
    }
    fn trusted_peer(&self, _peer: IpAddr) -> bool {
        false
    }
}

/// A trusted proxy on loopback, which names a link's client in [`CLIENT_HEADER`].
struct Proxy;

impl TrustedPeers for Proxy {
    fn trusts(&self, peer: IpAddr) -> bool {
        peer.is_loopback()
    }
    fn proxy_protocol(&self) -> ProxyProtocol {
        ProxyProtocol::Off
    }
    fn public_only(&self) -> bool {
        false
    }
    fn admits(&self, _client: IpAddr) -> bool {
        true
    }
    fn resolve(&self, peer: IpAddr, header: &dyn Fn(&str) -> Option<String>) -> Resolved {
        Resolved::Client(header(CLIENT_HEADER).map_or(peer, |c| c.parse().unwrap()))
    }
}

const HELLO: &str = r#"{"e":"hello","d":{"world":%d,"realm":"radium","name":"W%d","interval":1,"columns":%c}}"#;

/// `MapEndpoint`: a bot transport of realm `radium` listening on loopback, serving map links alone.
struct Endpoint {
    transport: Arc<BotTransport>,
    maps: Arc<MapLinks>,
    port: u16,
}

impl Endpoint {
    fn new(peers: Arc<dyn TrustedPeers>, headers: &[String]) -> Endpoint {
        let transport = BotTransport::new(BotSettings::off(), "radium");
        transport.attach(Arc::new(EndpointHooks), Arc::new(|_| {}), Box::new(|| 0));
        let maps = MapLinks::install(&transport);
        let port = transport
            .listen_web_socket(Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), 0, "radium-1", peers, headers, &[])
            .unwrap();
        Endpoint { transport, maps, port }
    }

    fn world(&self, number: i32) {
        self.maps.attach(FeedWorld::new(number));
    }

    fn publish(&self, number: i32, json: &str) {
        self.maps.hub().apply_json(number, &Node::parse(json).unwrap(), now_ms()).unwrap();
    }

    /// The test's up: worlds 1 and 2, world 1's players Alpha and Bravo.
    fn up() -> Endpoint {
        let e = Endpoint::new(Arc::new(fastrsc_net::trusted::NoPeers), &[]);
        e.world(1);
        e.world(2);
        let columns = format!("[{}]", COLUMNS.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(","));
        for n in [1, 2] {
            e.publish(n, &HELLO.replace("%d", &n.to_string()).replace("%c", &columns));
        }
        e.publish(
            1,
            r#"{"e":"tick","d":{"tick":1,"full":true,"players":{"u":[[1,0,120,650,"Alpha",2,null,10,10,3,"look"],[2,0,122,650,"Bravo",2,null,10,10,3,"look"]]},"npcs":{"u":[]},"ground":{"u":[]}}}"#,
        );
        e
    }

    fn page(&self) -> Page {
        Page::open(self.port, "fastrsc-map.1", None)
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        self.transport.close();
    }
}

fn token(a: Audience, login: Option<&str>, characters: &[&str], follows: &[&str], expires: i64) -> MapToken {
    MapToken {
        realm: "radium".into(),
        audience: a,
        login: login.map(str::to_string),
        characters: characters.iter().map(|s| s.to_string()).collect(),
        group: if a == Audience::Staff { 1 } else { -1 },
        chat: false,
        pms: false,
        details: false,
        follows: follows.iter().map(|s| s.to_string()).collect(),
        control: Vec::new(),
        session: None,
        checked_ms: 0,
        expires,
    }
}

fn signed(t: &MapToken) -> String {
    t.sign(7, KEY)
}

fn public_token() -> String {
    signed(&token(Audience::Public, None, &[], &[], now() + map_token::LIFETIME_S))
}

/// One masked binary WebSocket message of `b`.
fn masked(b: &[u8]) -> Vec<u8> {
    let mut m = vec![0x82];
    if b.len() < 126 {
        m.push(0x80 | b.len() as u8);
    } else if b.len() < 65536 {
        m.push(0x80 | 126);
        m.extend_from_slice(&(b.len() as u16).to_be_bytes());
    } else {
        m.push(0x80 | 127);
        m.extend_from_slice(&(b.len() as u64).to_be_bytes());
    }
    let mask = [1u8, 2, 3, 4];
    m.extend_from_slice(&mask);
    m.extend(b.iter().enumerate().map(|(i, x)| x ^ mask[i & 3]));
    m
}

/// A WebSocket's binary messages' payloads as one stream, its close the stream's end.
struct Messages {
    socket: TcpStream,
    left: usize,
}

impl Read for Messages {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.left == 0 {
            let mut head = [0u8; 2];
            if self.socket.read_exact(&mut head).is_err() {
                return Ok(0);
            }
            let op = head[0] & 0x0F;
            let mut n = u64::from(head[1] & 0x7F);
            if n == 126 {
                let mut l = [0u8; 2];
                self.socket.read_exact(&mut l)?;
                n = u64::from(u16::from_be_bytes(l));
            } else if n == 127 {
                let mut l = [0u8; 8];
                self.socket.read_exact(&mut l)?;
                n = u64::from_be_bytes(l);
            }
            if op == 8 {
                return Ok(0);
            }
            if op != 2 && op != 0 {
                let mut skip = vec![0u8; n as usize];
                self.socket.read_exact(&mut skip)?;
                continue;
            }
            self.left = n as usize;
        }
        let want = buf.len().min(self.left);
        let r = self.socket.read(&mut buf[..want])?;
        self.left -= r;
        Ok(r)
    }
}

/// A raw socket's WebSocket upgrade, its 101 read; with `small` its receive buffer small.
fn upgrade(port: u16, subprotocol: &str, client: Option<&str>, small: bool) -> TcpStream {
    let to = std::net::SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    let s = if small {
        // Before the connect, as the window it offers is set then.
        let fd = rustix::net::socket(rustix::net::AddressFamily::INET, rustix::net::SocketType::STREAM, None).unwrap();
        rustix::net::sockopt::set_socket_recv_buffer_size(&fd, 16 * 1024).unwrap();
        rustix::net::connect(&fd, &to).unwrap();
        TcpStream::from(fd)
    } else {
        TcpStream::connect(to).unwrap()
    };
    let mut out = s.try_clone().unwrap();
    let client = client.map_or(String::new(), |c| format!("{CLIENT_HEADER}: {c}\r\n"));
    write!(
        out,
        "GET /ws/radium-1 HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Protocol: {subprotocol}\r\n{client}\r\n"
    )
    .unwrap();
    let mut head = Vec::new();
    let mut one = [0u8; 1];
    let mut reader = s.try_clone().unwrap();
    while !head.ends_with(b"\r\n\r\n") {
        reader.read_exact(&mut one).unwrap();
        head.push(one[0]);
    }
    let head = String::from_utf8(head).unwrap();
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    s
}

/// `TestMapLink`: a page's link over a WebSocket, its frames read as they come.
struct Page {
    out: TcpStream,
    frames: Receiver<Option<Frame>>,
    closed: bool,
}

impl Page {
    fn open(port: u16, subprotocol: &str, client: Option<&str>) -> Page {
        let s = upgrade(port, subprotocol, client, false);
        let (tx, rx) = channel();
        let mut stream = Messages { socket: s.try_clone().unwrap(), left: 0 };
        std::thread::spawn(move || {
            loop {
                match wire::read(&mut stream, 16 << 20) {
                    Ok(Some(f)) => {
                        if tx.send(Some(f)).is_err() {
                            return;
                        }
                    }
                    _ => {
                        let _ = tx.send(None);
                        return;
                    }
                }
            }
        });
        Page { out: s, frames: rx, closed: false }
    }

    fn send(&mut self, b: &[u8]) {
        if self.out.write_all(&masked(b)).is_err() {
            self.closed = true;
        }
    }

    fn hello(&mut self, token: &str) {
        let mut b = wire::PREAMBLE.to_vec();
        let mut f = Out::new();
        f.frame(wire::control(wire::HELLO), &Out::with_capacity(512).str("test").str(token).uv(0));
        b.extend_from_slice(f.array());
        self.send(&b);
    }

    fn control(&mut self, kind: u64, body: Out) {
        let mut f = Out::new();
        f.frame(wire::control(kind), &body);
        let b = f.array().to_vec();
        self.send(&b);
    }

    fn msg(&mut self, json: &str) {
        self.control(map_link::MSG, Out::new().raw(json.as_bytes()));
    }

    /// The next frame; none once the link has closed, or none came within `within`.
    fn poll(&mut self, within: Duration) -> Option<Frame> {
        if self.closed {
            return None;
        }
        match self.frames.recv_timeout(within) {
            Ok(Some(f)) => Some(f),
            Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                self.closed = true;
                None
            }
            Err(RecvTimeoutError::Timeout) => None,
        }
    }

    fn next(&mut self) -> Frame {
        self.poll(WAIT).expect("a frame")
    }

    /// The ERROR's code the link ends with, past every frame before it.
    fn error(&mut self) -> u64 {
        let until = Instant::now() + WAIT;
        while Instant::now() < until {
            let Some(f) = self.poll(WAIT) else { break };
            if f.kind() == wire::ERROR {
                return In::new(&f.payload).uv().unwrap();
            }
        }
        panic!("no ERROR came");
    }

    /// The next MAP frame's payload, its kind first.
    fn map(&mut self) -> Vec<u8> {
        loop {
            let f = self.next();
            assert_ne!(f.kind(), wire::ERROR, "an ERROR: {}", error_text(&f));
            if f.kind() == map_link::MAP {
                return f.payload;
            }
        }
    }

    /// The next world frame, its kind byte cut.
    fn frame(&mut self) -> Vec<u8> {
        loop {
            let m = self.map();
            if m[0] == map_link::MAP_FRAME {
                return m[1..].to_vec();
            }
        }
    }

    /// The next event `name`'s data.
    fn event(&mut self, name: &str) -> Node {
        loop {
            let m = self.map();
            if m[0] != map_link::MAP_EVENT {
                continue;
            }
            let e = Node::parse_bytes(&m[1..]).unwrap();
            if e.path("e").as_string_or("") == name {
                return e.path("d").clone();
            }
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.out.shutdown(Shutdown::Both);
    }
}

fn error_text(f: &Frame) -> String {
    let mut i = In::new(&f.payload);
    format!("{} {}", i.uv().unwrap_or(0), i.str(1 << 16).unwrap_or_default())
}

fn watch(n: u64) -> Out {
    Out::with_capacity(4).uv(n)
}

fn hello_of(frame: &[u8]) -> world_wire::Hello {
    match Decoder::new().decode(frame).unwrap() {
        world_wire::Frame::Hello(h) => h,
        other => panic!("not a hello: {other:?}"),
    }
}

fn w_hello(n: i32) -> world_wire::Hello {
    world_wire::Hello { world: n, realm: Some("radium".into()), name: Some(format!("W{n}")), interval: 1, tick_ms: 0 }
}

#[test]
fn a_public_link_is_welcomed_and_sent_the_world_it_watches() {
    let e = Endpoint::up();
    let mut p = e.page();
    p.hello(&public_token());
    let w = p.next();
    assert_eq!(wire::WELCOME, w.kind());
    let mut i = In::new(&w.payload);
    assert_eq!(map_link::PROTOCOL, i.uv().unwrap());
    assert_eq!("radium", i.str(64).unwrap());
    assert_eq!(2, i.uv().unwrap(), "the JVM's worlds");
    assert_eq!(1, i.uv().unwrap());
    assert_eq!(2, i.uv().unwrap());
    i.uv().unwrap();
    assert_eq!(
        (map_token::LIFETIME_S / 2) as u64,
        i.uv().unwrap(),
        "the token renewed before half its lifetime is gone"
    );

    p.control(map_link::WATCH, watch(1));
    let mut d = Decoder::new();
    let hello = p.frame();
    assert_eq!(
        world_wire::Frame::Hello(w_hello(1)),
        d.decode(&hello).unwrap(),
        "a world's frames start with its hello"
    );
    let seed = p.frame();
    d.decode(&seed).unwrap();
    assert_eq!(2, d.rows("players").len(), "the seed: the world's players as the public is sent them");
    assert!(
        d.rows("players").values().all(|r| !r.iter().any(|c| matches!(c, Cell::Str(s) if &**s == "Alpha"))),
        "no names to the public"
    );

    e.publish(1, r#"{"e":"tick","d":{"tick":2,"players":{"p":[[1,2,121]]}}}"#);
    let tick = p.frame();
    d.decode(&tick).unwrap();

    p.control(map_link::WATCH, watch(2));
    assert_eq!(w_hello(2), hello_of(&p.frame()), "another world of the JVM on the same link");
}

/// A world whose hello cannot be written (its feed's interval negative) throws out of the hub's WATCH, past its
/// catches: the read ends the link (MapLink.java:415-419), aborting what it had queued (the join's events), with no
/// world frame sent and no viewer ended to be seeded afresh.
#[test]
fn a_hello_that_cannot_be_written_ends_the_link_that_watched() {
    let e = Endpoint::up();
    e.world(3);
    let columns = format!("[{}]", COLUMNS.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(","));
    e.publish(3, &HELLO.replace("%d", "3").replace("\"interval\":1", "\"interval\":-3").replace("%c", &columns));
    let mut p = e.page();
    p.hello(&public_token());
    assert_eq!(wire::WELCOME, p.next().kind());
    let link = e.maps.up().into_iter().next().expect("the page's link");
    p.control(map_link::WATCH, watch(3));
    while let Some(f) = p.poll(WAIT) {
        assert_ne!(f.kind(), wire::ERROR, "an ERROR: {}", error_text(&f));
        assert_eq!(f.kind(), map_link::MAP);
        assert_eq!(f.payload[0], map_link::MAP_EVENT, "no world frame");
    }
    assert!(p.closed, "the link ended");
    assert_eq!(
        link.ended_why().as_deref(),
        Some("read failed: java.lang.IllegalArgumentException: a negative varint: -3")
    );
}

#[test]
fn a_token_that_does_not_hold_is_refused() {
    let e = Endpoint::up();
    let tokens = [
        "not a token".to_string(),
        token(Audience::Public, None, &[], &[], now() + 60).sign(7, &[b'x'; 32]),
        token(Audience::Public, None, &[], &[], now() + 60).sign(8, KEY),
        signed(&token(Audience::Public, None, &[], &[], now() - 1)),
        MapToken { realm: "kimchi".into(), ..token(Audience::Public, None, &[], &[], now() + 60) }.sign(7, KEY),
        signed(&token(Audience::Public, None, &[], &[], now() + map_token::LIFETIME_S + map_token::SKEW_S + 5)),
    ];
    for t in tokens {
        let mut p = e.page();
        p.hello(&t);
        assert_eq!(wire::SESSION_REJECTED, p.error(), "{t}");
    }
}

/// MapLinks.java:292-299: a key the store could not read is logged as `CompletableFuture.get` throws.
#[test]
fn a_key_the_store_cannot_read_is_logged_as_java_throws_it() {
    let e = Endpoint::up();
    for id in [30, 31] {
        let mut p = e.page();
        p.hello(&token(Audience::Public, None, &[], &[], now() + 60).sign(id, KEY));
        assert_eq!(wire::SESSION_REJECTED, p.error());
    }
    let logged: Vec<String> = LOGGED
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with("map links: reading map token key 3"))
        .cloned()
        .collect();
    assert_eq!(
        logged,
        [
            "map links: reading map token key 30 failed: java.util.concurrent.ExecutionException: \
             java.lang.IllegalStateException: the store is down",
            "map links: reading map token key 31 failed: java.util.concurrent.TimeoutException",
        ]
    );
}

#[test]
fn a_link_whose_token_lapses_ends() {
    let e = Endpoint::up();
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Public, None, &[], &[], now() + 2)));
    assert_eq!(wire::WELCOME, p.next().kind());
    assert_eq!(wire::SESSION_REJECTED, p.error(), "no TOKEN came before it lapsed");
}

#[test]
fn a_renewed_token_keeps_the_link_another_logins_ends_it() {
    let e = Endpoint::up();
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Owner, Some("wren"), &["Alpha"], &[], now() + 60)));
    assert_eq!(wire::WELCOME, p.next().kind());
    let renewed = signed(&token(Audience::Owner, Some("wren"), &["Alpha"], &[], now() + 120));
    p.control(map_link::TOKEN, Out::with_capacity(512).str(&renewed));
    p.control(map_link::WATCH, watch(1));
    assert_eq!(1, p.event("own").path("world").as_int_or(-1), "the link goes on");
    let other = signed(&token(Audience::Owner, Some("kite"), &["Bravo"], &[], now() + 120));
    p.control(map_link::TOKEN, Out::with_capacity(512).str(&other));
    assert_eq!(wire::SESSION_REJECTED, p.error());
}

#[test]
fn an_owner_is_told_where_its_characters_are() {
    let e = Endpoint::up();
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Owner, Some("wren"), &["Alpha"], &[], now() + 60)));
    p.control(map_link::WATCH, watch(1));
    let own = p.event("own");
    assert_eq!(1, own.path("world").as_int_or(-1));
    assert_eq!("Alpha", own.path("characters").at(0).path("name").as_string_or(""));
    assert_eq!(1, own.path("characters").size(), "its own alone");
}

#[test]
fn a_staff_page_follows_only_what_its_token_names() {
    let e = Endpoint::up();
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Staff, Some("kestrel"), &[], &["Bravo"], now() + 60)));
    p.control(map_link::WATCH, watch(1));
    p.msg(r#"{"op":"follow","name":"Alpha"}"#);
    let denied = p.event("character");
    assert_eq!("Alpha", denied.path("name").as_string_or(""));
    assert!(denied.path("denied").as_boolean_or(false));
    p.msg(r#"{"op":"follow","name":"Bravo"}"#);
    let followed = p.event("character");
    assert_eq!("Bravo", followed.path("name").as_string_or(""));
    assert!(!followed.path("denied").as_boolean_or(false), "{}", followed.to_json());
}

/// A token that lapses as late as the world allows (§7.2) is taken.
#[test]
fn a_token_lapsing_within_the_bound_is_taken() {
    let e = Endpoint::up();
    let mut p = e.page();
    let lapses = now() + map_token::LIFETIME_S + map_token::SKEW_S - 2;
    p.hello(&signed(&token(Audience::Public, None, &[], &[], lapses)));
    assert_eq!(wire::WELCOME, p.next().kind());
}

fn session_token(session: &str, checked_ms: i64) -> String {
    signed(&MapToken {
        session: Some(session.into()),
        checked_ms,
        ..token(Audience::Owner, Some("wren"), &["Alpha"], &[], now() + 60)
    })
}

/// A website session's news ends the links its tokens signed in at once, and refuses its tokens from then: a changed
/// session's answered before the change, an ended session's all; another session's links go on.
/// A deliberate deviation (design §2, D-map-link).
#[test]
fn a_sessions_news_ends_its_links_and_refuses_its_tokens() {
    let e = Endpoint::up();
    let at = now_ms();
    let mut p = e.page();
    p.hello(&session_token("s-one", at));
    assert_eq!(wire::WELCOME, p.next().kind());
    let mut other = e.page();
    other.hello(&session_token("s-two", at));
    assert_eq!(wire::WELCOME, other.next().kind());

    e.maps.session(MapSession { key: "s-one".into(), ended: false, at_ms: at + 10_000 });
    assert_eq!(wire::SESSION_REJECTED, p.error(), "a changed session's link ends");
    let mut stale = e.page();
    stale.hello(&session_token("s-one", at));
    assert_eq!(wire::SESSION_REJECTED, stale.error(), "a token answered for before the change");
    let mut fresh = e.page();
    fresh.hello(&session_token("s-one", at + 10_000));
    assert_eq!(wire::WELCOME, fresh.next().kind(), "one answered for since");

    e.maps.session(MapSession { key: "s-one".into(), ended: true, at_ms: at + 20_000 });
    assert_eq!(wire::SESSION_REJECTED, fresh.error(), "an ended session's link ends");
    let mut after = e.page();
    after.hello(&session_token("s-one", at + 30_000));
    assert_eq!(wire::SESSION_REJECTED, after.error(), "an ended session's tokens are all refused");

    other.control(map_link::WATCH, watch(1));
    assert_eq!(w_hello(1), hello_of(&other.frame()), "another session's link goes on");
}

/// A staff page follows a character without a WATCH: it is sent the character's record and no world's frames, until
/// it watches one, the follow kept. A deliberate deviation (design §2, D-map-link).
#[test]
fn a_staff_page_follows_without_watching_a_world() {
    let e = Endpoint::up();
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Staff, Some("kestrel"), &[], &["Bravo"], now() + 60)));
    assert_eq!(wire::WELCOME, p.next().kind());
    p.msg(r#"{"op":"follow","name":"Bravo"}"#);
    let followed = loop {
        let m = p.map();
        assert_eq!(map_link::MAP_EVENT, m[0], "no world's frames before a WATCH");
        let e = Node::parse_bytes(&m[1..]).unwrap();
        if e.path("e").as_string_or("") == "character" {
            break e.path("d").clone();
        }
    };
    assert_eq!("Bravo", followed.path("name").as_string_or(""));
    assert!(!followed.path("denied").as_boolean_or(false), "{}", followed.to_json());
    p.msg(r#"{"op":"peek","key":1}"#);
    assert_eq!(wire::PROTOCOL_ERROR, p.error(), "no other MSG before a WATCH");

    let mut q = e.page();
    q.hello(&signed(&token(Audience::Staff, Some("kestrel"), &[], &["Bravo"], now() + 60)));
    assert_eq!(wire::WELCOME, q.next().kind());
    q.msg(r#"{"op":"follow","name":"Bravo"}"#);
    assert_eq!("Bravo", q.event("character").path("name").as_string_or(""));
    q.control(map_link::WATCH, watch(1));
    assert_eq!(w_hello(1), hello_of(&q.frame()));
    assert_eq!("Bravo", q.event("character").path("name").as_string_or(""), "the follow kept as it watches a world");
}

/// A staff member's page watches the bots of the staff member's own characters, as an owner's does, with no follow
/// named; another character's bot, one its token neither names as its own nor may follow, is denied.
/// A deliberate deviation (design §2, D-hosted-engine).
#[test]
fn a_staff_members_page_watches_its_own_characters_bots() {
    let e = Endpoint::up();
    let watch = Arc::new(BotWatch::new(Arc::new(|_: &str| {})));
    e.maps.bots(watch.clone());
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Staff, Some("kestrel"), &["Alpha"], &[], now() + 60)));
    assert_eq!(wire::WELCOME, p.next().kind());
    p.msg(r#"{"op":"bot","name":"Alpha"}"#);
    let own = p.event("character");
    assert_eq!("Alpha", own.path("name").as_string_or(""));
    assert!(!own.path("denied").as_boolean_or(false), "{}", own.to_json());
    let alpha = bot_watch::fold("Alpha");
    assert!(watch.watched(&alpha));
    watch.post(vec![bot_watch::Part {
        name: alpha,
        world: 1,
        tick: 42,
        full: true,
        state: ef::STATE_RUNNING,
        why: String::new(),
        turn: ef::TURN_RAN,
        taken: 1_234,
        bucket: 180_000,
        lines: Vec::new(),
        vars: None,
        ..Default::default()
    }]);
    let part = p.event("bot");
    assert_eq!(42, part.path("tick").as_int_or(-1), "{}", part.to_json());
    assert_eq!("running", part.path("state").as_string_or(""));
    assert_eq!("ran", part.path("cpu").path("turn").as_string_or(""));
    assert_eq!(1_234, part.path("cpu").path("taken").as_long_or(-1));
    assert_eq!(180_000, part.path("cpu").path("bucket").as_long_or(-1));

    let mut q = e.page();
    q.hello(&signed(&token(Audience::Staff, Some("kestrel"), &["Alpha"], &[], now() + 60)));
    assert_eq!(wire::WELCOME, q.next().kind());
    q.msg(r#"{"op":"bot","name":"Bravo"}"#);
    assert!(q.event("character").path("denied").as_boolean_or(false), "another's bot, not followed, is denied");
}

/// Where the owners' watch sends a page's bots.
type ToPage = Arc<dyn Fn(Value) + Send + Sync>;

/// What the owners' watch of the test was asked, and where it sends.
#[derive(Default)]
struct Owned {
    asked: Mutex<Vec<Vec<String>>>,
    to: Mutex<Option<ToPage>>,
    stopped: Mutex<Option<std::sync::mpsc::Sender<()>>>,
}

struct TestOwners(Arc<Owned>);

impl map_links::Owners for TestOwners {
    fn watch(&self, characters: Vec<String>, to: ToPage) -> Box<dyn FnOnce() + Send> {
        self.0.asked.lock().unwrap().push(characters);
        *self.0.to.lock().unwrap() = Some(to.clone());
        to(hosted("starting"));
        let stopped = self.0.stopped.lock().unwrap().take();
        Box::new(move || {
            if let Some(s) = stopped {
                let _ = s.send(());
            }
        })
    }
}

fn hosted(state: &str) -> Value {
    Value::object(vec![
        (
            "bots",
            Value::Array(vec![Value::object(vec![("character", Value::str("Alpha")), ("state", Value::str(state))])]),
        ),
        ("running", Value::Int(1)),
    ])
}

/// An owner's page watches its login's hosted bots (`hosted`): what the owners' watch gives for the token's
/// characters comes to it as `hosted` events, the first at once and each after as it is given, until the link goes.
/// A public page watches none.
/// A deliberate deviation (design §2, D-hosted-engine).
#[test]
fn an_owners_page_is_sent_its_logins_hosted_bots_as_they_change() {
    let e = Endpoint::up();
    let owned = Arc::new(Owned::default());
    let (stop, stopped) = channel();
    *owned.stopped.lock().unwrap() = Some(stop);
    let made = owned.clone();
    e.maps.owners(move || Some(Arc::new(TestOwners(made)) as Arc<dyn map_links::Owners>));
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Owner, Some("wren"), &["Alpha"], &[], now() + 60)));
    assert_eq!(wire::WELCOME, p.next().kind());
    p.msg(r#"{"op":"hosted"}"#);
    let first = p.event("hosted");
    assert_eq!("starting", first.path("bots").at(0).path("state").as_string_or(""), "{}", first.to_json());
    assert_eq!(vec![vec!["Alpha".to_string()]], *owned.asked.lock().unwrap(), "the token's characters");
    let to = owned.to.lock().unwrap().clone().expect("a sink");
    to(hosted("running"));
    assert_eq!("running", p.event("hosted").path("bots").at(0).path("state").as_string_or(""));
    drop(p);
    stopped.recv_timeout(WAIT).expect("the watch stopped with the link");

    let mut q = e.page();
    q.hello(&public_token());
    assert_eq!(wire::WELCOME, q.next().kind());
    q.msg(r#"{"op":"hosted"}"#);
    q.msg(r#"{"op":"bot","name":"Alpha"}"#);
    q.event("character");
    assert_eq!(1, owned.asked.lock().unwrap().len(), "a public page watches no one's bots");
}

/// The next MAP frame of kind 0 read off `page`, its kind cut.
fn world_frame(page: &mut Messages) -> Vec<u8> {
    loop {
        let f = wire::read(page, 16 << 20).unwrap().expect("a frame");
        assert_ne!(f.kind(), wire::ERROR, "an ERROR: {}", error_text(&f));
        if f.kind() == map_link::MAP && f.payload[0] == map_link::MAP_FRAME {
            return f.payload[1..].to_vec();
        }
    }
}

/// A page that stops reading has its link's queue run past [`map_link::QUEUE_BYTES`], its socket's buffers full: what
/// waits is dropped, and once the page reads again the link is seeded afresh, its world's hello and seed, and goes on
/// with the world's ticks.
#[test]
fn an_overflowed_queue_is_dropped_and_the_link_seeded_afresh() {
    let e = Endpoint::up();
    let s = upgrade(e.port, "fastrsc-map.1", None, true);
    let mut out = s.try_clone().unwrap();
    let mut hello = wire::PREAMBLE.to_vec();
    let mut f = Out::new();
    f.frame(wire::control(wire::HELLO), &Out::with_capacity(512).str("test").str(&public_token()).uv(0));
    hello.extend_from_slice(f.array());
    out.write_all(&masked(&hello)).unwrap();
    let mut w = Out::new();
    w.frame(wire::control(map_link::WATCH), &watch(1));
    out.write_all(&masked(w.array())).unwrap();
    let mut page = Messages { socket: s, left: 0 };

    let mut d = Decoder::new();
    assert_eq!(world_wire::Frame::Hello(w_hello(1)), d.decode(&world_frame(&mut page)).unwrap());
    d.decode(&world_frame(&mut page)).unwrap();
    assert_eq!(2, d.rows("players").len(), "seeded");

    let link: Arc<MapLink> = e.maps.up().into_iter().next().unwrap();
    let junk: Arc<[u8]> = vec![b'x'; 600 * 1024].into();
    let offered = 40;
    for _ in 0..offered {
        Sink::frame(link.as_ref(), &junk);
    }
    e.publish(1, r#"{"e":"tick","d":{"tick":2,"players":{"p":[[1,2,121]]}}}"#);

    let mut f = world_frame(&mut page);
    let mut passed = 0;
    while f.len() == junk.len() {
        passed += 1;
        f = world_frame(&mut page);
    }
    assert!(passed < offered, "the frames past the bound dropped: all {passed} came");
    let mut again = Decoder::new();
    assert_eq!(world_wire::Frame::Hello(w_hello(1)), again.decode(&f).unwrap(), "seeded afresh: the hello");
    again.decode(&world_frame(&mut page)).unwrap();
    assert_eq!(2, again.rows("players").len(), "and the world's seed");
    e.publish(1, r#"{"e":"tick","d":{"tick":3,"players":{"p":[[1,3,121]]}}}"#);
    again.decode(&world_frame(&mut page)).unwrap();
}

/// OPEN, DATA and BATCH are never taken: a map link is never a game session.
#[test]
fn a_map_link_never_opens_a_channel() {
    let e = Endpoint::up();
    for kind in [wire::OPEN, wire::BATCH, wire::CLOSE] {
        let mut p = e.page();
        p.hello(&public_token());
        assert_eq!(wire::WELCOME, p.next().kind());
        p.control(kind, Out::with_capacity(16).uv(1).str("Alpha"));
        assert_eq!(wire::PROTOCOL_ERROR, p.error(), "control {kind}");
    }
    let mut p = e.page();
    p.hello(&public_token());
    assert_eq!(wire::WELCOME, p.next().kind());
    let mut data = Out::new();
    data.frame(2, &Out::with_capacity(4).u8(0));
    let b = data.array().to_vec();
    p.send(&b);
    assert_eq!(wire::PROTOCOL_ERROR, p.error(), "DATA");
}

/// A bot link takes no map token: its HELLO's session is a session token, which a map token never is.
#[test]
fn a_bot_link_takes_no_map_token() {
    let e = Endpoint::up();
    let mut p = Page::open(e.port, "fastrsc-bot.1", None);
    p.hello(&public_token());
    let f = p.next();
    assert_eq!(wire::ERROR, f.kind(), "refused before any WELCOME");
}

#[test]
fn a_pages_frames_are_held_to_their_limits() {
    let e = Endpoint::up();
    let mut p = e.page();
    p.hello(&public_token());
    assert_eq!(wire::WELCOME, p.next().kind());
    p.msg(r#"{"op":"peek","key":1}"#);
    assert_eq!(wire::PROTOCOL_ERROR, p.error(), "MSG before WATCH");

    let mut q = e.page();
    q.hello(&public_token());
    assert_eq!(wire::WELCOME, q.next().kind());
    q.control(map_link::WATCH, watch(9));
    assert_eq!(wire::PROTOCOL_ERROR, q.error(), "a world the JVM has not");

    let mut r = e.page();
    r.hello(&public_token());
    assert_eq!(wire::WELCOME, r.next().kind());
    for i in 0..2 * map_link::CONTROL_BURST {
        if r.closed {
            break;
        }
        r.control(map_link::WATCH, watch(1 + (i % 2) as u64));
    }
    assert_eq!(wire::TOO_MANY, r.error(), "a flood of WATCHes");
}

/// `TestWorld.player`: a player of `name` logged in at the tile, in its region and the world list.
fn online(world: &mut GameWorld, name: &str, x: i32, y: i32) -> PlayerId {
    let hash = fastrsc_server::protocol::names::username_to_hash(name);
    let mut player = Player::new(name, hash, world.skills.count(), 0);
    player.membership.admitted().expect("a loaded player");
    player.logged_in = true;
    player.mob.x = x;
    player.mob.y = y;
    let p = world.make_player(player);
    world.hold_player(p);
    world.regions.moved_player(&mut world.players, p);
    world.roster_put(p).expect("a free slot");
    p
}

/// A world of the uranium conf with Alpha and Bravo online, and its owner taps; none in public mode without the data
/// root.
fn tapped_world() -> Option<(GameWorld, PlayerId, OwnTaps)> {
    let out = Rc::new(RefCell::new(Vec::new()));
    let mut world = support::world("uranium.conf", &out)?;
    let alpha = online(&mut world, "Alpha", 120, 650);
    online(&mut world, "Bravo", 122, 650);
    Some((world, alpha, OwnTaps::new(1)))
}

/// The next OWN frame: its slot, kind and payload; the world's taps ticked as the game thread does until one comes.
fn own_frame(p: &mut Page, world: &mut GameWorld, taps: &mut OwnTaps) -> (u64, u8, Vec<u8>) {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        let roster = world.roster.by_index_now();
        taps.tick(world, &roster, &mut |_, _| Ok(Vec::new())).expect("the taps' tick");
        let Some(f) = p.poll(Duration::from_millis(20)) else { continue };
        assert_ne!(f.kind(), wire::ERROR, "an ERROR: {}", error_text(&f));
        if f.kind() != map_link::OWN {
            continue;
        }
        let mut i = In::new(&f.payload);
        let slot = i.uv().unwrap();
        let kind = i.u8().unwrap();
        return (slot, kind, i.rest());
    }
    panic!("no OWN frame came");
}

fn interest(p: &mut Page, names: &[&str]) {
    let mut o = Out::with_capacity(128).uv(names.len() as u64);
    for n in names {
        o = o.str(n);
    }
    p.control(map_link::INTEREST, o);
}

/// An owner's INTEREST in its own character online in the world it watches is a stream in the name's slot: a seed,
/// the bytes its client is sent each tick, and an end when it no longer asks; a name the token does not name is none.
#[test]
fn an_owners_interest_is_its_characters_stream() {
    let Some((mut world, alpha, mut taps)) = tapped_world() else { return };
    let e = Endpoint::up();
    e.maps.tap(taps.taps());
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Owner, Some("wren"), &["Alpha"], &[], now() + 60)));
    p.control(map_link::WATCH, watch(1));
    interest(&mut p, &["Bravo", "alpha"]);
    let (slot, kind, payload) = own_frame(&mut p, &mut world, &mut taps);
    assert_eq!((1, own::SEED as u8), (slot, kind), "Bravo is not the token's");
    assert_eq!(view_seed::of(&world, alpha, &[]).unwrap(), payload);
    world.player_mut(alpha).out.send(&Outbound::LogoutConfirm(LogoutConfirm {})).unwrap();
    let sent = world.player_mut(alpha).out.take();
    let (_, kind, payload) = own_frame(&mut p, &mut world, &mut taps);
    assert_eq!(own::BYTES as u8, kind);
    assert_eq!(sent, payload, "what its client was sent");
    interest(&mut p, &["Bravo"]);
    let (slot, kind, _) = own_frame(&mut p, &mut world, &mut taps);
    assert_eq!((1, own::ENDED as u8), (slot, kind));
    assert_eq!(0, taps.tapped());
    interest(&mut p, &["Alpha"]);
    assert_eq!(own::SEED as u8, own_frame(&mut p, &mut world, &mut taps).1);
    p.control(map_link::WATCH, watch(2));
    let (slot, kind, _) = own_frame(&mut p, &mut world, &mut taps);
    assert_eq!((0, own::ENDED as u8), (slot, kind), "a WATCH of another world ends it");
    for _ in 0..5 {
        if taps.tapped() == 0 {
            break;
        }
        let roster = world.roster.by_index_now();
        taps.tick(&mut world, &roster, &mut |_, _| Ok(Vec::new())).unwrap();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(0, taps.tapped(), "and untaps it");
}

/// A staff member's INTEREST in its own characters is their streams as an owner's is; one of another login's, which its
/// token does not name, is none.
/// A deliberate deviation (design §2, D-map-link).
#[test]
fn a_staff_members_interest_is_its_own_characters_stream() {
    let Some((mut world, alpha, mut taps)) = tapped_world() else { return };
    let e = Endpoint::up();
    e.maps.tap(taps.taps());
    let mut p = e.page();
    p.hello(&signed(&token(Audience::Staff, Some("kestrel"), &["Alpha"], &["Bravo"], now() + 60)));
    p.control(map_link::WATCH, watch(1));
    interest(&mut p, &["Bravo", "Alpha"]);
    let (slot, kind, payload) = own_frame(&mut p, &mut world, &mut taps);
    assert_eq!((1, own::SEED as u8), (slot, kind), "Bravo, followed but not the staff member's own, is not streamed");
    assert_eq!(view_seed::of(&world, alpha, &[]).unwrap(), payload);
    interest(&mut p, &[]);
    assert_eq!(own::ENDED as u8, own_frame(&mut p, &mut world, &mut taps).1);
}

#[test]
fn own_names_are_the_tokens_characters_in_their_slots() {
    let t = token(Audience::Owner, Some("wren"), &["Alpha", "Mod_Bob"], &[], 0);
    let interest: Vec<String> = ["Bravo", "alpha", "", "mod bob"].iter().map(|s| s.to_string()).collect();
    assert_eq!(
        vec![None, Some("alpha".to_string()), None, Some("mod bob".to_string())],
        map_link::own_names(Some(&t), &interest)
    );
    assert_eq!(vec![None::<String>; 4], map_link::own_names(None, &interest));
}

#[test]
fn a_hosts_links_are_capped() {
    let e = Endpoint::new(Arc::new(Proxy), &[CLIENT_HEADER.to_string()]);
    e.world(1);
    let mut pages = Vec::new();
    for i in 0..map_links::PER_HOST {
        let mut p = Page::open(e.port, "fastrsc-map.1", Some("192.0.2.7"));
        p.hello(&public_token());
        assert_eq!(wire::WELCOME, p.next().kind(), "link {i}");
        pages.push(p);
    }
    let mut over = Page::open(e.port, "fastrsc-map.1", Some("192.0.2.7"));
    over.hello(&public_token());
    assert_eq!(wire::TOO_MANY, over.error(), "the one past the cap");
    let mut elsewhere = Page::open(e.port, "fastrsc-map.1", Some("192.0.2.8"));
    elsewhere.hello(&public_token());
    assert_eq!(wire::WELCOME, elsewhere.next().kind(), "another host's");
    let mut site = Page::open(e.port, "fastrsc-map.1", Some("192.0.2.7"));
    site.hello(&signed(&token(Audience::Site, None, &[], &[], now() + 60)));
    assert_eq!(wire::WELCOME, site.next().kind(), "the website's own link is held to no host's cap");
}

/// `MapControlTest`'s translation: a map link's CONTROL, COMMAND and CONTROLLED frames (docs/2026-11-24-world-map.md
/// §7.8) on a JVM endpoint, over a real socket: a name the token's `ctl` does not hold is refused as a wrong password,
/// and a link without the right never controls; a world the JVM has not, a second CONTROL of an id and a seventeenth
/// id are protocol errors; a COMMAND for an id not granted reaches nothing, and COMMANDs are not held to the link's
/// bucket of control frames. The commands' framing and the ops a session's own family sends. A deliberate deviation
/// (design §2, D-map-control).
mod control {
    use super::*;
    use fastrsc_server::net::map_control;
    use fastrsc_server::protocol::client_profile::Family;
    use fastrsc_server::protocol::codecs;
    use fastrsc_server::protocol::inbound::Op;

    const HEARTBEAT: i32 = 67;
    const WALK: i32 = 187;

    /// The custom client's packet: a u16 length counting the opcode, the opcode, the payload (`CustomPackets`).
    fn packet(out: &mut Vec<u8>, opcode: i32, payload: &[u8]) {
        let length = payload.len() + 1;
        out.extend_from_slice(&[(length >> 8) as u8, length as u8, opcode as u8]);
        out.extend_from_slice(payload);
    }

    fn walk(out: &mut Vec<u8>, x: i16, y: i16) {
        let mut p = x.to_be_bytes().to_vec();
        p.extend_from_slice(&y.to_be_bytes());
        packet(out, WALK, &p);
    }

    fn heartbeat(out: &mut Vec<u8>) {
        packet(out, HEARTBEAT, &[]);
    }

    fn token(control: &[&str]) -> String {
        signed(&MapToken {
            control: control.iter().map(|s| s.to_string()).collect(),
            session: Some("s-one".into()),
            checked_ms: now_ms(),
            ..super::token(Audience::Owner, Some("wren"), &["Alpha", "Bravo"], &[], now() + 60)
        })
    }

    fn page(e: &Endpoint, token: &str) -> Page {
        let mut p = e.page();
        p.hello(token);
        assert_eq!(wire::WELCOME, p.next().kind());
        p
    }

    fn control_of(p: &mut Page, id: u64, world: u64, name: &str) {
        p.control(map_control::CONTROL, Out::with_capacity(32).uv(id).uv(world).str(name));
    }

    fn command(p: &mut Page, id: u64, packets: &[u8]) {
        p.control(map_control::COMMAND, Out::with_capacity(packets.len() + 8).uv(id).raw(packets));
    }

    /// The next CONTROLLED: the control's id, its state and its code; other frames passed over, an ERROR failing.
    fn controlled(p: &mut Page) -> (u64, i32, i32) {
        loop {
            let f = p.next();
            assert_ne!(f.kind(), wire::ERROR, "an ERROR: {}", error_text(&f));
            if f.kind() == map_control::CONTROLLED {
                let mut i = In::new(&f.payload);
                return (i.uv().unwrap(), i32::from(i.u8().unwrap()), i32::from(i.u8().unwrap()));
            }
        }
    }

    const REFUSED_AS_WRONG: (i32, i32) = (map_control::REFUSED, map_control::INVALID_CREDENTIALS);

    #[test]
    fn a_name_the_token_does_not_hold_is_refused_and_a_link_without_the_right_never_controls() {
        let e = Endpoint::up();
        let mut p = page(&e, &token(&["Alpha"]));
        control_of(&mut p, 1, 0, "Charlie");
        let (id, state, code) = controlled(&mut p);
        assert_eq!((1, REFUSED_AS_WRONG), (id, (state, code)), "a name ctl does not hold, refused as a wrong password");
        control_of(&mut p, 1, 0, "Bravo");
        let (id, state, code) = controlled(&mut p);
        assert_eq!(
            (1, REFUSED_AS_WRONG),
            (id, (state, code)),
            "a character the token shows but does not let the link play; the id free again after a refusal"
        );

        let mut observer = page(&e, &public_token());
        control_of(&mut observer, 0, 0, "Alpha");
        let (id, state, code) = controlled(&mut observer);
        assert_eq!((0, REFUSED_AS_WRONG), (id, (state, code)), "a public token controls nothing");
        let mut w = Vec::new();
        walk(&mut w, 120, 650);
        command(&mut observer, 0, &w);
        control_of(&mut observer, 1, 0, "Alpha");
        let (id, state, code) = controlled(&mut observer);
        assert_eq!(
            (1, REFUSED_AS_WRONG),
            (id, (state, code)),
            "its COMMAND reached nothing, and the link stays an observer"
        );
    }

    #[test]
    fn a_command_for_an_id_not_granted_reaches_nothing_and_commands_are_not_control_frames() {
        let e = Endpoint::up();
        let mut p = page(&e, &token(&["Alpha"]));
        // Alpha's session is being started (the endpoint's world answers no login): its control not yet granted.
        control_of(&mut p, 0, 0, "Alpha");
        let mut beat = Vec::new();
        heartbeat(&mut beat);
        for _ in 0..100 {
            command(&mut p, 0, &beat);
            command(&mut p, 9, &beat);
        }
        control_of(&mut p, 1, 0, "Nobody");
        let (id, state, code) = controlled(&mut p);
        assert_eq!(
            (1, REFUSED_AS_WRONG),
            (id, (state, code)),
            "a hundred COMMANDs past the bucket of 32, and the link answers on: nothing of them came back"
        );
    }

    #[test]
    fn an_unknown_world_a_held_id_and_a_seventeenth_id_are_protocol_errors() {
        let e = Endpoint::up();
        let mut world = page(&e, &token(&["Alpha"]));
        control_of(&mut world, 0, 5, "Alpha");
        assert_eq!(wire::PROTOCOL_ERROR, world.error(), "a world the JVM has not");

        let mut twice = page(&e, &token(&["Alpha"]));
        control_of(&mut twice, 0, 0, "Alpha");
        control_of(&mut twice, 0, 0, "Alpha");
        assert_eq!(wire::PROTOCOL_ERROR, twice.error(), "an id the link holds");

        let names: Vec<String> = (0..17).map(|i| format!("Name{i}")).collect();
        let held: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut many = page(&e, &token(&held));
        for (i, n) in names.iter().enumerate().take(16) {
            control_of(&mut many, i as u64, 0, n);
        }
        control_of(&mut many, 16, 0, &names[16]);
        assert_eq!(wire::PROTOCOL_ERROR, many.error(), "at most 16 ids a link");
    }

    #[test]
    fn commands_are_whole_custom_packets() {
        let mut two = Vec::new();
        walk(&mut two, 120, 650);
        heartbeat(&mut two);
        let frames = map_control::frames(&two).expect("two packets");
        assert_eq!(2, frames.len());
        assert_eq!(WALK, frames[0].opcode);
        assert_eq!(4, frames[0].payload.len());
        assert!(frames[0].map && frames[0].joined, "a map control's, read as a joined player's");
        assert_eq!(HEARTBEAT, frames[1].opcode);
        assert!(map_control::frames(&two[..two.len() - 1]).is_none(), "a packet cut short");
        assert!(map_control::frames(&[0, 0, 67]).is_none(), "a length of nothing");
        assert!(map_control::frames(&[]).is_none(), "no packet");
    }

    #[test]
    fn a_command_is_handled_only_where_the_sessions_own_family_sends_its_op() {
        assert!(codecs::sends(Family::Custom, Op::WalkToPoint));
        assert!(codecs::sends(Family::R235, Op::WalkToPoint));
        assert!(codecs::sends(Family::R69, Op::WalkToPoint));
        assert!(codecs::sends(Family::Custom, Op::BankSavePreset));
        assert!(!codecs::sends(Family::R203, Op::BankSavePreset), "a custom op no authentic client sends");
        assert!(!codecs::sends(Family::R69, Op::InterfaceOptions));
    }
}
