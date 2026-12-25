//! A WebSocket endpoint as Spring's `WebSocketHttpRequestHandler` registers one (`WebSocketConfigurer`) and Tomcat's
//! WebSocket container runs it: the handshake interceptors in their order, then `DefaultHandshakeHandler`'s checks
//! and answers (AbstractHandshakeHandler.java's `doHandshake`), Tomcat's own (UpgradeUtil.java's `doUpgrade`), and the
//! `101` it answers, after which the connection is handed over ([`Response::upgrade`]). The session then reads frames
//! as Tomcat's `WsFrameServer` does (a frame it refuses closes the connection at once, after a close frame saying why)
//! and calls the [`WebSocketHandler`] as Spring's `StandardWebSocketHandlerAdapter`
//! and `TextWebSocketHandler` do, a message whole (`MessageHandler.Whole`); it writes as `WsRemoteEndpointImplBase`
//! does, a text in frames of at most 8192 bytes.
//!
//! Frames are read with tungstenite's `FrameSocket`. Tomcat negotiates `permessage-deflate` when a browser offers it;
//! this negotiates no extension, so frames go uncompressed.

use std::any::Any;
use std::collections::HashMap;
use std::io::{self, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha1::{Digest, Sha1};
use tungstenite::protocol::frame::coding::{Control, Data, OpCode};
use tungstenite::protocol::frame::{Frame, FrameHeader, FrameSocket};

use super::request::Request;
use super::response::Response;

/// `CloseStatus`: a close frame's code and reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloseStatus {
    pub code: u16,
    pub reason: Option<String>,
}

impl CloseStatus {
    pub const NORMAL: CloseStatus = CloseStatus { code: 1000, reason: None };
    pub const GOING_AWAY: CloseStatus = CloseStatus { code: 1001, reason: None };
    pub const PROTOCOL_ERROR: CloseStatus = CloseStatus { code: 1002, reason: None };
    pub const NOT_ACCEPTABLE: CloseStatus = CloseStatus { code: 1003, reason: None };
    pub const NO_STATUS_CODE: CloseStatus = CloseStatus { code: 1005, reason: None };
    pub const NO_CLOSE_FRAME: CloseStatus = CloseStatus { code: 1006, reason: None };
    pub const BAD_DATA: CloseStatus = CloseStatus { code: 1007, reason: None };
    pub const POLICY_VIOLATION: CloseStatus = CloseStatus { code: 1008, reason: None };
    pub const TOO_BIG_TO_PROCESS: CloseStatus = CloseStatus { code: 1009, reason: None };
    pub const SERVER_ERROR: CloseStatus = CloseStatus { code: 1011, reason: None };
    pub const SERVICE_RESTARTED: CloseStatus = CloseStatus { code: 1012, reason: None };

    /// `withReason`.
    pub fn with_reason(&self, reason: &str) -> CloseStatus {
        CloseStatus { code: self.code, reason: Some(reason.to_string()) }
    }
}

/// The handshake's attributes, which the interceptors put and the session keeps (`getAttributes`).
pub type Attributes = HashMap<String, Box<dyn Any + Send + Sync>>;

/// A `HandshakeInterceptor`'s `beforeHandshake`: false ends the handshake with the response as it left it.
pub trait HandshakeInterceptor: Send + Sync {
    fn before_handshake(&self, req: &Request, res: &mut Response, attributes: &mut Attributes) -> bool;
}

impl<F> HandshakeInterceptor for F
where
    F: Fn(&Request, &mut Response, &mut Attributes) -> bool + Send + Sync,
{
    fn before_handshake(&self, req: &Request, res: &mut Response, attributes: &mut Attributes) -> bool {
        self(req, res, attributes)
    }
}

/// A `TextWebSocketHandler` as Spring decorates it (`ExceptionWebSocketHandlerDecorator`): an error out of a callback
/// but the last closes the session with 1011.
pub trait WebSocketHandler: Send + Sync {
    fn after_connection_established(&self, session: &Arc<WsSession>) -> Result<(), String>;

