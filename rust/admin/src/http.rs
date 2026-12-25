//! The JDK's `com.sun.net.httpserver` as `AdminApi` serves on it: HTTP/1.1 on a thread each connection (the JDK's
//! server on virtual threads), its connections kept alive, and the refusals the JDK's server makes itself before a
//! handler runs, each with its status and its own text (`ServerImpl.Exchange.run`, `reject`): a request line or a
//! URI that does not read, a header name that is no token, a body's length given twice or both ways, a transfer coding
//! other than chunked, a `Host` missing from HTTP/1.1 or given twice, and a path outside the one context `/`.
//!
//! A response is the status, the handler's headers, `Date`, and the body by its length; a `HEAD` request's without
//! the body, a 204's without a length. A body the handler left unread is drained after the response when 64 KiB or
//! less is left of it (`sun.net.httpserver.drainAmount`), else the connection is closed.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DRAIN: u64 = 64 << 10;
const MAX_HEADER: usize = 380 * 1024;
const MAX_HEADERS: usize = 200;
/// `sun.net.httpserver.idleInterval`: a kept-alive connection's wait for its next request.
const IDLE: Duration = Duration::from_secs(30);
/// `sun.net.httpserver.maxConnections` as `AdminApi` sets it: past this many open, a connection is closed as it is
/// accepted. A deliberate deviation (design §2, D-admin-connections).
pub const MAX_CONNECTIONS: usize = 256;

/// What a handler answers: a status, its headers, and a body, none for `sendResponseHeaders(status, -1)`.
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

/// A request's body as it is read: by its length, chunked, or done.
enum Body {
    Fixed(u64),
    Chunked { left_in_chunk: u64, done: bool },
}

/// One request: `HttpExchange` as the handler sees it.
pub struct Exchange<'a> {
    method: String,
    raw_path: String,
    raw_query: Option<String>,
    /// The names lower-cased, the values as the JDK reads the bytes (ISO-8859-1), in their order.
    headers: Vec<(String, String)>,
    remote: SocketAddr,
    input: &'a mut BufReader<TcpStream>,
    body: Body,
}

impl Exchange<'_> {
    pub fn method(&self) -> &str {
        &self.method
    }

    /// `getRequestURI().getRawPath()`.
    pub fn raw_path(&self) -> &str {
        &self.raw_path
    }

    /// `getRequestURI().getRawQuery()`.
    pub fn raw_query(&self) -> Option<&str> {
        self.raw_query.as_deref()
    }

    /// `getRequestHeaders().getFirst(name)`, the name in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers.iter().find(|(k, _)| *k == name).map(|(_, v)| v.as_str())
    }

    /// `getRemoteAddress()`.
    pub fn remote(&self) -> SocketAddr {
        self.remote
    }

    /// Whether the body comes in chunks (`Transfer-Encoding: chunked`): the JDK's chunked stream throws its first
    /// failure again at every later read, its close's drain included, where a body of a length fails afresh.
    pub fn chunked(&self) -> bool {
        matches!(self.body, Body::Chunked { .. })
    }

    /// Reads up to `buf.len()` bytes of the body; 0 at its end.
    pub fn read_body(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            match &mut self.body {
                Body::Fixed(0) => return Ok(0),
                Body::Fixed(left) => {
                    let want = buf.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
                    let n = self.input.read(&mut buf[..want])?;
                    if n == 0 {
                        return Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "connection closed before all data received",
                        ));
                    }
                    *left -= n as u64;
                    return Ok(n);
                }
                Body::Chunked { done: true, .. } => return Ok(0),
                Body::Chunked { left_in_chunk, done } => {
                    if *left_in_chunk == 0 {
                        let size = chunk_header(self.input)?;
                        if size == 0 {
                            // The trailer, to its empty line, held to a head's size.
                            let mut left = MAX_HEADER as u64;
                            loop {
                                let mut line = Vec::new();
                                let n = self.input.by_ref().take(left).read_until(b'\n', &mut line)?;
                                if n == 0 || line == b"\r\n" || line == b"\n" {
                                    break;
                                }
                                left -= n as u64;
                                if left == 0 {
                                    return Err(io::Error::new(io::ErrorKind::InvalidData, "Maximum header exceeded"));
                                }
                            }
                            *done = true;
                            return Ok(0);
                        }
                        *left_in_chunk = size;
                        continue;
                    }
                    let want = buf.len().min(usize::try_from(*left_in_chunk).unwrap_or(usize::MAX));
                    let n = self.input.read(&mut buf[..want])?;
                    if n == 0 {
                        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "end of stream reading chunk"));
                    }
                    *left_in_chunk -= n as u64;
                    if *left_in_chunk == 0 {
                        let mut crlf = [0u8; 2];
                        self.input.read_exact(&mut crlf)?;
                    }
                    return Ok(n);
                }
            }
        }
    }

    /// What `close` does with a body the handler left: drained when at most `DRAIN` is left; whether the
    /// connection may serve another request.
    fn drain(&mut self) -> bool {
        let mut buf = vec![0u8; 8192];
        let mut drained: u64 = 0;
        loop {
            match self.read_body(&mut buf) {
                Ok(0) => return true,
                Ok(n) => {
                    drained += n as u64;
                    if drained > DRAIN {
                        return false;
                    }
                }
                Err(_) => return false,
            }
        }
    }
}

