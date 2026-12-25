//! Tomcat's HTTP/1.1 connector (`Http11Processor`, `Http11InputBuffer`, `CoyoteAdapter`) as Spring Boot configures
//! it: a thread per connection, each request read and checked as Tomcat reads and checks it, the ones Tomcat answers
//! itself answered with its error page ([`tomcat_page`]), the rest handed to the [`Site`], and the response's head
//! written as `prepareResponse` writes it.
//!
//! The limits are the defaults: 60 s for a request to come (`connectionTimeout`, `keepAliveTimeout`,
//! AbstractEndpoint.java:997), 100 requests a connection (AbstractEndpoint.java:1186), 100 headers
//! (AbstractProtocol.java:196), a request line and headers of 8 KiB (ServerProperties.java:102), 2 MiB of an unread
//! body swallowed before the next request (AbstractHttp11Protocol.java:153).
//!
//! Past Tomcat's: a request's head comes whole within [`TIMEOUT`] of the wait for it, not each read alone; a write
//! waits as long for the peer; a body past [`MAX_BODY`] is refused with 413; a [`Server`] serves at most
//! [`MAX_CONNECTIONS`] connections at once, a thread each, and closes one past them as it is accepted.

use super::date;
use super::request::Request;
use super::response::{Head, Response};
use super::site::Site;
use super::uri;
use fastrsc_net::seats::Seats;
use fastrsc_net::ws::HttpConn;
use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const TIMEOUT: Duration = Duration::from_secs(60);
pub const MAX_KEEP_ALIVE_REQUESTS: usize = 100;
pub const MAX_HEADER_COUNT: usize = 100;
pub const MAX_HEAD_SIZE: usize = 8192;
pub const MAX_SWALLOW: u64 = 2 * 1024 * 1024;
const MAX_TRAILER_SIZE: usize = 8192;
const MAX_EXTENSION_SIZE: usize = 8192;
/// The most of a request's body a route reads, above every route's own bound.
pub const MAX_BODY: u64 = 16 << 20;
/// The connections a [`Server`] serves at once.
pub const MAX_CONNECTIONS: usize = 4096;

/// The website's listening socket and what answers on it.
pub struct Server {
    listener: TcpListener,
    site: Arc<Site>,
    stopped: Arc<AtomicBool>,
    seats: Arc<Seats>,
}

/// Stops a [`Server`] from another thread: it accepts no connection after (Tomcat's connector stopping); those it
/// serves run to their end.
#[derive(Clone)]
pub struct Stopper {
    addr: SocketAddr,
    stopped: Arc<AtomicBool>,
}

impl Stopper {
    pub fn stop(&self) {
        if !self.stopped.swap(true, Ordering::SeqCst) {
            // Wakes the accept.
            let _ = TcpStream::connect(self.addr);
        }
    }
}

impl Server {
    pub fn bind(addr: impl ToSocketAddrs, site: Site) -> io::Result<Server> {
        Ok(Server {
            listener: TcpListener::bind(addr)?,
            site: Arc::new(site),
            stopped: Arc::new(AtomicBool::new(false)),
            seats: Seats::new(MAX_CONNECTIONS, MAX_CONNECTIONS),
        })
    }