    fn handle_text_message(&self, session: &Arc<WsSession>, payload: &str) -> Result<(), String>;

    /// `TextWebSocketHandler.handleBinaryMessage`.
    fn handle_binary_message(&self, session: &Arc<WsSession>, _payload: &[u8]) -> Result<(), String> {
        session
            .close(&CloseStatus::NOT_ACCEPTABLE.with_reason("Binary messages not supported"))
            .map_err(|e| e.to_string())
    }

    fn after_connection_closed(&self, session: &Arc<WsSession>, status: &CloseStatus);
}

/// Tomcat's `Constants.DEFAULT_BUFFER_SIZE`: the most a whole text holds, in UTF-16 units, a whole binary in bytes,
/// and the most a frame written carries.
const BUFFER_SIZE: usize = 8192;
/// `BLOCKING_SEND_TIMEOUT`'s default (WsRemoteEndpointImplBase.java).
const BLOCKING_SEND_TIMEOUT: Duration = Duration::from_secs(20);
/// `ABNORMAL_SESSION_CLOSE_SEND_TIMEOUT`'s default (WsSession.java).
const ABNORMAL_CLOSE_SEND_TIMEOUT_MS: u64 = 50;
/// How long a session that sent its close frame waits for the other's (`SESSION_CLOSE_TIMEOUT`'s default).
const SESSION_CLOSE_TIMEOUT: Duration = Duration::from_secs(30);

static IDS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Open,
    /// Its close frame sent; the other's awaited.
    OutputClosed,
    Closed,
}

/// Tomcat's `WsSession` as Spring's `StandardWebSocketSession` wraps it.
pub struct WsSession {
    id: String,
    attributes: Attributes,
    writer: Mutex<TcpStream>,
    state: Mutex<State>,
    abnormal_close_send_timeout_ms: AtomicU64,
    fired: AtomicBool,
    handler: Arc<dyn WebSocketHandler>,
}