/// A chunk's size line, its extensions after `;` ignored (`ChunkedInputStream.readChunkHeader`).
fn chunk_header(input: &mut BufReader<TcpStream>) -> io::Result<u64> {
    let mut line = Vec::new();
    input.by_ref().take(2050).read_until(b'\n', &mut line)?;
    if !line.ends_with(b"\r\n") {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid chunk header"));
    }
    let digits = line[..line.len() - 2].split(|&b| b == b';').next().unwrap_or(&[]);
    if digits.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "missing chunk length"));
    }
    let mut len: u64 = 0;
    for &c in digits {
        let v = (c as char)
            .to_digit(16)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid chunk length"))?;
        len = len * 16 + u64::from(v);
        if len > i32::MAX as u64 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "chunk length too big"));
        }
    }
    Ok(len)
}

pub type Handler = dyn Fn(&mut Exchange<'_>) -> Response + Send + Sync;

/// `HttpServer`: listening until `stop`.
pub struct Server {
    address: SocketAddr,
    stopping: Arc<AtomicBool>,
    open: Arc<Mutex<HashMap<u64, TcpStream>>>,
    busy: Arc<AtomicU64>,
    acceptor: Option<JoinHandle<()>>,
}

impl Server {
    /// `HttpServer.create(bind, backlog)` with `handler` on the context `/`, started.
    pub fn start(bind: SocketAddr, handler: Arc<Handler>) -> io::Result<Server> {
        let listener = TcpListener::bind(bind)?;
        let address = listener.local_addr()?;
        let stopping = Arc::new(AtomicBool::new(false));
        let open: Arc<Mutex<HashMap<u64, TcpStream>>> = Arc::new(Mutex::new(HashMap::new()));
        let busy = Arc::new(AtomicU64::new(0));
        let acceptor = {
            let (stopping, open, busy) = (stopping.clone(), open.clone(), busy.clone());
            std::thread::Builder::new().name("admin-api-accept".into()).spawn(move || {
                let mut next: u64 = 0;
                for stream in listener.incoming() {
                    if stopping.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(stream) = stream else {
                        // Out of descriptors, say: a wait, not a spin, until a connection closes.
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    };
                    if open.lock().expect("the open connections").len() >= MAX_CONNECTIONS {
                        drop(stream);
                        continue;
                    }
                    next += 1;
                    let id = next;
                    let Ok(clone) = stream.try_clone() else { continue };
                    open.lock().expect("the open connections").insert(id, clone);
                    let (handler, mine, busy) = (handler.clone(), open.clone(), busy.clone());
                    let spawned = std::thread::Builder::new().name("admin-api".into()).spawn(move || {
                        serve(stream, &*handler, &busy);
                        mine.lock().expect("the open connections").remove(&id);
                    });
                    if spawned.is_err() {
                        open.lock().expect("the open connections").remove(&id);
                    }
                }
            })?
        };
        Ok(Server { address, stopping, open, busy, acceptor: Some(acceptor) })
    }

    /// `getAddress()`.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// `stop(1)`: no more connections taken, a second at most for the exchanges under way, then every connection
    /// closed.
    pub fn stop(&mut self) {
        if self.stopping.swap(true, Ordering::SeqCst) {
            return;
        }
        let wake = if self.address.ip().is_unspecified() {
            SocketAddr::new(
                if self.address.is_ipv4() { [127, 0, 0, 1].into() } else { std::net::Ipv6Addr::LOCALHOST.into() },
                self.address.port(),
            )
        } else {
            self.address
        };
        let _ = TcpStream::connect_timeout(&wake, Duration::from_secs(1));
        if let Some(a) = self.acceptor.take() {
            let _ = a.join();
        }
        let until = Instant::now() + Duration::from_secs(1);
        while self.busy.load(Ordering::SeqCst) > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        for (_, s) in self.open.lock().expect("the open connections").drain() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A line of the request's head, as `Request.readLine` reads it: to CRLF or LF, a lone CR refused, a control
/// character refused; none at the stream's end.
enum Line {
    Text(String),
    End,
    Bad(&'static str),
}

fn read_line(input: &mut BufReader<TcpStream>, first_on_connection: bool) -> io::Result<Line> {
    let mut out = String::new();
    let mut offset = 0;
    loop {
        let mut byte = [0u8; 1];
        if input.read(&mut byte)? == 0 {
            return Ok(Line::End);
        }
        let c = byte[0];
        if c == b'\r' {
            let mut next = [0u8; 1];
            if input.read(&mut next)? == 0 || next[0] != b'\n' {
                return Ok(Line::Bad("Invalid CR in request header"));
            }
            return Ok(Line::Text(out));
        }
        if c == b'\n' {
            return Ok(Line::Text(out));
        }
        if first_on_connection && offset == 0 {
            if c < 32 {
                return Ok(Line::Bad("Unexpected start of request line"));
            }
            offset += 1;
        }
        if c == 0x7f || (c < b' ' && c != b'\t') {
            return Ok(Line::Bad("Invalid character in request header"));
        }
        out.push(c as char);
        if out.len() + 32 > MAX_HEADER {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Maximum header exceeded"));
        }
    }
}

/// The request's header fields as `Request.headers` reads them: a continuation line joined with a space, the value
/// trimmed of what is `<= ' '` at both ends, a line with no colon an empty name. The head, its request line of
/// `request_line` bytes and each line 32 more, is held to [`MAX_HEADER`] as a whole.
fn read_headers(
    input: &mut BufReader<TcpStream>,
    request_line: usize,
) -> io::Result<Result<Vec<(String, String)>, String>> {
    let mut raw: Vec<String> = Vec::new();
    let mut size = request_line + 32;
    loop {
        match read_line(input, false)? {
            Line::End => break,
            Line::Bad(why) => return Ok(Err(why.to_string())),
            Line::Text(l) if l.is_empty() => break,
            Line::Text(l) => {
                size += l.len() + 32;
                if size > MAX_HEADER {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "Maximum header exceeded"));
                }
                if (l.starts_with(' ') || l.starts_with('\t')) && !raw.is_empty() {
                    let last = raw.last_mut().expect("a field before");
                    last.push(' ');
                    last.push_str(&l.replace('\t', " ")[1..]);
                } else {
                    raw.push(l.replace('\t', " "));
                }
                if raw.len() > MAX_HEADERS {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Maximum number of request headers exceeded",
                    ));
                }
            }
        }
    }
    let mut out = Vec::new();
    for line in raw {
        let line = line.trim_end_matches(|c: char| c <= ' ');
        match line.find(':') {
            Some(at) if at > 0 => {
                let key = &line[..at];
                let value = line[at + 1..].trim_start_matches(|c: char| c <= ' ');
                out.push((key.to_string(), value.to_string()));
            }
            _ => {
                if !line.is_empty() && !line.starts_with(' ') {
                    return Ok(Err("Missing field separator".to_string()));
                }
                out.push((String::new(), line.trim_start_matches(|c: char| c <= ' ').to_string()));
            }
        }
    }
    Ok(Ok(out))
}