    /// At most `most` connections served at once.
    pub fn with_most(mut self, most: usize) -> Server {
        self.seats = Seats::new(most, most);
        self
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub fn stopper(&self) -> io::Result<Stopper> {
        Ok(Stopper { addr: self.listener.local_addr()?, stopped: Arc::clone(&self.stopped) })
    }

    /// Accepts connections until it is stopped, each served on a thread of its own that holds a seat; one with no
    /// seat free, or no thread for it, is closed. A failed accept is tried again a second on, as a descriptor limit
    /// or a short memory fails an accept, not the listener.
    pub fn run(self) -> io::Result<()> {
        loop {
            let accepted = self.listener.accept();
            if self.stopped.load(Ordering::SeqCst) {
                return Ok(());
            }
            let stream = match accepted {
                Ok((stream, _)) => stream,
                Err(e) if matches!(e.kind(), io::ErrorKind::ConnectionAborted | io::ErrorKind::Interrupted) => continue,
                Err(_) => {
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
            };
            // The site's peers are its proxy's, which speaks for every client: the bound is in all alone.
            let Some(seat) = self.seats.take(None) else { continue };
            let site = Arc::clone(&self.site);
            let _ = stream.set_nodelay(true);
            let _ = std::thread::Builder::new().name("http".into()).spawn(move || {
                let _seat = seat;
                serve(Stream::Tcp(stream), Vec::new(), &site);
            });
        }
    }
}

/// A connection: its bytes not yet read, and the body of the request in progress.
pub(crate) struct Conn {
    stream: Stream,
    buf: Vec<u8>,
    pos: usize,
    eof: bool,
    /// A write failed: nothing more is sent.
    broken: bool,
    framing: Framing,
    /// Body bytes read of the request in progress.
    pub(crate) body_read: u64,
    /// Reading the body failed (Tomcat's error state): the connection ends after the response.
    pub(crate) body_failed: bool,
    /// The body passed what its reader takes.
    pub(crate) body_too_large: bool,
    /// When the head of the request awaited must have come, while one is awaited.
    head_by: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Framing {
    None,
    Length(u64),
    Chunked(u64),
    ChunkedDone,
}

impl Conn {
    fn new(stream: Stream, head: Vec<u8>) -> Conn {
        Conn {
            stream,
            buf: head,
            pos: 0,
            eof: false,
            broken: false,
            framing: Framing::None,
            body_read: 0,
            body_failed: false,
            body_too_large: false,
            head_by: None,
        }
    }

    /// The head awaited from now must come by `by`; none once it has.
    fn head_by(&mut self, by: Option<Instant>) {
        self.head_by = by;
        if by.is_none() {
            let _ = self.stream.set_read_timeout(Some(TIMEOUT));
        }
    }

    /// Reads more bytes; false at the end of the stream, a timeout or an error.
    fn fill(&mut self) -> bool {
        if self.eof {
            return false;
        }
        if self.pos > 0 && self.pos == self.buf.len() {
            self.buf.clear();
            self.pos = 0;
        }
        if let Some(by) = self.head_by {
            let left = by.saturating_duration_since(Instant::now());
            if left.is_zero() || self.stream.set_read_timeout(Some(left.min(TIMEOUT))).is_err() {
                self.eof = true;
                return false;
            }
        }
        let mut chunk = [0u8; 8192];
        match self.stream.read(&mut chunk) {
            Ok(0) | Err(_) => {
                self.eof = true;
                false
            }
            Ok(n) => {
                self.buf.extend_from_slice(&chunk[..n]);
                true
            }
        }
    }

    fn byte(&mut self) -> Option<u8> {
        if self.pos == self.buf.len() && !self.fill() {
            return None;
        }
        let b = self.buf[self.pos];
        self.pos += 1;
        Some(b)
    }

    pub(crate) fn send(&mut self, bytes: &[u8]) {
        if self.broken || bytes.is_empty() {
            return;
        }
        if self.stream.write_all(bytes).is_err() {
            self.broken = true;
        }
    }

    /// Whether the body of the request in progress has been read to its end (`isRequestBodyFullyRead`).
    pub(crate) fn body_done(&self) -> bool {
        matches!(self.framing, Framing::None | Framing::Length(0) | Framing::ChunkedDone)
    }

    /// The rest of the request's body; none when it is malformed, the connection ended within it, or it passes
    /// `most` bytes in all ([`Conn::body_too_large`]).
    pub(crate) fn read_body(&mut self, most: u64) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        loop {
            let ahead = match self.framing {
                Framing::Length(n) | Framing::Chunked(n) => n,
                _ => 0,
            };
            if self.body_read.saturating_add(ahead) > most {
                self.body_too_large = true;
                return self.failed();
            }
            match self.framing {
                Framing::None | Framing::ChunkedDone | Framing::Length(0) => return Some(out),
                Framing::Length(n) => {
                    if self.pos == self.buf.len() && !self.fill() {
                        return self.failed();
                    }
                    let take = (self.buf.len() - self.pos).min(n as usize);
                    out.extend_from_slice(&self.buf[self.pos..self.pos + take]);
                    self.pos += take;
                    self.body_read += take as u64;
                    self.framing = Framing::Length(n - take as u64);
                }
                Framing::Chunked(0) => match self.chunk_header() {
                    Some(0) => {
                        if !self.trailer() {
                            return self.failed();
                        }
                        self.framing = Framing::ChunkedDone;
                    }
                    Some(n) => self.framing = Framing::Chunked(n),
                    None => return self.failed(),
                },
                Framing::Chunked(n) => {
                    if self.pos == self.buf.len() && !self.fill() {
                        return self.failed();
                    }
                    let take = (self.buf.len() - self.pos).min(n as usize);
                    out.extend_from_slice(&self.buf[self.pos..self.pos + take]);
                    self.pos += take;
                    self.body_read += take as u64;
                    let left = n - take as u64;
                    if left == 0 && !self.crlf() {
                        return self.failed();
                    }
                    self.framing = Framing::Chunked(left);
                }
            }
        }
    }

    fn failed(&mut self) -> Option<Vec<u8>> {
        self.body_failed = true;
        None
    }

    /// ChunkedInputFilter.java's `parseChunkHeader`: up to 8 hex digits, an extension after `;` ignored, then CRLF.
    /// The size; none for a malformed header.
    fn chunk_header(&mut self) -> Option<u64> {
        let mut size = 0u64;
        let mut digits = 0;
        let mut extension = 0usize;
        loop {
            let b = self.byte()?;
            if b == b'\r' || b == b'\n' {
                self.pos -= 1;
                if !self.crlf() {
                    return None;
                }
                break;
            }
            if extension > 0 {
                extension += 1;
                if extension > MAX_EXTENSION_SIZE {
                    return None;
                }
            } else if b == b';' {
                extension = 1;
            } else {
                let d = (b as char).to_digit(16)?;
                if digits == 8 {
                    return None;
                }
                digits += 1;
                size = size << 4 | d as u64;
            }
        }
        (digits > 0).then_some(size)
    }

    /// A CR then an LF (ChunkedInputFilter.java's `parseCRLF`, not tolerant).
    fn crlf(&mut self) -> bool {
        self.byte() == Some(b'\r') && self.byte() == Some(b'\n')
    }

    /// The trailer after the last chunk: header lines up to an empty one.
    fn trailer(&mut self) -> bool {
        let mut size = 0;
        loop {
            match read_line(self, &mut size, MAX_TRAILER_SIZE) {
                Line::Text(l) if l.is_empty() => return true,
                Line::Text(_) => {}
                _ => return false,
            }
        }
    }

    /// Reads and drops the rest of the body before the next request (Http11InputBuffer's `endRequest`), at most
    /// `maxSwallowSize` of it.
    fn swallow(&mut self) -> bool {
        let most = self.body_read.saturating_add(MAX_SWALLOW);
        self.read_body(most).is_some()
    }
}

enum Line {
    Text(Vec<u8>),
    /// A CR not followed by LF.
    Bad,
    TooLarge,
    End,
}

/// One line, its CRLF or lone LF cut off; `size` counts the bytes read against `limit`.
fn read_line(conn: &mut Conn, size: &mut usize, limit: usize) -> Line {
    let mut line = Vec::new();
    loop {
        let Some(b) = conn.byte() else { return Line::End };
        *size += 1;
        if *size > limit {
            return Line::TooLarge;
        }
        match b {
            b'\n' => return Line::Text(line),
            b'\r' => {
                let Some(n) = conn.byte() else { return Line::End };
                *size += 1;
                return if n == b'\n' { Line::Text(line) } else { Line::Bad };
            }
            _ => line.push(b),
        }
    }
}

/// What a request asks of the connection, and what the response's head says of it: Http11Processor's per-request
/// state.
#[derive(Debug)]
pub(crate) struct Exchange {
    pub http11: bool,
    pub http09: bool,
    pub head: bool,
    pub keep_alive: bool,
    /// The request's `Connection` names `keep-alive`: the response says `Keep-Alive: timeout=60`.
    pub keep_alive_asked: bool,
    /// `Expect: 100-continue`.
    pub expectation: bool,
    /// Tomcat's error state: no keep-alive headers, and the connection ends.
    pub error: bool,
    /// The request's `Content-Length`, -1 for none.
    pub content_length: i64,
    out: Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Out {
    Void,
    Identity,
    Chunked,
}

/// The response's end of the connection.
pub(crate) struct Wire {
    conn: Rc<RefCell<Conn>>,
    pub(crate) x: Exchange,
    acked: bool,
}

impl Wire {
    /// `prepareResponse` (Http11Processor.java:875): the head's bytes, and how the body is framed.
    pub(crate) fn prepare(&mut self, head: &mut Head, now_ms: i64) -> Vec<u8> {
        let x = &mut self.x;
        if x.http09 {
            x.out = Out::Identity;
            return Vec::new();
        }
        let status = head.status;
        let mut entity = true;
        let mut delimited = false;
        x.out = Out::Identity;
        if status < 200 || status == 204 || status == 205 || status == 304 {
            x.out = Out::Void;
            entity = false;
            delimited = true;
            head.set_content_length(if status == 205 { 0 } else { -1 });
        }
        if x.head {
            x.out = Out::Void;
            delimited = true;
        }
        let mut headers: Vec<(String, String)> = head.headers().to_vec();
        if entity || status == 204 {
            if let Some(t) = head.content_type() {
                set_value(&mut headers, "Content-Type", t);
            }
            if let Some(l) = head.header("Content-Language") {
                set_value(&mut headers, "Content-Language", l);
            }
        }
        let length = head.content_length();
        let close_present = connection_token(&headers, "close");
        if length != -1 {
            set_value(&mut headers, "Content-Length", length.to_string());
            delimited = true;
        } else if x.head {
        } else if x.http11 && entity && !close_present {
            x.out = Out::Chunked;
            delimited = true;
            headers.push(("Transfer-Encoding".into(), "chunked".into()));
        }
        if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("Date")) {
            headers.push(("Date".into(), date::format(now_ms)));
        }
        if entity && !delimited || close_present {
            x.keep_alive = false;
        }
        let conn = self.conn.borrow();
        if x.expectation && !conn.body_done() && !(200..=299).contains(&status) {
            x.keep_alive = false;
        }
        if x.content_length > 0 && (x.content_length as u64).saturating_sub(conn.body_read) > MAX_SWALLOW {
            x.keep_alive = false;
        }
        drop(conn);
        if x.keep_alive && drops_connection(status) {
            x.keep_alive = false;
        }
        let error = x.error || self.conn.borrow().body_failed;
        if !x.keep_alive {
            if !close_present {
                headers.push(("Connection".into(), "close".into()));
            }
        } else if !error {
            if !x.http11 {
                headers.push(("Connection".into(), "keep-alive".into()));
            }
            if x.keep_alive_asked {
                set_value(&mut headers, "Keep-Alive", "timeout=60".into());
                if x.http11 {
                    match headers.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case("Connection")) {
                        Some((_, v)) => v.push_str(", keep-alive"),
                        None => headers.push(("Connection".into(), "keep-alive".into())),
                    }
                }
            }
        }
        let mut out = format!("HTTP/1.1 {status} \r\n").into_bytes();
        for (n, v) in &headers {
            out.extend_from_slice(n.as_bytes());
            out.extend_from_slice(b": ");
            out.extend(latin1(v));
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out
    }

    pub(crate) fn send(&mut self, bytes: &[u8]) {
        self.conn.borrow_mut().send(bytes);
    }

    /// Body bytes, framed as the head said.
    pub(crate) fn body(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        match self.x.out {
            Out::Void => {}
            Out::Identity => self.send(data),
            Out::Chunked => {
                let mut b = format!("{:x}\r\n", data.len()).into_bytes();
                b.extend_from_slice(data);
                b.extend_from_slice(b"\r\n");
                self.send(&b);
            }
        }
    }

    pub(crate) fn end(&mut self) {
        if self.x.out == Out::Chunked {
            self.send(b"0\r\n\r\n");
        }
        let _ = self.conn.borrow_mut().stream.flush();
    }

    /// Nothing more goes out, and the connection ends after this response.
    pub(crate) fn abort(&mut self) {
        let mut c = self.conn.borrow_mut();
        let _ = c.stream.flush();
        c.broken = true;
        self.x.keep_alive = false;
    }

    /// `100 Continue`, as Tomcat sends it when the request reaches its context (StandardContextValve.java:72).
    pub(crate) fn ack(&mut self, committed: bool) {
        if self.x.expectation && self.x.http11 && !committed && !self.acked {
            self.acked = true;
            self.send(b"HTTP/1.1 100 \r\n\r\n");
        }
    }
}

/// MimeHeaders' `setValue`: the first header of the name takes the value, the later ones go.
fn set_value(headers: &mut Vec<(String, String)>, name: &str, value: String) {
    match headers.iter().position(|(n, _)| n.eq_ignore_ascii_case(name)) {
        Some(i) => {
            headers[i].1 = value;
            let mut j = i + 1;
            while j < headers.len() {
                if headers[j].0.eq_ignore_ascii_case(name) {
                    headers.remove(j);
                } else {
                    j += 1;
                }
            }
        }
        None => headers.push((name.to_string(), value)),
    }
}

fn connection_token(headers: &[(String, String)], token: &str) -> bool {
    headers
        .iter()
        .filter(|(n, _)| n.eq_ignore_ascii_case("Connection"))
        .any(|(_, v)| v.split(',').any(|t| t.trim().eq_ignore_ascii_case(token)))
}

/// Http11Processor.java:203, `statusDropsConnection`.
fn drops_connection(status: u16) -> bool {
    matches!(status, 400 | 408 | 411 | 413 | 414 | 500 | 503 | 501)
}

/// A header value as Tomcat sends it: each character below 256 its byte, any other `?`.
fn latin1(s: &str) -> impl Iterator<Item = u8> + '_ {
    s.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' })
}

/// A request as the connector read it, before the site sees it.
pub(crate) struct Parsed {
    pub method: String,
    /// The target's path as sent (an absolute target's after its authority).
    pub uri: String,
    pub query: Option<String>,
    pub protocol: String,
    /// Each header's name and its value's bytes as Latin-1, in order.
    pub headers: Vec<(String, String)>,
    pub server_name: String,
    pub server_port: u16,
}

/// What reading a request came to.
enum Came {
    Request(Parsed),
    /// Tomcat answers with its error page of this status.
    Refused(u16),
    /// HTTP/0.9: a `GET` and a path, answered with the body alone.
    Simple(Parsed),
    /// The connection ended, or nothing came in time.
    Gone,
}

/// Serves a connection another listener accepted until it ends, `head` the bytes it read of it already.
pub(crate) fn serve_handed(conn: Box<dyn HttpConn>, head: Vec<u8>, site: &Site) {
    serve(Stream::Handed(conn), head, site);
}

/// Serves `stream` until it ends, `head` the bytes already read of it, which are read first.
fn serve(mut stream: Stream, head: Vec<u8>, site: &Site) {
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));
    let local = stream.local_addr();
    let remote = stream.peer_addr();
    let conn = Rc::new(RefCell::new(Conn::new(stream, head)));
    let mut left = MAX_KEEP_ALIVE_REQUESTS;
    loop {
        let came = read_request(&mut conn.borrow_mut(), local);
        let mut x = Exchange {
            http11: true,
            http09: false,
            head: false,
            keep_alive: true,
            keep_alive_asked: false,
            expectation: false,
            error: false,
            content_length: -1,
            out: Out::Identity,
        };
        let (mut parsed, mut status) = match came {
            Came::Gone => break,
            Came::Refused(status) => (None, Some(status)),
            Came::Simple(p) => {
                x.http09 = true;
                x.http11 = false;
                x.keep_alive = false;
                (Some(p), None)
            }
            Came::Request(p) => (Some(p), None),
        };
        if let Some(p) = parsed.as_mut() {
            if !x.http09 {
                status = check(p, &mut x, &mut conn.borrow_mut()).or(status);
            }
            x.head = p.method == "HEAD";
        }
        left -= 1;
        if left == 0 {
            x.keep_alive = false;
        }
        let wire = Wire { conn: Rc::clone(&conn), x, acked: false };
        let mut res = Response::new(wire);
        match (parsed, status) {
            (Some(p), None) => {
                let mut req = Request::new(p, Rc::clone(&conn), remote, local);
                site.serve(&mut req, &mut res);
            }
            (_, Some(status)) => {
                res.wire.x.error = true;
                tomcat_page(&mut res, status);
            }
            (None, None) => unreachable!("a request read or refused"),
        }
        res.finish();
        let upgrade = res.upgrade.take();
        let wire = res.into_wire();
        let mut c = conn.borrow_mut();
        if let Some(upgrade) = upgrade {
            if c.broken {
                break;
            }
            let leftover = c.buf[c.pos..].to_vec();
            let stream = std::mem::replace(&mut c.stream, Stream::Ended);
            drop(c);
            // A handed connection is never upgraded: its listener keeps the upgrades.
            if let Stream::Tcp(stream) = stream {
                upgrade(stream, leftover);
            }
            return;
        }
        if c.broken || !wire.x.keep_alive || wire.x.error || c.body_failed || wire.x.http09 || !c.swallow() {
            break;
        }
        c.framing = Framing::None;
        c.body_read = 0;
    }
    close(&mut conn.borrow_mut());
}