impl WsSession {
    /// `getId`: Tomcat's, a counter in hex.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn attribute<T: Any>(&self, name: &str) -> Option<&T> {
        self.attributes.get(name).and_then(|a| a.downcast_ref())
    }

    /// `isOpen`.
    pub fn is_open(&self) -> bool {
        *self.state.lock().unwrap() == State::Open
    }

    /// `org.apache.tomcat.websocket.ABNORMAL_SESSION_CLOSE_SEND_TIMEOUT`: how long a close frame of a code other than
    /// 1000 may take to go out.
    pub fn set_abnormal_close_send_timeout(&self, ms: u64) {
        self.abnormal_close_send_timeout_ms.store(ms, Ordering::SeqCst);
    }

    /// `sendMessage(TextMessage)`: the text in frames of at most 8192 bytes, each holding whole characters; blocks
    /// until they are out.
    pub fn send_text(&self, text: &str) -> io::Result<()> {
        let mut parts = Vec::new();
        let mut rest = text;
        loop {
            let mut cut = rest.len().min(BUFFER_SIZE);
            while !rest.is_char_boundary(cut) {
                cut -= 1;
            }
            parts.push(&rest[..cut]);
            rest = &rest[cut..];
            if rest.is_empty() {
                break;
            }
        }
        let mut out = Vec::with_capacity(text.len() + 10 * parts.len());
        let last = parts.len() - 1;
        for (i, p) in parts.into_iter().enumerate() {
            let opcode = if i == 0 { Data::Text } else { Data::Continue };
            format(server_frame(p.as_bytes().to_vec(), OpCode::Data(opcode), i == last), &mut out);
        }
        self.write(&out, BLOCKING_SEND_TIMEOUT)
    }

    /// `sendMessage(BinaryMessage)`.
    pub fn send_binary(&self, data: &[u8]) -> io::Result<()> {
        let mut out = Vec::with_capacity(data.len() + 10);
        format(server_frame(data.to_vec(), OpCode::Data(Data::Binary), true), &mut out);
        self.write(&out, BLOCKING_SEND_TIMEOUT)
    }

    fn write(&self, bytes: &[u8], timeout: Duration) -> io::Result<()> {
        if *self.state.lock().unwrap() != State::Open {
            return Err(io::Error::other("The WebSocket session has been closed"));
        }
        self.write_raw(bytes, timeout)
    }

    fn write_raw(&self, bytes: &[u8], timeout: Duration) -> io::Result<()> {
        let mut w = self.writer.lock().unwrap();
        w.set_write_timeout(Some(timeout))?;
        w.write_all(bytes)?;
        w.flush()
    }

    /// `close(status)`: the close frame sent, the handler told, and the other's close frame awaited.
    pub fn close(self: &Arc<Self>, status: &CloseStatus) -> io::Result<()> {
        {
            let mut s = self.state.lock().unwrap();
            if *s != State::Open {
                return Ok(());
            }
            *s = State::OutputClosed;
        }
        let sent = self.send_close(status);
        if let Ok(w) = self.writer.lock() {
            let _ = w.set_read_timeout(Some(SESSION_CLOSE_TIMEOUT));
        }
        self.fire_closed(status);
        sent
    }

    fn send_close(&self, status: &CloseStatus) -> io::Result<()> {
        let mut payload = status.code.to_be_bytes().to_vec();
        if let Some(r) = &status.reason {
            let mut cut = r.len().min(123);
            while !r.is_char_boundary(cut) {
                cut -= 1;
            }
            payload.extend_from_slice(&r.as_bytes()[..cut]);
        }
        let mut out = Vec::new();
        format(server_frame(payload, OpCode::Control(Control::Close), true), &mut out);
        let timeout = if status.code == 1000 {
            BLOCKING_SEND_TIMEOUT
        } else {
            Duration::from_millis(self.abnormal_close_send_timeout_ms.load(Ordering::SeqCst).max(1))
        };
        self.write_raw(&out, timeout)
    }

    fn fire_closed(self: &Arc<Self>, status: &CloseStatus) {
        if !self.fired.swap(true, Ordering::SeqCst) {
            self.handler.after_connection_closed(self, status);
        }
    }

    /// Closes the connection itself.
    fn end(&self) {
        *self.state.lock().unwrap() = State::Closed;
        if let Ok(w) = self.writer.lock() {
            let _ = w.shutdown(Shutdown::Both);
        }
    }

    /// A frame Tomcat refuses: the close frame sent, the handler told, and the connection closed at once.
    fn refuse(self: &Arc<Self>, status: &CloseStatus) {
        {
            let mut s = self.state.lock().unwrap();
            if *s == State::Closed {
                return;
            }
            *s = State::Closed;
        }
        let _ = self.send_close(status);
        self.fire_closed(status);
        self.end();
    }

    /// A callback's error: the session closed with 1011 when it is still open.
    fn failed(self: &Arc<Self>) {
        if self.is_open() {
            let _ = self.close(&CloseStatus::SERVER_ERROR);
        }
    }
}

/// A frame of the server's: unmasked.
fn server_frame(payload: Vec<u8>, opcode: OpCode, is_final: bool) -> Frame {
    Frame::from_payload(FrameHeader { is_final, opcode, ..FrameHeader::default() }, payload.into())
}

fn format(frame: Frame, out: &mut Vec<u8>) {
    frame.format(out).expect("a frame formats into a Vec");
}

/// The endpoint: its interceptors and its handler.
pub struct Endpoint {
    pub(crate) interceptors: Vec<Box<dyn HandshakeInterceptor>>,
    pub(crate) handler: Arc<dyn WebSocketHandler>,
}

impl Endpoint {
    pub fn new(interceptors: Vec<Box<dyn HandshakeInterceptor>>, handler: Arc<dyn WebSocketHandler>) -> Endpoint {
        Endpoint { interceptors, handler }
    }

