//! The wires in front of the game: a PROXY protocol header, the WebSocket upgrade and its frames, a bot transport
//! link, and the custom client's frames a map control's COMMAND carries.

use fastrsc_bot_transport::session::Kind;
use fastrsc_bot_transport::wire::{self, Out};
use fastrsc_bot_transport::{BotLink, BotSettings, BotTransport, Hooks, Pipe, World};
use fastrsc_net::event::Connection;
use fastrsc_net::proxy;
use fastrsc_net::ws::handshake::{self, Answer, Head, Options, Permits};
use fastrsc_net::ws::{self, Link};
use std::io;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A stream's opening read for a PROXY header, v1 or v2, in pieces as a socket brings them, the stream ending or not.
pub fn proxy_header(data: &[u8]) {
    if data.is_empty() {
        return;
    }
    let (seed, rest) = (data[0], &data[1..]);
    let mut buf = Vec::new();
    for p in super::pieces(rest, seed) {
        buf.extend_from_slice(p);
        match proxy::read(&buf, false) {
            proxy::Read::Incomplete => {}
            proxy::Read::Done { used, .. } | proxy::Read::Refused { used, .. } => {
                assert!(used <= buf.len(), "{used} of {} bytes used", buf.len());
                return;
            }
        }
    }
    if let proxy::Read::Done { used, .. } | proxy::Read::Refused { used, .. } = proxy::read(&buf, true) {
        assert!(used <= buf.len(), "{used} of {} bytes used", buf.len());
    }
}

fn options(mode: u8) -> Options {
    let mut o = if mode & 1 != 0 {
        Options::new("/game", &["x-forwarded-for", "cf-connecting-ip"], &["https://example.org"])
    } else {
        Options::upstream()
    };
    o.bot_transport = mode & 2 != 0;
    o.bot_links_only = mode & 4 != 0;
    if mode & 8 != 0 {
        o.bot_deflates = Some(Arc::new(Permits::new(4)));
    }
    o
}

/// A WebSocket port's bytes: either a whole request head of any bytes, answered; or an upgrade the target makes (the
/// game's wire or a bot link, with `permessage-deflate`, `deflate-frame` or neither) and then any bytes as its frames,
/// in pieces, the server's writes and a close between them.
pub fn websocket(data: &[u8]) {
    if data.len() < 3 {
        return;
    }
    let (mode, how, seed) = (data[0], data[1], data[2]);
    let rest = &data[3..];
    let o = options(mode);
    if how & 0x80 != 0 {
        match handshake::head(rest, how & 0x40 != 0) {
            Head::Lines { lines, used } => {
                assert!(used <= rest.len());
                drop(handshake::upgrade(&o, Some(&lines), how & 1 != 0));
            }
            Head::None => drop(handshake::upgrade(&o, None, false)),
            Head::Incomplete => {}
        }
        return;
    }
    let extension = match how % 4 {
        0 => "",
        1 => "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\n",
        2 => "Sec-WebSocket-Extensions: deflate-frame\r\n",
        _ => "Sec-WebSocket-Extensions: permessage-deflate; server_no_context_takeover; client_no_context_takeover\r\n",
    };
    let protocol =
        if how & 4 != 0 { format!("Sec-WebSocket-Protocol: {}\r\n", ws::BOT_SUBPROTOCOL) } else { String::new() };
    let path = if mode & 1 != 0 { "/game" } else { "/" };
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: example.org\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{protocol}{extension}\r\n"
    );
    let Head::Lines { lines, .. } = handshake::head(request.as_bytes(), false) else { return };
    let Answer::Upgraded { upgraded, .. } = handshake::upgrade(&o, Some(&lines), false) else { return };
    let mut link = Link::new(upgraded.deflate, upgraded.subprotocol.as_deref());
    let (mut stream, mut out) = (Vec::new(), Vec::new());
    for (i, p) in super::pieces(rest, seed).into_iter().enumerate() {
        let flow = link.feed(p, &mut stream, &mut out);
        stream.clear();
        out.clear();
        if how & 8 != 0 && i % 3 == 2 {
            link.write(p);
            link.flush(&mut out);
        }
        if how & 16 != 0 && i == 4 {
            link.stop_deflating();
        }
        if flow == ws::Flow::End {
            return;
        }
        assert!(link.held_capacity() <= 4 * ws::MAX_LENGTH + 2 * 1024 * 1024, "{} B held", link.held_capacity());
    }
    if how & 32 != 0 {
        let _ = link.close(1000, &mut out);
    }
}

/// The test world's hooks: every session token a launcher's, no certificate, no trusted proxy, nothing queued.
struct FuzzHooks;