/// `Utils.isValidName`: an RFC 7230 token.
fn valid_name(k: &str) -> bool {
    !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c))
}

/// The status line's reason (`Code.msg`), as the JDK writes it with its leading space.
fn reason(code: u16) -> &'static str {
    match code {
        100 => " Continue",
        200 => " OK",
        201 => " Created",
        204 => " No Content",
        400 => " Bad Request",
        401 => " Unauthorized",
        403 => " Forbidden",
        404 => " Not Found",
        405 => " Method Not Allowed",
        409 => " Conflict",
        413 => " Request Entity Too Large",
        422 => "",
        500 => " Internal Server Error",
        501 => " Not Implemented",
        503 => " Service Unavailable",
        _ => "",
    }
}

/// Whether `uri` reads as a `java.net.URI`: its characters each legal where they stand, an escape `%` and two hex
/// digits.
fn uri_reads(uri: &str) -> bool {
    let (before, fragment) = uri.split_once('#').map_or((uri, None), |(a, b)| (a, Some(b)));
    let (path, query) = before.split_once('?').map_or((before, None), |(a, b)| (a, Some(b)));
    let legal = |s: &str, extra: &str| {
        let b: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < b.len() {
            let c = b[i];
            if c == '%' {
                if !(b.get(i + 1).is_some_and(char::is_ascii_hexdigit)
                    && b.get(i + 2).is_some_and(char::is_ascii_hexdigit))
                {
                    return false;
                }
                i += 3;
                continue;
            }
            let ok = if c.is_ascii() {
                c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) || ";/:@&=+$,".contains(c) || extra.contains(c)
            } else {
                !c.is_control() && !c.is_whitespace()
            };
            if !ok {
                return false;
            }
            i += 1;
        }
        true
    };
    legal(path, "") && query.is_none_or(|q| legal(q, "?[]")) && fragment.is_none_or(|f| legal(f, "?[]"))
}