/// A connection's socket: the server's own, one another listener handed over, or none once an upgrade took it.
enum Stream {
    Tcp(TcpStream),
    Handed(Box<dyn HttpConn>),
    Ended,
}

impl Stream {
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        match self {
            Stream::Tcp(s) => s.set_read_timeout(timeout),
            Stream::Handed(s) => s.set_read_timeout(timeout),
            Stream::Ended => Ok(()),
        }
    }

    fn set_write_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        match self {
            Stream::Tcp(s) => s.set_write_timeout(timeout),
            Stream::Handed(s) => s.set_write_timeout(timeout),
            Stream::Ended => Ok(()),
        }
    }

    fn shutdown_write(&mut self) -> io::Result<()> {
        match self {
            Stream::Tcp(s) => s.shutdown(std::net::Shutdown::Write),
            Stream::Handed(s) => s.shutdown_write(),
            Stream::Ended => Ok(()),
        }
    }

    fn local_addr(&self) -> Option<SocketAddr> {
        match self {
            Stream::Tcp(s) => s.local_addr().ok(),
            Stream::Handed(s) => s.local_addr(),
            Stream::Ended => None,
        }
    }

    fn peer_addr(&self) -> Option<SocketAddr> {
        match self {
            Stream::Tcp(s) => s.peer_addr().ok(),
            Stream::Handed(s) => s.peer_addr(),
            Stream::Ended => None,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Tcp(s) => s.read(buf),
            Stream::Handed(s) => s.read(buf),
            Stream::Ended => Ok(0),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Stream::Tcp(s) => s.write(buf),
            Stream::Handed(s) => s.write(buf),
            Stream::Ended => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Stream::Tcp(s) => s.flush(),
            Stream::Handed(s) => s.flush(),
            Stream::Ended => Ok(()),
        }
    }
}