    /// `WebSocketHttpRequestHandler.handleRequest`: the interceptors, then the handshake.
    pub(crate) fn handle(&self, req: &Request, res: &mut Response) {
        let mut attributes = Attributes::new();
        for i in &self.interceptors {
            if !i.before_handshake(req, res, &mut attributes) {
                return;
            }
        }
        self.handshake(req, res, attributes);
    }

    /// `AbstractHandshakeHandler.doHandshake`, then Tomcat's `UpgradeUtil.doUpgrade`.
    fn handshake(&self, req: &Request, res: &mut Response, attributes: Attributes) {
        if req.method() != "GET" {
            res.set_status(405);
            res.set_header("Allow", Some("GET,CONNECT"));
            return;
        }
        if !req.header("Upgrade").is_some_and(|u| u.eq_ignore_ascii_case("WebSocket")) {
            res.set_status(400);
            res.write("Can \"Upgrade\" only to \"WebSocket\".".as_bytes());
            return;
        }
        let connection = values(req, "Connection");
        if !connection.iter().any(|t| t == "Upgrade" || t == "upgrade") {
            res.set_status(400);
            res.write("\"Connection\" must be \"upgrade\".".as_bytes());
            return;
        }
        if req.header("Sec-WebSocket-Version") != Some("13") {
            res.set_status(426);
            res.set_header("Sec-WebSocket-Version", Some("13"));
            return;
        }
        let Some(key) = req.header("Sec-WebSocket-Key") else {
            res.set_status(400);
            return;
        };
        if !valid_key(key) {
            res.send_error(400);
            return;
        }
        let accept = {
            let mut sha = Sha1::new();
            sha.update(key.as_bytes());
            sha.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
            base64_encode(&sha.finalize())
        };
        res.set_header("Upgrade", Some("websocket"));
        res.set_header("Connection", Some("upgrade"));
        res.set_header("Sec-WebSocket-Accept", Some(&accept));
        let handler = Arc::clone(&self.handler);
        res.upgrade(Box::new(move |stream, leftover| run(stream, leftover, attributes, handler)));
    }
}

/// A header's values split at commas and trimmed (`HttpHeaders.getValuesAsList`).
fn values(req: &Request, name: &str) -> Vec<String> {
    req.headers(name)
        .into_iter()
        .flat_map(|v| v.split(',').map(|t| t.trim().to_string()).collect::<Vec<_>>())
        .filter(|t| !t.is_empty())
        .collect()
}

/// UpgradeUtil.java's `validateKey`: base64 of 16 bytes.
fn valid_key(key: &str) -> bool {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(key).is_ok_and(|b| b.len() == 16)
}