/// The JDK's refusal of a request it gives no handler: its status, `<h1>` and why, the connection closed.
fn reject(out: &mut TcpStream, code: u16, why: &str) {
    let text = format!("<h1>{code}{}</h1>{why}", reason(code));
    let reply = format!(
        "HTTP/1.1 {code}{}\r\nContent-Length: {}\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n{text}",
        reason(code),
        text.len()
    );
    let _ = out.write_all(&latin1(&reply));
    let _ = out.flush();
}

fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}

/// `Date`'s value, RFC 1123 in GMT.
fn http_date(now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, rem % 3600 / 60, rem % 60);
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let name =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(month - 1) as usize];
    format!("{weekday}, {d:02} {name} {year} {h:02}:{m:02}:{s:02} GMT")
}

/// The connection's requests, one after another, until it closes or one says it is the last.
fn serve(stream: TcpStream, handler: &Handler, busy: &AtomicU64) {
    let Ok(remote) = stream.peer_addr() else { return };
    let Ok(mut out) = stream.try_clone() else { return };
    let mut input = BufReader::new(stream);
    let mut first = true;
    loop {
        let _ = input.get_ref().set_read_timeout(Some(IDLE));
        let line = loop {
            match read_line(&mut input, first) {
                Ok(Line::Text(l)) if l.is_empty() => continue,
                Ok(Line::Text(l)) => break l,
                Ok(Line::Bad(why)) => return reject(&mut out, 400, why),
                Ok(Line::End) | Err(_) => return,
            }
        };
        first = false;
        busy.fetch_add(1, Ordering::SeqCst);
        let keep = exchange(&line, &mut input, &mut out, remote, handler);
        busy.fetch_sub(1, Ordering::SeqCst);
        if !keep {
            let _ = out.shutdown(Shutdown::Both);
            return;
        }
    }
}