impl Hooks for FuzzHooks {
    fn world(&self) -> i32 {
        1
    }

    fn config_frame(&self) -> Vec<u8> {
        vec![0, 1, 2, 3]
    }

    fn reattach(&self, _c: Arc<dyn Connection>, done: Box<dyn FnOnce(bool) + Send>) {
        done(false);
    }

    fn token_kind(&self, hash: &[u8], then: Box<dyn FnOnce(Result<Kind, String>) + Send>) {
        then(match hash.first().map(|b| b % 4) {
            Some(0) => Ok(Kind::Browser),
            Some(1) => Err("the store is down".to_string()),
            _ => Ok(Kind::Session),
        });
    }

    fn log_out(&self, c: Arc<dyn Connection>) {
        c.close();
    }

    fn log(&self, _line: &str) {}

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

    fn tls(&self) -> Option<Arc<rustls::ServerConfig>> {
        None
    }

    fn trusted_peer(&self, _peer: IpAddr) -> bool {
        false
    }
}

/// A pipe that reads the input, then its end; its writes are kept nowhere.
struct Fed {
    data: Vec<u8>,
    at: AtomicUsize,
    step: usize,
}

impl Pipe for Fed {
    fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
        let at = self.at.load(Ordering::SeqCst);
        let n = buf.len().min(self.data.len() - at).min(self.step);
        buf[..n].copy_from_slice(&self.data[at..at + n]);
        self.at.store(at + n, Ordering::SeqCst);
        Ok(n)
    }

    fn write(&self, _b: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn flush(&self) -> io::Result<()> {
        Ok(())
    }

    fn close(&self) {
        self.at.store(self.data.len(), Ordering::SeqCst);
    }
}

struct Transport {
    transport: Arc<BotTransport>,
    _world: Arc<World>,
}

fn transport(compression: bool) -> &'static Transport {
    static T: [OnceLock<Transport>; 2] = [OnceLock::new(), OnceLock::new()];
    T[usize::from(compression)].get_or_init(|| {
        let settings = BotSettings {
            enabled: true,
            queue_kib_per_player: 64,
            compression,
            upstream_web_socket: false,
            ..BotSettings::off()
        };
        let transport = BotTransport::new(settings, "fuzz");
        let world = transport.attach(Arc::new(FuzzHooks), Arc::new(|_| {}), Box::new(|| 0));
        Transport { transport, _world: world }
    })
}

/// A session token of a login token's shape.
const SESSION: &str = "Abcdefghij0123456789";

/// A launcher's bytes on a bot transport link from loopback, read by the link's own reader thread to their end: raw,
/// or after the preamble and a HELLO the target makes (offering zstd or not), the rest the client's frames.
pub fn bot_link(data: &[u8]) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if data.len() < 2 {
        return;
    }
    let (mode, step) = (data[0], 1 + data[1] as usize);
    let mut bytes = Vec::new();
    if mode & 1 == 0 {
        bytes.extend_from_slice(&wire::PREAMBLE);
        let mut hello = Out::new().str("fuzz").str(SESSION);
        if mode & 2 != 0 {
            hello = hello.uv(wire::ZSTD).u8(wire::MIN_WINDOW_LOG + (mode >> 4));
        }
        bytes.extend_from_slice(&hello.control(wire::HELLO));
    }
    bytes.extend_from_slice(&data[2..]);
    let t = transport(mode & 4 != 0);
    let pipe = Fed { data: bytes, at: AtomicUsize::new(0), step };
    let link = BotLink::new(&t.transport, Box::new(pipe), "127.0.0.1", false, mode & 8 != 0);
    link.start();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !link.dead() {
        assert!(Instant::now() < deadline, "a link fed to its end did not end");
        std::thread::sleep(Duration::from_micros(200));
    }
}

/// The custom client's packets as a map control's COMMAND carries them, each read by the custom decoder.
pub fn map_frames(data: &[u8]) {
    let Some(frames) = fastrsc_server::net::map_control::frames(data) else { return };
    let mut at = 0;
    for f in &frames {
        at += f.payload.len() + 3;
        let c = super::client::Context { flags: 0, real_rsa: false };
        let mut frame = fastrsc_server::net::Frame::read(f.opcode, f.payload.clone(), f.length, f.joined);
        frame.map = f.map;
        let _ = fastrsc_server::protocol::codecs::decoder(fastrsc_server::protocol::client_profile::Family::Custom)
            .decode(&frame, &c);
    }
    assert_eq!(at, data.len(), "the frames read are the bytes given");
}
