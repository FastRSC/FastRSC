//! The WebSocket port over real sockets, as Java's `WebSocketWireTest` and `WebSocketInflateBoundTest` hold it: the
//! order of a close after writes, the close wait, TLS beside plain, the deadlines, the bot links' permits and the
//! bound on what a message inflates to. What the wire answers byte for byte is `wire.rs`'s, from Java's transcripts.

mod common;

use common::{Events, fixture, quiet};
use fastrsc_net::conn::Conn;
use fastrsc_net::event::{Connection, NetEvent, Transport};
use fastrsc_net::socket::{BotLinks, PendingLink, SocketTransport, WebSocketWire};
use fastrsc_net::tls::Tls;
use fastrsc_net::ws::{self, Options, Permits};
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const SOON: Duration = Duration::from_secs(10);
const CONFIG_REQUEST: [u8; 3] = [0, 1, 19];
const PACKET: [u8; 5] = [0, 3, 45, 7, 8];
const KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";

fn alone() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn tls() -> Option<Arc<rustls::ServerConfig>> {
    static TLS: OnceLock<Tls> = OnceLock::new();
    Some(TLS.get_or_init(|| Tls::load(fixture("cert.pem").as_ref(), fixture("key.pem").as_ref()).unwrap()).get())
}

fn wire(options: Options) -> WebSocketWire {
    WebSocketWire::new(Arc::new(tls), options)
}

struct Host {
    t: SocketTransport,
    events: Arc<Events>,
    ws: u16,
}

fn host() -> Host {
    let t = SocketTransport::new(false, quiet());
    let events = Events::new();
    t.start(0, events.sink()).unwrap();
    let ws = t.listen(0, wire(Options::upstream())).unwrap();
    Host { t, events, ws }
}