/// One request after its request line `line`; whether the connection may serve another.
fn exchange(
    line: &str,
    input: &mut BufReader<TcpStream>,
    out: &mut TcpStream,
    remote: SocketAddr,
    handler: &Handler,
) -> bool {
    let Some(space) = line.find(' ') else {
        reject(out, 400, "Bad request line");
        return false;
    };
    let method = &line[..space];
    let Some(second) = line[space + 1..].find(' ').map(|i| i + space + 1) else {
        reject(out, 400, "Bad request line");
        return false;
    };
    let uri = &line[space + 1..second];
    let version = &line[second + 1..];
    if uri.starts_with("//") || !uri_reads(uri) {
        reject(out, 400, "Bad request URI");
        return false;
    }
    let headers = match read_headers(input, line.len()) {
        Ok(Ok(h)) => h,
        Ok(Err(why)) => {
            reject(out, 400, &format!("Failed to parse headers: {why}"));
            return false;
        }
        Err(_) => return false,
    };
    if headers.iter().any(|(k, _)| !valid_name(k)) {
        reject(out, 400, "Header key contains illegal characters");
        return false;
    }
    let all = |name: &str| -> Vec<&str> {
        headers.iter().filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str()).collect()
    };
    let lengths = all("Content-Length");
    let codings = all("Transfer-encoding");
    if !lengths.is_empty() && (!codings.is_empty() || lengths.len() > 1) {
        reject(out, 400, "Conflicting or malformed headers detected");
        return false;
    }
    let body = if let Some(te) = codings.first() {
        if te.eq_ignore_ascii_case("chunked") && codings.len() == 1 {
            Body::Chunked { left_in_chunk: 0, done: false }
        } else {
            reject(out, 501, "Unsupported Transfer-Encoding value");
            return false;
        }
    } else {
        match lengths.first() {
            None => Body::Fixed(0),
            Some(v) => match fastrsc_java::number::parse_long(v, 10) {
                Err(_) => {
                    reject(out, 400, "NumberFormatException thrown");
                    return false;
                }
                Ok(n) if n < 0 => {
                    reject(out, 400, "Illegal Content-Length value");
                    return false;
                }
                Ok(n) => Body::Fixed(n as u64),
            },
        }
    };
    let hosts = all("Host");
    if hosts.is_empty() {
        if !version.eq_ignore_ascii_case("http/1.0") {
            reject(out, 400, "Missing Host header");
            return false;
        }
    } else if hosts.len() > 1 {
        reject(out, 400, "Multiple Host headers");
        return false;
    } else if hosts[0].contains(',') {
        reject(out, 400, "Multiple Host header values");
        return false;
    }
    let (raw_path, raw_query) = split_uri(uri);
    if !(raw_path.starts_with('/') || raw_path.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("%2f"))) {
        reject(out, 404, "No context found for request");
        return false;
    }
    let connection = all("Connection").first().map(|c| c.to_string());
    let mut close = connection.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("close"));
    let mut extra: Vec<(String, String)> = Vec::new();
    if version.eq_ignore_ascii_case("http/1.0") {
        match connection.as_deref() {
            None => {
                close = true;
                extra.push(("Connection".into(), "close".into()));
            }
            Some(c) if c.eq_ignore_ascii_case("keep-alive") => {
                extra.push(("Connection".into(), "keep-alive".into()));
                extra.push(("Keep-Alive".into(), format!("timeout={}", IDLE.as_secs())));
            }
            Some(_) => {}
        }
    }
    if all("Expect").first().is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) {
        let _ = out.write_all(b"HTTP/1.1 100 Continue\r\nContent-Length: 0\r\n\r\n");
    }
    let head = method == "HEAD";
    let mut x = Exchange {
        method: method.to_string(),
        raw_path,
        raw_query,
        headers: headers.iter().map(|(k, v)| (k.to_ascii_lowercase(), v.clone())).collect(),
        remote,
        input,
        body,
    };
    let r = handler(&mut x);
    let mut reply = format!("HTTP/1.1 {}{}\r\n", r.status, reason(r.status));
    reply.push_str(&format!("Date: {}\r\n", http_date(SystemTime::now())));
    for (k, v) in extra.iter().chain(&r.headers) {
        reply.push_str(&format!("{k}: {v}\r\n"));
    }
    let no_length = (100..200).contains(&r.status) || r.status == 204;
    let body: &[u8] = if head || no_length { &[] } else { r.body.as_deref().unwrap_or(&[]) };
    if !no_length {
        reply.push_str(&format!("Content-length: {}\r\n", body.len()));
    }
    reply.push_str("\r\n");
    let mut bytes = latin1(&reply);
    bytes.extend_from_slice(body);
    if out.write_all(&bytes).and_then(|()| out.flush()).is_err() {
        return false;
    }
    let drained = x.drain();
    drained && !close
}

