//! The JDK's `HttpClient` as `OAuth` calls it (`OAuth.java`): one request a connection, over TLS for `https` with the
//! system's trusted certificates (the Discord webhooks' own), its connection given up after a connect timeout and its
//! socket reads after the request's timeout, redirects never followed, the answer's status and body read whole
//! ([`send`]) or handed on as it comes ([`stream`]).
//! HTTP/1.1 alone: the JDK's client would offer HTTP/2 (ALPN on TLS, an `h2c` upgrade on plain HTTP), which changes
//! the bytes a provider sees and not what it answers.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use fastrsc_java::uri::Uri;

/// A request: its method, URI, headers in the order set, and body.
pub struct Request<'a> {
    pub method: &'a str,
    pub uri: &'a Uri,
    pub headers: Vec<(&'a str, String)>,
    pub body: Option<Vec<u8>>,
    /// The connect timeout, then each read's and write's.
    pub timeout: Duration,
}

/// An answer: its status and its body, read up to `limit` bytes and one more.
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// An answer's head: its status and its headers, in the order sent.
pub struct Head {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

/// Where an answer goes as it is read: its head, then its body's bytes as they come, its chunks' framing taken off.
/// The body is read while `body` answers true.
pub trait Taker {
    fn head(&mut self, head: Head) -> io::Result<()>;
    fn body(&mut self, data: &[u8]) -> io::Result<bool>;
}

/// The answer read whole, its body up to `cap` bytes.
struct Whole {
    status: u16,
    body: Vec<u8>,
    cap: usize,
}

impl Taker for Whole {
    fn head(&mut self, head: Head) -> io::Result<()> {
        self.status = head.status;
        Ok(())
    }

    fn body(&mut self, data: &[u8]) -> io::Result<bool> {
        let take = data.len().min(self.cap - self.body.len());
        self.body.extend_from_slice(&data[..take]);
        Ok(self.body.len() < self.cap)
    }
}

/// Sends `r`, and reads its answer, its body up to `limit + 1` bytes so a longer one shows as longer than `limit`.
pub fn send(r: &Request<'_>, limit: usize) -> io::Result<Answer> {
    let mut whole = Whole { status: 0, body: Vec::new(), cap: limit.saturating_add(1) };
    stream(r, &mut whole)?;
    Ok(Answer { status: whole.status, body: whole.body })
}

/// Sends `r`, and hands its answer to `to` as it is read.
pub fn stream(r: &Request<'_>, to: &mut dyn Taker) -> io::Result<()> {
    let tls = match r.uri.scheme().map(str::to_ascii_lowercase).as_deref() {
        Some("https") => true,
        Some("http") => false,
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("invalid URI scheme: {}", r.uri))),
    };
    let host = r.uri.host().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no host"))?.to_string();
    let default = if tls { 443 } else { 80 };
    let port = if r.uri.port() < 0 { default } else { r.uri.port() as u16 };
    let tcp = connect(&host, port, r.timeout)?;
    tcp.set_read_timeout(Some(r.timeout))?;
    tcp.set_write_timeout(Some(r.timeout))?;
    let mut target = r.uri.raw_path().filter(|p| !p.is_empty()).unwrap_or("/").to_string();
    if let Some(q) = r.uri.raw_query() {
        target.push('?');
        target.push_str(q);
    }
    let authority = if port == default { host.clone() } else { format!("{host}:{port}") };
    let mut head = format!("{} {target} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n", r.method);
    if let Some(b) = &r.body {
        head.push_str(&format!("Content-Length: {}\r\n", b.len()));
    }
    for (name, value) in &r.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let mut request = head.into_bytes();
    if let Some(b) = &r.body {
        request.extend_from_slice(b);
    }
    let head_only = r.method == "HEAD";
    if !tls {
        return exchange(tcp, &request, head_only, to);
    }
    let config = fastrsc_server::host::discord_webhooks::tls_config().map_err(io::Error::other)?;
    let name = rustls::pki_types::ServerName::try_from(host).map_err(io::Error::other)?;
    let connection = rustls::ClientConnection::new(config, name).map_err(io::Error::other)?;
    exchange(rustls::StreamOwned::new(connection, tcp), &request, head_only, to)
}

fn connect(host: &str, port: u16, timeout: Duration) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, host.to_string());
    for at in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&at, timeout) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The most of an answer's head read, `jdk.http.maxHeaderSize`'s default.
const MAX_HEAD: usize = 384 << 10;

/// `head_only` for an answer to `HEAD`, which has no body whatever its head says.
fn exchange(mut stream: impl Read + Write, request: &[u8], head_only: bool, to: &mut dyn Taker) -> io::Result<()> {
    stream.write_all(request)?;
    stream.flush()?;
    let mut r = BufReader::new(stream);
    let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, why.to_string());
    let status_line = line(&mut r)?;
    let mut parts = status_line.splitn(3, ' ');
    if !parts.next().is_some_and(|v| v.starts_with("HTTP/1.")) {
        return Err(bad("Invalid Http response"));
    }
    let status: u16 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(|| bad("Invalid status line"))?;
    let mut length = None;
    let mut chunked = false;
    let mut headers = Vec::new();
    let mut held = status_line.len();
    loop {
        let h = line(&mut r)?;
        if h.is_empty() {
            break;
        }
        held += h.len();
        if held > MAX_HEAD {
            return Err(bad("the answer's head is too large"));
        }
        let Some((name, value)) = h.split_once(':') else { continue };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            length = Some(value.parse::<usize>().map_err(|_| bad("Invalid Content-Length"))?);
        } else if name.eq_ignore_ascii_case("transfer-encoding") && value.to_ascii_lowercase().contains("chunked") {
            chunked = true;
        }
        headers.push((name.trim().to_string(), value.to_string()));
    }
    to.head(Head { status, headers })?;
    if head_only || status == 204 || status == 304 {
        return Ok(());
    }
    let mut buf = vec![0u8; 16 << 10];
    let most = buf.len();
    if chunked {
        loop {
            let size = line(&mut r)?;
            let size = size.split(';').next().unwrap_or("").trim();
            let mut n = usize::from_str_radix(size, 16).map_err(|_| bad("Invalid chunk size"))?;
            if n == 0 {
                return Ok(());
            }
            while n > 0 {
                let take = n.min(most);
                r.read_exact(&mut buf[..take])?;
                n -= take;
                if !to.body(&buf[..take])? {
                    return Ok(());
                }
            }
            line(&mut r)?;
        }
    }
    let mut left = length.unwrap_or(usize::MAX);
    while left > 0 {
        let got = r.read(&mut buf[..left.min(most)])?;
        if got == 0 {
            if length.is_some() {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            return Ok(());
        }
        left -= got;
        if !to.body(&buf[..got])? {
            return Ok(());
        }
    }
    Ok(())
}

/// A header line, its CRLF taken off.
fn line(r: &mut impl BufRead) -> io::Result<String> {
    let mut b = Vec::new();
    r.take(64 * 1024).read_until(b'\n', &mut b)?;
    if !b.ends_with(b"\n") {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the connection closed within the answer's head"));
    }
    b.pop();
    if b.ends_with(b"\r") {
        b.pop();
    }
    Ok(String::from_utf8_lossy(&b).into_owned())
}