/// Ends the connection without dropping what was sent: the sending side shut, then what the client still sends read
/// and dropped for a moment, so that closing does not reset the connection under a response not yet read.
fn close(conn: &mut Conn) {
    let _ = conn.stream.flush();
    let _ = conn.stream.shutdown_write();
    let _ = conn.stream.set_read_timeout(Some(Duration::from_millis(200)));
    let until = Instant::now() + Duration::from_secs(2);
    let mut sink = [0u8; 8192];
    while Instant::now() < until {
        match conn.stream.read(&mut sink) {
            Ok(n) if n > 0 => {}
            _ => break,
        }
    }
}

/// Http11InputBuffer.java:316 (`parseRequestLine`) and :569 (`parseHeaders`).
fn read_request(conn: &mut Conn, local: Option<SocketAddr>) -> Came {
    conn.head_by(Some(Instant::now() + TIMEOUT));
    let came = read_head(conn, local);
    conn.head_by(None);
    came
}

fn read_head(conn: &mut Conn, local: Option<SocketAddr>) -> Came {
    let mut size = 0usize;
    loop {
        let Some(b) = conn.byte() else { return Came::Gone };
        if b != b'\r' && b != b'\n' {
            conn.pos -= 1;
            break;
        }
    }
    let line = match read_line(conn, &mut size, MAX_HEAD_SIZE) {
        Line::Text(l) => l,
        Line::End => return Came::Gone,
        Line::Bad | Line::TooLarge => return Came::Refused(400),
    };
    let Some((method, target, protocol)) = request_line(&line) else { return Came::Refused(400) };
    let (uri, query) = match target.iter().position(|&c| c == b'?') {
        Some(q) => (&target[..q], Some(&target[q + 1..])),
        None => (target, None),
    };
    let ascii = |b: &[u8]| b.iter().map(|&c| c as char).collect::<String>();
    let mut p = Parsed {
        method: ascii(method),
        uri: ascii(uri),
        query: query.map(ascii),
        protocol: ascii(protocol.unwrap_or(b"")),
        headers: Vec::new(),
        server_name: String::new(),
        server_port: 80,
    };
    if protocol.is_none() {
        if p.method != "GET" {
            return Came::Refused(400);
        }
        return Came::Simple(p);
    }
    loop {
        let line = match read_line(conn, &mut size, MAX_HEAD_SIZE) {
            Line::Text(l) => l,
            Line::End => return Came::Gone,
            Line::Bad | Line::TooLarge => return Came::Refused(400),
        };
        if line.is_empty() {
            break;
        }
        if line[0] == b' ' || line[0] == b'\t' {
            let Some(last) = p.headers.last_mut() else { return Came::Refused(400) };
            let more = trim_value(&line);
            if more.iter().any(|&c| uri::is_control(c) && c != b'\t') {
                return Came::Refused(400);
            }
            last.1.push(' ');
            last.1.extend(more.iter().map(|&c| c as char));
            continue;
        }
        let Some(colon) = line.iter().position(|&c| c == b':') else { return Came::Refused(400) };
        let name = &line[..colon];
        if name.is_empty() || !name.iter().all(|&c| uri::is_token(c)) {
            return Came::Refused(400);
        }
        let value = trim_value(&line[colon + 1..]);
        if value.iter().any(|&c| uri::is_control(c) && c != b'\t') {
            return Came::Refused(400);
        }
        if p.headers.len() >= MAX_HEADER_COUNT {
            return Came::Refused(400);
        }
        p.headers.push((ascii(name), value.iter().map(|&c| c as char).collect()));
    }
    if let Some(l) = local {
        p.server_name = l.ip().to_string();
        p.server_port = l.port();
    }
    Came::Request(p)
}

