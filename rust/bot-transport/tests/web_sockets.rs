//! The process's WebSocket ports: two realms' transports behind one port, each reached by its endpoint's path and
//! welcoming its own realm; a port a world beside it; a path served twice refused; a transport's close taking its path
//! alone away; plain requests under a routed prefix handed to their service, and under an awaited one answered an error
//! no cache keeps until it is routed.
//! A deliberate deviation (design §2, D-bot-transport).

mod common;

use common::*;
use fastrsc_bot_transport::wire::{self, In};
use fastrsc_bot_transport::{BotTransport, WebSockets, World};
use fastrsc_net::trusted::NoPeers;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

const LOOPBACK: Option<IpAddr> = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));

fn realm(name: &str, world: i32, sockets: &Arc<WebSockets>) -> (Arc<BotTransport>, Arc<World>) {
    let t = BotTransport::new(settings(64, true), name);
    t.web_sockets(sockets.clone());
    let w = t.attach(TestHooks::new(world, &[0, 3, 19], |_| {}), Arc::new(|_| {}), Box::new(|| 1));
    (t, w)
}

fn open(t: &BotTransport, port: u16, name: &str) -> std::io::Result<u16> {
    t.listen_web_socket(LOOPBACK, port, name, Arc::new(NoPeers), &[], &[])
}

/// The upgrade of `path` asking for a bot link: the status line, and the stream after the response's head.
fn upgrade(port: u16, path: &str) -> (String, TcpStream) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Protocol: fastrsc-bot.1\r\n\r\n"
    )
    .unwrap();
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap() == 1 {
        head.push(b[0]);
    }
    let head = String::from_utf8(head).unwrap();
    (head.lines().next().unwrap_or_default().to_string(), s)
}