/// A verifier that takes the fixture's self-signed certificate.
#[derive(Debug)]
struct AnyCertificate(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

trait Socket: Read + Write + Send {}

impl<T: Read + Write + Send> Socket for T {}

struct Frame {
    opcode: u8,
    compressed: bool,
    payload: Vec<u8>,
    wire_length: usize,
}

/// A WebSocket client by hand: what it sends is masked, and compressed once `deflate` is set.
struct Client {
    s: Box<dyn Socket>,
    response: String,
    deflate: bool,
    deflater: Compress,
    inflater: Decompress,
}

impl Client {
    fn new(port: u16, over_tls: bool) -> Client {
        let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
        tcp.set_read_timeout(Some(SOON)).unwrap();
        tcp.set_nodelay(true).unwrap();
        let s: Box<dyn Socket> = if over_tls {
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = rustls::ClientConfig::builder_with_provider(provider.clone())
                .with_safe_default_protocol_versions()
                .unwrap()
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
                .with_no_client_auth();
            let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
            let session = rustls::ClientConnection::new(Arc::new(config), name).unwrap();
            Box::new(rustls::StreamOwned::new(session, tcp))
        } else {
            Box::new(tcp)
        };
        Client {
            s,
            response: String::new(),
            deflate: false,
            deflater: Compress::new(Compression::default(), false),
            inflater: Decompress::new(false),
        }
    }

    /// Sends the request's lines and reads the answer's head; its status.
    fn request(&mut self, lines: &[&str]) -> u16 {
        let mut head = lines.join("\r\n");
        head.push_str("\r\n\r\n");
        self.s.write_all(head.as_bytes()).unwrap();
        self.s.flush().unwrap();
        let mut got = Vec::new();
        while !got.ends_with(b"\r\n\r\n") {
            let mut b = [0u8; 1];
            self.s.read_exact(&mut b).unwrap();
            got.push(b[0]);
        }
        self.response = String::from_utf8(got).unwrap();
        self.response[9..12].parse().unwrap()
    }

    fn upgrade(&mut self, extensions: Option<&str>) -> u16 {
        let key = format!("Sec-WebSocket-Key: {KEY}");
        let asked = extensions.map(|e| format!("Sec-WebSocket-Extensions: {e}"));
        let mut lines = vec![
            "GET / HTTP/1.1",
            "Host: x",
            "Upgrade: websocket",
            "Connection: Upgrade",
            &key,
            "Sec-WebSocket-Version: 13",
        ];
        lines.extend(asked.as_deref());
        let status = self.request(&lines);
        self.deflate = self.response.contains("sec-websocket-extensions: permessage-deflate");
        status
    }

    fn send(&mut self, opcode: u8, payload: &[u8]) {
        let compress = self.deflate && opcode < 8;
        let body = if compress {
            let mut out = Vec::with_capacity(payload.len() / 500 + 1024);
            let mut at = 0;
            loop {
                let before = self.deflater.total_in();
                out.reserve(4096);
                self.deflater.compress_vec(&payload[at..], &mut out, FlushCompress::Sync).unwrap();
                at += (self.deflater.total_in() - before) as usize;
                if at == payload.len() && out.len() < out.capacity() {
                    break;
                }
            }
            assert!(out.ends_with(&[0, 0, 0xFF, 0xFF]));
            out.truncate(out.len() - 4);
            out
        } else {
            payload.to_vec()
        };
        let mut f = vec![0x80 | if compress { 0x40 } else { 0 } | opcode];
        match body.len() {
            n @ 0..126 => f.push(0x80 | n as u8),
            n @ 126..65536 => {
                f.push(0x80 | 126);
                f.extend((n as u16).to_be_bytes());
            }
            n => {
                f.push(0x80 | 127);
                f.extend((n as u64).to_be_bytes());
            }
        }
        let mask = [0x11, 0x22, 0x33, 0x44];
        f.extend(mask);
        f.extend(body.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        // A server that has closed already takes none of it.
        let _ = self.s.write_all(&f).and_then(|()| self.s.flush());
    }

    /// The next frame, inflated where it says it is compressed; none at the stream's end.
    fn read(&mut self) -> Option<Frame> {
        let mut head = [0u8; 2];
        let mut got = 0;
        while got < 2 {
            match self.s.read(&mut head[got..]) {
                Ok(0) => return None,
                Ok(n) => got += n,
                Err(e)
                    if e.kind() == std::io::ErrorKind::UnexpectedEof
                        || e.kind() == std::io::ErrorKind::ConnectionReset =>
                {
                    return None;
                }
                Err(e) => panic!("{e}"),
            }
        }
        assert_eq!(head[1] & 0x80, 0, "a server's frame is not masked");
        let mut wire_length = 2;
        let length = match head[1] {
            126 => {
                let mut b = [0u8; 2];
                self.s.read_exact(&mut b).unwrap();
                wire_length += 2;
                u16::from_be_bytes(b) as usize
            }
            127 => {
                let mut b = [0u8; 8];
                self.s.read_exact(&mut b).unwrap();
                wire_length += 8;
                u64::from_be_bytes(b) as usize
            }
            n => n as usize,
        };
        let mut payload = vec![0u8; length];
        self.s.read_exact(&mut payload).unwrap();
        wire_length += length;
        let compressed = head[0] & 0x40 != 0;
        if compressed {
            payload.extend([0, 0, 0xFF, 0xFF]);
            let mut out = Vec::new();
            let mut at = 0;
            while at < payload.len() || out.len() == out.capacity() {
                let before = self.inflater.total_in();
                out.reserve(4096);
                self.inflater.decompress_vec(&payload[at..], &mut out, FlushDecompress::Sync).unwrap();
                at += (self.inflater.total_in() - before) as usize;
            }
            payload = out;
        }
        Some(Frame { opcode: head[0] & 0x0F, compressed, payload, wire_length })
    }
}

/// The logout's `writeAndFlush(...).addListener(CLOSE)` (ActionSender.java:1146) on a WebSocket: what was queued
/// before the close, some of it before the upgrade was even answered, arrives whole and in order in binary frames,
/// then a Close of 1000, and the stream ends once the client's Close answers it; plain, over TLS, and deflated. The
/// Close is a deliberate deviation (design §2, D-ws-close).
#[test]
fn a_close_after_writes_sends_what_was_queued_first_then_ends_the_stream() {
    let _alone = alone();
    let h = host();
    for (n, how) in ["plain", "tls", "deflate"].into_iter().enumerate() {
        let mut c = Client::new(h.ws, how == "tls");
        let conn = h.events.accepted(n);
        let mut expected = Vec::new();
        let given = Arc::new(Mutex::new(0));
        for i in 0..300usize {
            let b: Vec<u8> = (0..1 + i * 37 % 4000).map(|j| (i * 31 + j) as u8).collect();
            expected.extend_from_slice(&b);
            if i % 3 == 0 {
                let length = b.len();
                let mut lent = b;
                lent.extend([0u8; 9]);
                let g = given.clone();
                conn.write_lent(lent, length, Box::new(move |_| *g.lock().unwrap() += 1));
            } else {
                conn.write(b);
            }
            if i == 100 {
                assert_eq!(c.upgrade((how == "deflate").then_some("permessage-deflate")), 101, "{how}");
            }
        }
        conn.close_after_writes();
        let mut got = Vec::new();
        let close = loop {
            let f = c.read().unwrap_or_else(|| panic!("{how}: the stream ended before the Close"));
            if f.opcode == 8 {
                break f;
            }
            assert_eq!(f.opcode, 2, "{how}: binary frames, then the Close");
            got.extend(f.payload);
        };
        assert_eq!(close.payload, [3, 0xE8], "{how}");
        c.send(8, &close.payload);
        assert!(c.read().is_none(), "{how}: the end once the Close is answered");
        assert!(got == expected, "{how}: {} bytes of {}", got.len(), expected.len());
        assert_eq!(c.deflate, how == "deflate", "{how}");
        assert_eq!(*given.lock().unwrap(), 100, "{how}: every lent buffer given back");
        h.events.closed(&conn);
    }
    h.t.close();
}

/// A server's close sends a Close of 1000 and waits for the client's (RFC 6455 §7.1.1); a client that never answers
/// has its socket closed [`ws::CLOSE_WAIT`] on: a deliberate deviation (design §2, D-ws-close).
#[test]
fn a_close_the_client_never_answers_ends_at_the_close_wait() {
    let _alone = alone();
    let h = host();
    let mut c = Client::new(h.ws, false);
    assert_eq!(c.upgrade(None), 101);
    let conn = h.events.accepted(0);
    // The Pong is the sign the upgrade is done on the server's side, else the close is one before the upgrade, which
    // sends no Close.
    c.send(9, &[1]);
    assert_eq!(c.read().unwrap().opcode, 10);
    let start = Instant::now();
    conn.close();
    let close = c.read().unwrap();
    assert_eq!((close.opcode, close.payload), (8, vec![3, 0xE8]));
    c.send(2, &CONFIG_REQUEST);
    assert!(c.read().is_none(), "nothing more, data after the Close dropped");
    let waited = start.elapsed();
    assert!(
        waited >= ws::CLOSE_WAIT - Duration::from_millis(100) && waited < ws::CLOSE_WAIT + Duration::from_secs(3),
        "{waited:?}"
    );
    h.events.closed(&conn);
    assert!(h.events.frames(conn.ordinal()).is_empty());
    h.t.close();
}

#[test]
fn tls_and_plain_share_the_port() {
    let _alone = alone();
    let h = host();
    for (n, over_tls) in [true, false].into_iter().enumerate() {
        let mut c = Client::new(h.ws, over_tls);
        assert_eq!(c.upgrade(None), 101);
        let conn = h.events.accepted(n);
        assert!(conn.web_socket());
        c.send(2, &[CONFIG_REQUEST.as_slice(), &PACKET].concat());
        common::until(SOON, "its two frames", || h.events.frames(conn.ordinal()).len() == 2);
        assert_eq!(conn.handshake().map(|s| s.tls), Some(over_tls));
        let frames = h.events.frames(conn.ordinal());
        assert_eq!((frames[0].opcode, frames[0].payload.as_slice(), frames[0].wire_bytes), (19, &[][..], 3));
        assert_eq!((frames[1].opcode, frames[1].payload.as_slice(), frames[1].wire_bytes), (45, &[7, 8][..], 5));
        conn.write(PACKET.to_vec());
        assert_eq!(c.read().unwrap().payload, PACKET);
        drop(c);
        h.events.closed(&conn);
    }
    h.t.close();
}

/// A TLS record's first five bytes and nothing more: the handshake's deadline (SslHandler's 10 s, here shortened)
/// closes the connection, as Netty's handshake timeout closes the channel.
#[test]
fn a_tls_handshake_that_never_finishes_is_closed_at_its_deadline() {
    let _alone = alone();
    let h = host();
    let mut short = wire(Options::upstream());
    short.handshake_timeout = Duration::from_millis(300);
    let port = h.t.listen(0, short).unwrap();
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(SOON)).unwrap();
    let conn = h.events.accepted(0);
    let start = Instant::now();
    s.write_all(&[22, 3, 1, 0, 50]).unwrap();
    h.events.closed(&conn);
    let waited = start.elapsed();
    assert!(waited >= Duration::from_millis(250) && waited < Duration::from_secs(3), "{waited:?}");
    assert_eq!(s.read(&mut [0u8; 8]).unwrap(), 0);
    h.t.close();
}

/// A connection the filter refuses is closed at once, as channelRegistered closes it
/// (RSCConnectionHandler.java:129-133), though its upgrade has not come.
#[test]
fn a_close_before_the_upgrade_ends_the_connection_at_once() {
    let _alone = alone();
    let h = host();
    let mut s = TcpStream::connect(("127.0.0.1", h.ws)).unwrap();
    s.set_read_timeout(Some(SOON)).unwrap();
    let conn = h.events.accepted(0);
    s.write_all(b"GET / HTTP/1.1\r\n").unwrap();
    // Read before the close, or the kernel resets the connection for the bytes left unread.
    std::thread::sleep(Duration::from_millis(100));
    conn.close();
    assert_eq!(s.read(&mut [0u8; 8]).unwrap(), 0);
    h.events.closed(&conn);
    h.t.close();
}

/// A bot link as its host holds it: what it read, and its end.
struct Held {
    conn: Arc<Conn>,
    read: Receiver<Vec<u8>>,
    ended: Receiver<()>,
}

struct Links(Mutex<Sender<Held>>);

impl BotLinks for Links {
    fn take(&self, link: PendingLink, _host: String) {
        let (read_tx, read) = channel();
        let (ended_tx, ended) = channel();
        let conn = link.start(
            Box::new(move |b| read_tx.send(b.to_vec()).is_ok()),
            Box::new(move || {
                let _ = ended_tx.send(());
            }),
        );
        self.0.lock().unwrap().send(Held { conn, read, ended }).unwrap();
    }
}

fn bot_client(port: u16, extensions: &str) -> Client {
    let mut c = Client::new(port, false);
    let key = format!("Sec-WebSocket-Key: {KEY}");
    let protocol = format!("Sec-WebSocket-Protocol: {}", ws::BOT_SUBPROTOCOL);
    let asked = format!("Sec-WebSocket-Extensions: {extensions}");
    let lines = [
        "GET / HTTP/1.1",
        "Host: x",
        "Upgrade: websocket",
        "Connection: Upgrade",
        &key,
        "Sec-WebSocket-Version: 13",
        &protocol,
        &asked,
    ];
    assert_eq!(c.request(&lines), 101);
    c
}

/// A bot link is granted `permessage-deflate` alone, never `deflate-frame`, while a permit is free: its messages
/// compressed in one context, what its client compresses read; past the permits its upgrade grants none. A link's
/// permit is given back when it stops deflating, its later messages sent with RSV1 clear, or when it ends; with no
/// permits a bot link is granted none. A deliberate deviation (design §2, D-browser-link).
#[test]
fn a_bot_link_is_granted_permessage_deflate_while_a_permit_is_free() {
    let _alone = alone();
    let h = host();
    let (tx, links) = channel();
    h.t.bot_links(Arc::new(Links(Mutex::new(tx))));
    let permits = Arc::new(Permits::new(1));
    let mut options = Options::upstream();
    options.bot_transport = true;
    options.bot_deflates = Some(permits.clone());
    let port = h.t.listen(0, wire(options.clone())).unwrap();
    let offer = "x-webkit-deflate-frame, permessage-deflate; client_max_window_bits";
    let reply = b"the same bytes, twice, so the second is mostly a back reference";
    {
        let mut a = bot_client(port, offer);
        let la = links.recv_timeout(SOON).unwrap();
        let b = bot_client(port, offer);
        assert!(a.response.contains("sec-websocket-extensions: permessage-deflate\r\n"), "{}", a.response);
        assert!(!b.response.contains("sec-websocket-extensions"), "{}", b.response);
        let _lb = links.recv_timeout(SOON).unwrap();
        let mut sizes = [0usize; 2];
        for size in sizes.iter_mut() {
            la.conn.message(reply.to_vec());
            let f = a.read().unwrap();
            assert!(f.compressed);
            assert_eq!(f.payload, reply);
            *size = f.wire_length;
        }
        assert!(sizes[1] < sizes[0] / 2, "the second message refers back to the first: {sizes:?}");
        a.deflate = true;
        a.send(2, &PACKET);
        assert_eq!(la.read.recv_timeout(SOON).unwrap(), PACKET);
        la.conn.stop_deflating();
        la.conn.message(reply.to_vec());
        let plain = a.read().unwrap();
        assert!(!plain.compressed);
        assert_eq!(plain.payload, reply);
        a.send(2, &PACKET);
        assert_eq!(la.read.recv_timeout(SOON).unwrap(), PACKET);
        assert!(h.events.all().is_empty(), "a bot link is no connection of the world's");
    }
    let lc = {
        let c = bot_client(port, offer);
        assert!(
            c.response.contains("sec-websocket-extensions: permessage-deflate\r\n"),
            "the stopped link's permit back: {}",
            c.response
        );
        links.recv_timeout(SOON).unwrap()
    };
    lc.ended.recv_timeout(SOON).expect("the link's end told");
    common::until(SOON, "the ended link's permit back", || permits.available() == 1);
    options.bot_deflates = None;
    let none = h.t.listen(0, wire(options)).unwrap();
    let d = bot_client(none, offer);
    assert!(!d.response.contains("sec-websocket-extensions"), "{}", d.response);
    h.t.close();
}

/// The most a message may inflate to.
const BOUND: usize = ws::MAX_LENGTH;

/// `length` bytes of [`PACKET`] end to end, the last one cut where the length falls.
fn packets(length: usize) -> Vec<u8> {
    PACKET.iter().copied().cycle().take(length).collect()
}

fn deflating(h: &Host) -> (Client, Arc<dyn Connection>) {
    let mut c = Client::new(h.ws, false);
    assert_eq!(c.upgrade(Some("permessage-deflate")), 101);
    assert!(c.deflate, "{}", c.response);
    (c, h.events.accepted(0))
}

/// A deliberate deviation (design §2, U6).
#[test]
fn a_message_that_inflates_to_the_bound_is_read() {
    let _alone = alone();
    let h = host();
    let (mut c, conn) = deflating(&h);
    // 13107 whole packets and the first byte of the next, whose other four the second message brings.
    let all = packets(BOUND + 4);
    c.send(2, &all[..BOUND]);
    common::until(SOON, "the first message's packets", || {
        conn.bytes_handled() == (BOUND - 1) as u64 && h.events.frames(conn.ordinal()).len() == BOUND / PACKET.len()
    });
    c.send(2, &all[BOUND..]);
    common::until(SOON, "the connection reading on", || conn.bytes_handled() == (BOUND + 4) as u64);
    let frames = h.events.frames(conn.ordinal());
    assert_eq!(frames.len(), BOUND / PACKET.len() + 1);
    assert!(frames.iter().all(|f| f.opcode == 45 && f.payload == [7, 8]));
    // The stream's context is kept across the two, so the connection is whole: a ping is answered.
    c.send(9, &[1]);
    assert_eq!(c.read().unwrap().opcode, 10);
    h.t.close();
}

/// A deliberate deviation (design §2, U6).
#[test]
fn a_message_that_inflates_one_byte_past_the_bound_closes_the_connection() {
    let _alone = alone();
    let h = host();
    let (mut c, conn) = deflating(&h);
    c.send(2, &packets(BOUND + 1));
    h.events.closed(&conn);
    assert!(h.events.frames(conn.ordinal()).is_empty(), "none of its packets is read");
    assert!(c.read().is_none(), "closed, nothing sent");
    h.t.close();
}

/// 32 MiB of zeros in a frame of some 32 KiB, which the frame's own length check lets through. A deliberate
/// deviation (design §2, U6).
#[test]
fn a_small_frame_of_compressed_zeros_closes_the_connection() {
    let _alone = alone();
    let h = host();
    let (mut c, conn) = deflating(&h);
    c.send(2, &vec![0u8; 32 << 20]);
    h.events.closed(&conn);
    assert!(h.events.frames(conn.ordinal()).is_empty(), "nothing of it is read");
    assert!(c.read().is_none(), "closed, nothing sent");
    h.t.close();
}

/// A client not written here, tungstenite's, upgrades and exchanges binary messages, pings and the closing handshake
/// with the wire.
#[test]
fn a_client_library_upgrades_and_exchanges_messages() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let _alone = alone();
    let h = host();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let mut request = format!("ws://127.0.0.1:{}/", h.ws).into_client_request().unwrap();
        request.headers_mut().insert("Sec-WebSocket-Protocol", "binary".parse().unwrap());
        let tcp = tokio::net::TcpStream::connect(("127.0.0.1", h.ws)).await.unwrap();
        let (mut socket, response) = tokio_tungstenite::client_async(request, tcp).await.expect("the upgrade");
        assert_eq!(response.status(), 101);
        assert_eq!(response.headers().get("sec-websocket-protocol").unwrap(), "binary");
        let conn = h.events.accepted(0);
        socket.send(Message::Binary([CONFIG_REQUEST.as_slice(), &PACKET[..2]].concat().into())).await.unwrap();
        socket.send(Message::Binary(PACKET[2..].to_vec().into())).await.unwrap();
        socket.send(Message::Ping(vec![9, 9].into())).await.unwrap();
        conn.write(PACKET.to_vec());
        conn.write(CONFIG_REQUEST.to_vec());
        let mut got = Vec::new();
        let mut ponged = false;
        while got.len() < 8 || !ponged {
            match tokio::time::timeout(SOON, socket.next()).await.expect("a message").unwrap().unwrap() {
                Message::Binary(b) => got.extend_from_slice(&b),
                Message::Pong(p) => {
                    assert_eq!(&p[..], [9, 9]);
                    ponged = true;
                }
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(got, [PACKET.as_slice(), &CONFIG_REQUEST].concat());
        let frames = h.events.frames(conn.ordinal());
        assert_eq!(frames.iter().map(|f| f.opcode).collect::<Vec<_>>(), [19, 45]);
        conn.close_after_writes();
        match tokio::time::timeout(SOON, socket.next()).await.expect("the Close").unwrap().unwrap() {
            Message::Close(Some(frame)) => assert_eq!(u16::from(frame.code), 1000),
            other => panic!("{other:?}"),
        }
        // tungstenite answers the Close itself; the stream then ends.
        let _ = socket.flush().await;
        assert!(tokio::time::timeout(SOON, socket.next()).await.expect("the end").is_none_or(|m| m.is_err()));
        h.events.closed(&conn);
    });
    h.t.close();
    let _ = NetEvent::Closed;
}