fn trim_value(b: &[u8]) -> &[u8] {
    let ws = |c: &u8| *c == b' ' || *c == b'\t';
    let start = b.iter().position(|c| !ws(c)).unwrap_or(b.len());
    let end = b.iter().rposition(|c| !ws(c)).map_or(start, |e| e + 1);
    &b[start..end]
}

/// A request line's method, target and protocol.
type RequestLine<'a> = (&'a [u8], &'a [u8], Option<&'a [u8]>);

/// The request line's method, target and protocol (none for HTTP/0.9's line of two); none where Tomcat refuses it.
fn request_line(line: &[u8]) -> Option<RequestLine<'_>> {
    let ws = |c: u8| c == b' ' || c == b'\t';
    let mut i = 0;
    while i < line.len() && !ws(line[i]) {
        if !uri::is_token(line[i]) {
            return None;
        }
        i += 1;
    }
    let method = &line[..i];
    if method.is_empty() || i == line.len() {
        return None;
    }
    while i < line.len() && ws(line[i]) {
        i += 1;
    }
    let start = i;
    let mut query = false;
    while i < line.len() && !ws(line[i]) {
        let c = line[i];
        if c == b'?' && !query {
            query = true;
        } else if query && !uri::is_query(c) || !query && uri::is_not_request_target(c) {
            return None;
        }
        i += 1;
    }
    let target = &line[start..i];
    if target.is_empty() {
        return None;
    }
    while i < line.len() && ws(line[i]) {
        i += 1;
    }
    let protocol = &line[i..];
    if protocol.is_empty() {
        return Some((method, target, None));
    }
    if !protocol.iter().all(|&c| uri::is_http_protocol(c)) {
        return None;
    }
    Some((method, target, Some(protocol)))
}