/// A masked binary frame of `payload`, as a client sends one.
fn send(s: &mut TcpStream, payload: &[u8]) {
    let mut f = vec![0x82u8];
    match payload.len() {
        n if n < 126 => f.push(0x80 | n as u8),
        n => {
            f.push(0x80 | 126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
    }
    let mask = [1u8, 2, 3, 4];
    f.extend_from_slice(&mask);
    f.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    s.write_all(&f).unwrap();
}

/// The stream's bytes, read off the server's binary frames until `n` are had.
fn stream(s: &mut TcpStream, n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while out.len() < n {
        let mut h = [0u8; 2];
        s.read_exact(&mut h).unwrap();
        let length = match h[1] & 0x7F {
            126 => {
                let mut l = [0u8; 2];
                s.read_exact(&mut l).unwrap();
                u16::from_be_bytes(l) as usize
            }
            127 => {
                let mut l = [0u8; 8];
                s.read_exact(&mut l).unwrap();
                u64::from_be_bytes(l) as usize
            }
            l => l as usize,
        };
        let mut payload = vec![0u8; length];
        s.read_exact(&mut payload).unwrap();
        out.extend_from_slice(&payload);
    }
    out
}

/// The realm WELCOME names on a link upgraded on `path`.
fn welcomed(port: u16, path: &str) -> String {
    let (status, mut s) = upgrade(port, path);
    assert_eq!("HTTP/1.1 101 Switching Protocols", status, "{path}");
    send(&mut s, &hello("test/1", SESSION, 0, 0));
    let mut bytes = Vec::new();
    loop {
        bytes.extend(stream(&mut s, 1));
        let mut input = &bytes[..];
        while let Ok(Some(f)) = wire::read(&mut input, wire::MAX_FRAME) {
            if !f.data() && f.kind() == wire::WELCOME {
                let mut w = In::new(&f.payload);
                w.uv().unwrap();
                w.uv().unwrap();
                return w.str(64).unwrap();
            }
        }
    }
}

#[test]
fn realms_share_one_port_each_reached_by_its_path() {
    let sockets = WebSockets::new();
    let (radium, _r) = realm("radium", 1, &sockets);
    let (kimchi, _k) = realm("kimchi", 1001, &sockets);
    let port = open(&radium, 0, "radium-1").unwrap();
    assert_eq!(port, open(&kimchi, port, "kimchi-1").unwrap(), "the process's port joined");
    assert_eq!(port, open(&radium, port, "radium-1").unwrap(), "the same endpoint again is the one open");
    assert_eq!(vec!["/ws/kimchi-1", "/ws/radium-1"], sockets.on(port).unwrap().paths());

    assert_eq!("radium", welcomed(port, "/ws/radium-1"));
    assert_eq!("kimchi", welcomed(port, "/ws/KIMCHI-1"), "a path is any case");
    assert_eq!("HTTP/1.1 200 OK", upgrade(port, "/ws/cabbage-1").0, "a path no route serves is no upgrade");

    let taken = open(&kimchi, port, "radium-1").unwrap_err().to_string();
    assert!(taken.contains("served already"), "{taken}");
    let moved = open(&radium, port + 1, "radium-1").unwrap_err().to_string();
    assert!(moved.contains("is served on port"), "{moved}");

    radium.close();
    assert_eq!("HTTP/1.1 200 OK", upgrade(port, "/ws/radium-1").0, "a closed transport's path is gone");
    assert_eq!("kimchi", welcomed(port, "/ws/kimchi-1"), "the other realm's plays on");
    kimchi.close();
    assert!(until(Duration::from_secs(10), || TcpStream::connect(("127.0.0.1", port)).is_err()), "the port closed");
}

#[test]
fn a_world_may_take_a_port_of_its_own() {
    let sockets = WebSockets::new();
    let (radium, _r) = realm("radium", 1, &sockets);
    let (two, _w) = realm("radium", 2, &sockets);
    let port = open(&radium, 0, "radium-1").unwrap();
    let own = open(&two, 0, "world-2").unwrap();
    assert_ne!(port, own);
    assert_eq!("radium", welcomed(port, "/ws/radium-1"));
    assert_eq!("radium", welcomed(own, "/ws/world-2"));
    assert_eq!("HTTP/1.1 200 OK", upgrade(own, "/ws/radium-1").0, "each port serves its own paths");
    radium.close();
    two.close();
}

/// Answers each request on its connection with its path and the bytes it was handed with, keeping the connection
/// for the next, as a keep-alive server does.
struct Echo;

impl fastrsc_net::ws::HttpService for Echo {
    fn serve(&self, mut conn: Box<dyn fastrsc_net::ws::HttpConn>, head: Vec<u8>) {
        conn.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut seen = head;
        loop {
            while let Some(end) = seen.windows(4).position(|w| w == b"\r\n\r\n") {
                let request: Vec<u8> = seen.drain(..end + 4).collect();
                let line = String::from_utf8_lossy(&request).lines().next().unwrap_or_default().to_string();
                let body = format!("{line} from {}", conn.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default());
                write!(conn, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len()).unwrap();
                conn.flush().unwrap();
            }
            let mut b = [0u8; 1024];
            match conn.read(&mut b) {
                Ok(0) | Err(_) => return,
                Ok(n) => seen.extend_from_slice(&b[..n]),
            }
        }
    }
}

/// A response's head and its body of `content-length` bytes, read off `s`.
fn response(s: &mut TcpStream) -> (String, String) {
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap() == 1 {
        head.push(b[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let length: usize =
        head.lines().find_map(|l| l.strip_prefix("content-length: ")).map_or(0, |n| n.trim().parse().unwrap());
    let mut body = vec![0u8; length];
    s.read_exact(&mut body).unwrap();
    (head.lines().next().unwrap_or_default().to_string(), String::from_utf8(body).unwrap())
}

#[test]
fn plain_requests_under_a_prefix_go_to_its_service_and_upgrades_beside_them_play_on() {
    let sockets = WebSockets::new();
    let (radium, _r) = realm("radium", 1, &sockets);
    let port = open(&radium, 0, "radium-1").unwrap();
    let listener = sockets.on(port).unwrap();
    listener.route_http("/api/", Arc::new(Echo)).unwrap();
    let twice = listener.route_http("/api/", Arc::new(Echo)).unwrap_err();
    assert!(twice.contains("served already"), "{twice}");

    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    // Two requests in one write: the second is among the bytes handed over with the first.
    s.write_all(b"GET /api/worlds HTTP/1.1\r\nHost: x\r\n\r\nGET /api/realms/players?x=1 HTTP/1.1\r\nHost: x\r\n\r\n")
        .unwrap();
    assert_eq!(("HTTP/1.1 200 OK".into(), "GET /api/worlds HTTP/1.1 from 127.0.0.1".into()), response(&mut s));
    assert_eq!(
        ("HTTP/1.1 200 OK".into(), "GET /api/realms/players?x=1 HTTP/1.1 from 127.0.0.1".into()),
        response(&mut s)
    );
    s.write_all(b"POST /api/cards HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    assert_eq!(
        ("HTTP/1.1 200 OK".into(), "POST /api/cards HTTP/1.1 from 127.0.0.1".into()),
        response(&mut s),
        "the connection is the service's, kept alive"
    );

    assert_eq!("radium", welcomed(port, "/ws/radium-1"), "an upgrade beside it");
    assert_eq!("HTTP/1.1 200 OK", upgrade(port, "/api/worlds").0, "an upgrade under the prefix is no plain request");
    let mut other = TcpStream::connect(("127.0.0.1", port)).unwrap();
    other.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    other.write_all(b"GET /other HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut answer = String::new();
    other.read_to_string(&mut answer).unwrap();
    assert_eq!(
        "HTTP/1.1 200 OK\r\ncache-control: no-store\r\n\r\n", answer,
        "a plain request under no prefix is answered as before, kept by no cache"
    );

    listener.unroute_http("/api/");
    let mut gone = TcpStream::connect(("127.0.0.1", port)).unwrap();
    gone.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    gone.write_all(b"GET /api/worlds HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut answer = String::new();
    gone.read_to_string(&mut answer).unwrap();
    assert_eq!(
        "HTTP/1.1 200 OK\r\ncache-control: no-store\r\n\r\n", answer,
        "an unrouted prefix's requests are answered as before"
    );
    drop(listener);
    radium.close();
}

/// The answer to a plain `GET path` on `port`, whole, the port closing after it.
fn plain(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn an_awaited_prefix_answers_an_error_no_cache_keeps_until_its_service_is_routed() {
    const STARTING: &str =
        "HTTP/1.1 503 Service Unavailable\r\ncache-control: no-store\r\nretry-after: 1\r\ncontent-length: 0\r\n\r\n";
    let sockets = WebSockets::new();
    let (radium, _r) = realm("radium", 1, &sockets);
    let before = open(&radium, 0, "radium-1").unwrap();
    sockets.await_http(&["/api/worlds", "/api/realms/"]);
    let (kimchi, _k) = realm("kimchi", 1001, &sockets);
    let after = open(&kimchi, 0, "kimchi-1").unwrap();
    for port in [before, after] {
        assert_eq!(STARTING, plain(port, "/api/worlds"), "the world list on a port opened before and after");
        assert_eq!(STARTING, plain(port, "/api/realms/players"));
        assert_eq!(
            "HTTP/1.1 200 OK\r\ncache-control: no-store\r\n\r\n",
            plain(port, "/other"),
            "a path under no prefix as before"
        );
    }
    assert_eq!("radium", welcomed(before, "/ws/radium-1"), "the endpoints meanwhile");

    let listener = sockets.on(before).unwrap();
    listener.route_http("/api/worlds", Arc::new(Echo)).unwrap();
    let mut s = TcpStream::connect(("127.0.0.1", before)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s.write_all(b"GET /api/worlds HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    assert_eq!(("HTTP/1.1 200 OK".into(), "GET /api/worlds HTTP/1.1 from 127.0.0.1".into()), response(&mut s));
    assert_eq!(STARTING, plain(before, "/api/realms/players"), "a prefix still awaited");
    listener.unroute_http("/api/worlds");
    assert_eq!(STARTING, plain(before, "/api/worlds"), "awaited again once its service is gone");
    drop(listener);
    radium.close();
    kimchi.close();
}