/// The request target's raw path and raw query, as `URI.getRawPath` and `getRawQuery` give them: a fragment left
/// out, an absolute URI's scheme and authority left out.
fn split_uri(uri: &str) -> (String, Option<String>) {
    let uri = uri.split_once('#').map_or(uri, |(a, _)| a);
    let (mut path, query) = uri.split_once('?').map_or((uri, None), |(a, b)| (a, Some(b.to_string())));
    if let Some(colon) = path.find(':')
        && path[..colon].chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        && path[..colon].starts_with(|c: char| c.is_ascii_alphabetic())
    {
        let rest = &path[colon + 1..];
        path = match rest.strip_prefix("//") {
            Some(authority) => authority.find('/').map_or("", |i| &authority[i..]),
            None => rest,
        };
    }
    (path.to_string(), query)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server whose handler answers without reading the body, as a refusal does.
    fn refusing() -> Server {
        let handler: Arc<Handler> =
            Arc::new(|_: &mut Exchange<'_>| Response { status: 401, headers: Vec::new(), body: None });
        Server::start("127.0.0.1:0".parse().unwrap(), handler).unwrap()
    }

    /// Writes `head`, then `filler` until the server stops taking it; how much of the filler it took.
    fn taken(server: &Server, head: &[u8], filler: &[u8], most: usize) -> usize {
        let mut s = TcpStream::connect(server.address()).unwrap();
        s.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(head).unwrap();
        let mut sent = 0;
        while sent < most {
            match s.write(filler) {
                Ok(n) => sent += n,
                Err(_) => break,
            }
        }
        sent
    }

    #[test]
    fn a_request_trailer_is_read_no_further_than_a_head() {
        let mut server = refusing();
        let head = b"POST /v1/x HTTP/1.1\r\nHost: h\r\nTransfer-Encoding: chunked\r\n\r\n0\r\nX-Trailer: ";
        let sent = taken(&server, head, &[b'a'; 64 * 1024], 128 << 20);
        assert!(sent < 32 << 20, "{sent} bytes of one trailer line taken");
        server.stop();
    }

    #[test]
    fn a_request_head_is_held_to_its_size_across_its_lines() {
        let mut server = refusing();
        let mut filler = Vec::new();
        for _ in 0..8 {
            filler.extend_from_slice(b"\r\n ");
            filler.extend(std::iter::repeat_n(b'a', 300 * 1024));
        }
        let head = b"GET /v1/x HTTP/1.1\r\nHost: h\r\nX-Long: a";
        let sent = taken(&server, head, &filler, 128 << 20);
        assert!(sent < 32 << 20, "{sent} bytes of one header's continuation lines taken");
        server.stop();
    }

    /// Past 256 connections open, one more is closed as it is accepted, and once one of them closes another is
    /// served. A deliberate deviation (design §2, D-admin-connections).
    #[test]
    fn connections_past_the_bound_are_closed_as_they_come() {
        let mut server = refusing();
        let held: Vec<TcpStream> =
            (0..MAX_CONNECTIONS).map(|_| TcpStream::connect(server.address()).unwrap()).collect();
        let at = Instant::now();
        while server.open.lock().unwrap().len() < MAX_CONNECTIONS {
            assert!(at.elapsed() < Duration::from_secs(10), "the held connections taken");
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut past = TcpStream::connect(server.address()).unwrap();
        past.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut buf = [0u8; 1];
        let read = past.read(&mut buf);
        assert!(
            matches!(read, Ok(0)) || matches!(&read, Err(e) if e.kind() == io::ErrorKind::ConnectionReset),
            "closed, not held: {read:?}"
        );
        drop(held);
        let at = Instant::now();
        while server.open.lock().unwrap().len() >= MAX_CONNECTIONS {
            assert!(at.elapsed() < Duration::from_secs(10), "the held connections given back");
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut again = TcpStream::connect(server.address()).unwrap();
        again.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        again.write_all(b"GET /v1/x HTTP/1.1\r\nHost: h\r\nConnection: close\r\n\r\n").unwrap();
        let mut answer = String::new();
        again.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
        server.stop();
    }

    #[test]
    fn a_date_as_the_jdk_writes_it() {
        assert_eq!(http_date(UNIX_EPOCH), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(http_date(UNIX_EPOCH + Duration::from_secs(1_798_106_400)), "Thu, 24 Dec 2026 10:00:00 GMT");
    }

    #[test]
    fn uris_as_java_net_uri_reads_them() {
        for good in ["/v1/accounts/Plain%20Joe", "/v1/logins?ip=10.0.0.0%2F24&x=[1]", "/a/é", "/a#f"] {
            assert!(uri_reads(good), "{good}");
        }
        for bad in ["/a b", "/a%2", "/a%zz", "/a[1]", "/a\"", "/a|b", "/a{"] {
            assert!(!uri_reads(bad), "{bad}");
        }
        assert_eq!(split_uri("/v1/x?a=1#f"), ("/v1/x".to_string(), Some("a=1".to_string())));
        assert_eq!(split_uri("http://h:1/v1/x"), ("/v1/x".to_string(), None));
        assert_eq!(split_uri("/v1/x?"), ("/v1/x".to_string(), Some(String::new())));
    }
}