/// Http11Processor.java:593 and :632 (`prepareRequestProtocol`, `prepareRequest`): the protocol, `Connection`,
/// `Expect`, `Host` and an absolute target, the body's framing. The status Tomcat answers with itself, if any; the
/// last check refusing decides it.
fn check(p: &mut Parsed, x: &mut Exchange, conn: &mut Conn) -> Option<u16> {
    let mut status = None;
    match p.protocol.as_str() {
        "HTTP/1.1" => {}
        "HTTP/1.0" => {
            x.http11 = false;
            x.keep_alive = false;
        }
        _ => {
            x.http11 = false;
            status = Some(505);
        }
    }
    fn values(p: &Parsed, name: &str) -> Vec<String> {
        p.headers.iter().filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone()).collect()
    }
    let connection = values(p, "Connection");
    let tokens: Vec<String> =
        connection.iter().flat_map(|v| v.split(',').map(|t| t.trim().to_ascii_lowercase())).collect();
    if tokens.iter().any(|t| t == "close") {
        x.keep_alive = false;
    } else if tokens.iter().any(|t| t == "keep-alive") {
        x.keep_alive = true;
    }
    x.keep_alive_asked = tokens.iter().any(|t| t == "keep-alive");
    if x.http11
        && let Some(e) = values(p, "Expect").first()
    {
        if e.trim().eq_ignore_ascii_case("100-continue") {
            x.expectation = true;
        } else {
            status = Some(417);
        }
    }
    let hosts = values(p, "Host");
    if hosts.len() > 1 {
        status = Some(400);
    }
    let mut host = hosts.first().cloned();
    if x.http11 && host.is_none() {
        status = Some(400);
    }
    let lower = p.uri.to_ascii_lowercase();
    if lower.starts_with("http") {
        let mut at = 4;
        if lower[at..].starts_with('s') {
            at += 1;
        }
        if lower[at..].starts_with("://") {
            at += 3;
            let slash = p.uri[at..].find('/').map(|i| i + at);
            let mut user = p.uri[at..].find('@').map(|i| i + at);
            if let (Some(s), Some(u)) = (slash, user)
                && u > s
            {
                user = None;
            }
            let end = slash.unwrap_or(p.uri.len());
            let path = match slash {
                Some(s) => p.uri[s..].to_string(),
                None => "/".to_string(),
            };
            if let Some(u) = user {
                if !p.uri.as_bytes()[at..u].iter().all(|&c| uri::is_userinfo(c)) {
                    status = Some(400);
                }
                at = u + 1;
            }
            let authority = p.uri[at.min(end)..end].to_string();
            if x.http11 {
                if host.as_deref().is_some_and(|h| h != authority) {
                    status = Some(400);
                }
            } else {
                p.headers.push(("host".into(), authority.clone()));
                host = Some(authority);
            }
            p.uri = path;
        } else {
            status = Some(400);
        }
    }
    if !p.uri.bytes().all(uri::is_absolute_path) {
        status = Some(400);
    }
    let mut chunked = false;
    if x.http11 {
        for v in values(p, "Transfer-Encoding") {
            for t in v.split(',').map(str::trim).filter(|t| !t.is_empty()) {
                if !t.bytes().all(uri::is_token) || chunked {
                    status = Some(400);
                } else if t.eq_ignore_ascii_case("chunked") {
                    chunked = true;
                } else {
                    status = Some(501);
                }
            }
        }
    }
    let lengths = values(p, "Content-Length");
    let mut length = -1i64;
    if lengths.len() > 1 {
        status = Some(400);
    } else if let Some(l) = lengths.first() {
        match l.parse::<i64>() {
            Ok(n) if !l.is_empty() && l.bytes().all(|c| c.is_ascii_digit()) => length = n,
            _ => status = Some(400),
        }
    }
    if length >= 0 && chunked {
        p.headers.retain(|(n, _)| !n.eq_ignore_ascii_case("Content-Length"));
        length = -1;
        x.keep_alive = false;
    }
    x.content_length = length;
    match host.as_deref().map(uri::parse_host) {
        Some(None) => status = Some(400),
        Some(Some((name, port))) => {
            p.server_name = name;
            p.server_port = port.unwrap_or(80);
        }
        None => {}
    }
    conn.framing = if chunked {
        Framing::Chunked(0)
    } else if length > 0 {
        Framing::Length(length as u64)
    } else {
        Framing::None
    };
    status
}