fn base64_encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// The upgraded connection: the session opened, then its frames read until it closes.
fn run(stream: TcpStream, leftover: Vec<u8>, attributes: Attributes, handler: Arc<dyn WebSocketHandler>) {
    let _ = stream.set_read_timeout(None);
    let Ok(writer) = stream.try_clone() else { return };
    let session = Arc::new(WsSession {
        id: format!("{:x}", IDS.fetch_add(1, Ordering::SeqCst)),
        attributes,
        writer: Mutex::new(writer),
        state: Mutex::new(State::Open),
        abnormal_close_send_timeout_ms: AtomicU64::new(ABNORMAL_CLOSE_SEND_TIMEOUT_MS),
        fired: AtomicBool::new(false),
        handler: Arc::clone(&handler),
    });
    if handler.after_connection_established(&session).is_err() {
        session.failed();
    }
    let mut frames = FrameSocket::from_partially_read(stream, leftover);
    let mut message: Option<(Data, Vec<u8>)> = None;
    loop {
        let frame = match frames.read(None) {
            Ok(Some(f)) => f,
            Ok(None) | Err(_) => {
                // 1006 is not put on the wire: the close frame says 1002.
                let open = *session.state.lock().unwrap() == State::Open;
                if open {
                    let _ = session.send_close(&CloseStatus::PROTOCOL_ERROR);
                    session.fire_closed(&CloseStatus::NO_CLOSE_FRAME);
                }
                session.end();
                return;
            }
        };
        let h = frame.header().clone();
        let Some(mask) = h.mask else {
            protocol_error(&session, "The client frame was not masked but all client frames must be masked");
            return;
        };
        if h.rsv1 || h.rsv2 || h.rsv3 {
            let bits = (h.rsv1 as u8) << 2 | (h.rsv2 as u8) << 1 | h.rsv3 as u8;
            protocol_error(
                &session,
                &format!("The client frame set the reserved bits to [{bits}] which are not supported by this endpoint"),
            );
            return;
        }
        let mut payload = frame.into_payload().to_vec();
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
        match h.opcode {
            OpCode::Control(c) => {
                if payload.len() > 125 || !h.is_final {
                    protocol_error(
                        &session,
                        "A control frame was sent that did not have the fin bit set or was too long",
                    );
                    return;
                }
                match c {
                    Control::Ping => {
                        let mut out = Vec::new();
                        format(server_frame(payload, OpCode::Control(Control::Pong), true), &mut out);
                        let _ = session.write(&out, BLOCKING_SEND_TIMEOUT);
                    }
                    Control::Pong => {}
                    Control::Close => {
                        let status = if payload.len() >= 2 {
                            let code = u16::from_be_bytes([payload[0], payload[1]]);
                            let reason = String::from_utf8_lossy(&payload[2..]).into_owned();
                            CloseStatus { code, reason: Some(reason) }
                        } else {
                            CloseStatus { code: 1000, reason: None }
                        };
                        let was = std::mem::replace(&mut *session.state.lock().unwrap(), State::Closed);
                        if was == State::Open {
                            let _ = session.send_close(&status);
                            session.fire_closed(&status);
                        }
                        session.end();
                        return;
                    }
                    Control::Reserved(_) => {
                        protocol_error(&session, "An unsupported opcode was used");
                        return;
                    }
                }
            }
            OpCode::Data(d) => {
                let started = match (d, message.take()) {
                    (Data::Continue, Some((kind, mut held))) => {
                        held.extend_from_slice(&payload);
                        (kind, held)
                    }
                    (Data::Text | Data::Binary, None) => (d, payload),
                    _ => {
                        protocol_error(&session, "A frame of a message came out of order");
                        return;
                    }
                };
                if too_big(&started) {
                    let reason = match started.0 {
                        Data::Text => {
                            "The decoded text message was too big for the output buffer and the endpoint does \
                                       not support partial messages"
                                .to_string()
                        }
                        _ => format!(
                            "No async message support and buffer too small. Buffer size: [{BUFFER_SIZE}], Message \
                             size: [{}]",
                            started.1.len()
                        ),
                    };
                    session.refuse(&CloseStatus::TOO_BIG_TO_PROCESS.with_reason(&reason));
                    return;
                }
                if !h.is_final {
                    message = Some(started);
                    continue;
                }
                if !session.is_open() {
                    continue;
                }
                let failed = match started.0 {
                    Data::Text => match String::from_utf8(started.1) {
                        Ok(text) => handler.handle_text_message(&session, &text).is_err(),
                        Err(_) => {
                            session.refuse(&CloseStatus::BAD_DATA.with_reason("Invalid UTF-8"));
                            return;
                        }
                    },
                    _ => handler.handle_binary_message(&session, &started.1).is_err(),
                };
                if failed {
                    session.failed();
                }
            }
        }
    }
}

/// Whether a message so far outgrows the buffer a whole one is read into.
fn too_big((kind, bytes): &(Data, Vec<u8>)) -> bool {
    match kind {
        Data::Text => match std::str::from_utf8(bytes) {
            Ok(s) => s.encode_utf16().count() > BUFFER_SIZE,
            Err(e) => {
                let ok = std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or_default();
                ok.encode_utf16().count() > BUFFER_SIZE
            }
        },
        _ => bytes.len() > BUFFER_SIZE,
    }
}

fn protocol_error(session: &Arc<WsSession>, reason: &str) {
    session.refuse(&CloseStatus::PROTOCOL_ERROR.with_reason(reason));
}