/// A message lent ([`Conn::message_lent`]) goes on the wire as the copied one does, frame for frame, deflated or not, a
/// stretch of its buffer alone; the buffer comes back, the same allocation, once written: the link's batches go from
/// their buffer to the socket with no copy.
#[test]
fn a_lent_message_is_framed_as_a_copied_one_and_its_buffer_comes_back() {
    let _alone = alone();
    let h = host();
    let (tx, links) = channel();
    h.t.bot_links(Arc::new(Links(Mutex::new(tx))));
    let mut options = Options::upstream();
    options.bot_transport = true;
    options.bot_deflates = Some(Arc::new(Permits::new(1)));
    let port = h.t.listen(0, wire(options)).unwrap();
    let body: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
    for offer in ["permessage-deflate; client_max_window_bits", "none"] {
        let mut c = bot_client(port, offer);
        let l = links.recv_timeout(SOON).unwrap();
        for (from, to) in [(0, 5), (3, 200), (0, body.len())] {
            l.conn.message(body[from..to].to_vec());
            let copied = c.read().unwrap();
            let (back_tx, back) = channel();
            let mut buf = Vec::with_capacity(body.len() + 64);
            buf.extend_from_slice(&body);
            let at = buf.as_ptr() as usize;
            assert!(l.conn.message_lent(buf, from, to, Box::new(move |b| back_tx.send(b).unwrap())));
            let lent = c.read().unwrap();
            assert_eq!(copied.payload, &body[from..to], "{offer}");
            assert_eq!(
                (copied.opcode, copied.compressed, &copied.payload),
                (lent.opcode, lent.compressed, &lent.payload),
                "{offer} {from}..{to}"
            );
            if !copied.compressed {
                assert_eq!(copied.wire_length, lent.wire_length, "{offer} {from}..{to}: the same frame");
            }
            let returned = back.recv_timeout(SOON).unwrap();
            assert_eq!(at, returned.as_ptr() as usize, "the same buffer back");
        }
        assert!(l.conn.message_lent(Vec::new(), 0, 0, Box::new(|_| {})), "nothing lent is nothing sent");
        l.conn.message(b"after".to_vec());
        assert_eq!(c.read().unwrap().payload, b"after");
    }
}