/// Tomcat's own error page (ErrorReportValve.java's `report`), for a request it answers without the site.
pub(crate) fn tomcat_page(res: &mut Response, status: u16) {
    let reason = match status {
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        413 => "Payload Too Large",
        414 => "URI Too Long",
        417 => "Expectation Failed",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        505 => "HTTP Version Not Supported",
        _ => "",
    };
    let title = format!("HTTP Status {status} \u{2013} {reason}");
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>{title}</title><style type=\"text/css\">body {{font-family:Tahoma,Arial,sans-serif;}} h1, h2, h3, b {{color:white;background-color:#525D76;}} h1 {{font-size:22px;}} h2 {{font-size:16px;}} h3 {{font-size:14px;}} p {{font-size:12px;}} a {{color:black;}} .line {{height:1px;background-color:#525D76;border:none;}}</style></head><body><h1>{title}</h1></body></html>"
    );
    let head = res.head_mut();
    head.status = status;
    head.set_content_type(Some("text/html;charset=utf-8"));
    head.set_content_language("en");
    head.set_content_length(page.len() as i64);
    res.write(page.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_lines() {
        assert_eq!(request_line(b"GET  /a?b=c HTTP/1.1"), Some((&b"GET"[..], &b"/a?b=c"[..], Some(&b"HTTP/1.1"[..]))));
        assert_eq!(request_line(b"GET /a"), Some((&b"GET"[..], &b"/a"[..], None)));
        assert_eq!(request_line(b"G(T /a HTTP/1.1"), None);
        assert_eq!(request_line(b"GET /a?b=| HTTP/1.1"), None);
        assert_eq!(request_line(b"GET /{a} HTTP/1.1"), None);
        assert_eq!(request_line(b"GET /a http/1.1"), None);
        assert_eq!(request_line(b"GET /a#b HTTP/1.1"), None);
    }
}
