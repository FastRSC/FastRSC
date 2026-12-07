//! An HTTP/1.1 client for the website and the release's files: one kept-alive connection per origin, TLS by rustls,
//! redirects followed as Java's `HttpClient.Redirect.NORMAL` follows them.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// A URL of the website or the release: scheme, host (brackets kept for IPv6), port, and the path with its query.
#[derive(Clone, Debug, PartialEq)]
pub struct Url {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub fn parse(s: &str) -> Result<Url, String> {
        let (scheme, rest) = s.split_once("://").ok_or_else(|| format!("not a URL: {}", s))?;
        let scheme = scheme.to_ascii_lowercase();
        let (authority, path) = match rest.find(['/', '?', '#']) {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let authority = authority.rsplit('@').next().unwrap_or(authority);
        let (host, port) = if authority.starts_with('[') {
            match authority.find(']') {
                Some(i) => (&authority[..=i], authority[i + 1..].strip_prefix(':')),
                None => return Err(format!("not a URL: {}", s)),
            }
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h, Some(p)),
                None => (authority, None),
            }
        };
        if host.is_empty() {
            return Err(format!("no host in {}", s));
        }
        let default = match scheme.as_str() {
            "https" | "wss" | "tls" => 443,
            _ => 80,
        };
        let port = match port {
            Some("") | None => default,
            Some(p) => p.parse().map_err(|_| format!("not a port in {}", s))?,
        };
        let path = path.split('#').next().unwrap_or("");
        let path = if path.is_empty() || path.starts_with('?') { format!("/{}", path) } else { path.to_string() };
        Ok(Url { scheme, host: host.to_string(), port, path })
    }

    pub fn origin(&self) -> String {
        format!("{}://{}:{}", self.scheme, self.host, self.port)
    }

    fn host_header(&self) -> String {
        let default = if self.scheme == "https" { 443 } else { 80 };
        if self.port == default { self.host.clone() } else { format!("{}:{}", self.host, self.port) }
    }

    /// `URI.resolve` of a relative or absolute reference, as a redirect's `Location` and a release's files need it.
    pub fn resolve(&self, r: &str) -> Result<Url, String> {
        if r.contains("://") {
            return Url::parse(r);
        }
        let path = if r.starts_with("//") {
            return Url::parse(&format!("{}:{}", self.scheme, r));
        } else if r.starts_with('/') {
            r.to_string()
        } else {
            let base = self.path.split('?').next().unwrap_or("/");
            let dir = &base[..base.rfind('/').map(|i| i + 1).unwrap_or(0)];
            format!("{}{}", dir, r)
        };
        Ok(Url { path, ..self.clone() })
    }

    pub fn host_name(&self) -> &str {
        self.host.trim_start_matches('[').trim_end_matches(']')
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let default = match self.scheme.as_str() {
            "https" | "wss" => 443,
            _ => 80,
        };
        if self.port == default {
            write!(f, "{}://{}{}", self.scheme, self.host, self.path)
        } else {
            write!(f, "{}://{}:{}{}", self.scheme, self.host, self.port, self.path)
        }
    }
}

/// Why a request failed: the connection never made (the website never saw it), or anything after.
#[derive(Debug)]
pub enum Error {
    Connect(String),
    Other(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Connect(m) | Error::Other(m) => f.write_str(m),
        }
    }
}

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

struct Conn {
    io: Box<dyn Stream>,
    buf: Vec<u8>,
}

/// Connections kept for their next request, one per origin.
fn idle() -> &'static Mutex<HashMap<String, Conn>> {
    static I: std::sync::OnceLock<Mutex<HashMap<String, Conn>>> = std::sync::OnceLock::new();
    I.get_or_init(|| Mutex::new(HashMap::new()))
}

async fn connect(u: &Url) -> Result<Conn, Error> {
    let addr = format!("{}:{}", u.host_name(), u.port);
    let tcp = match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => return Err(Error::Connect(connect_message(&e))),
        Err(_) => return Err(Error::Connect("HTTP connect timed out".into())),
    };
    let _ = tcp.set_nodelay(true);
    let io: Box<dyn Stream> = if u.scheme == "https" {
        let c = tokio_rustls::TlsConnector::from(crate::tls::http());
        let name = crate::tls::server_name(&u.host).map_err(Error::Other)?;
        Box::new(c.connect(name, tcp).await.map_err(|e| Error::Other(e.to_string()))?)
    } else {
        Box::new(tcp)
    };
    Ok(Conn { io, buf: Vec::new() })
}

/// A request: `method`, `url`, the headers, a body; the answer with its whole body, at most `max` bytes of it, read in
/// `timeout` (the headers) and `body_timeout` (the rest).
pub struct Request<'a> {
    pub method: &'a str,
    pub url: Url,
    pub headers: Vec<(&'a str, String)>,
    pub body: Option<Vec<u8>>,
    pub timeout: Duration,
    pub max: usize,
}

pub async fn send(mut r: Request<'_>) -> Result<Response, Error> {
    for _ in 0..=5 {
        let resp = once(&r).await?;
        if matches!(resp.response.status, 301 | 302 | 303 | 307 | 308) {
            if let Some(loc) = resp.location.clone() {
                let next = r.url.resolve(&loc).map_err(Error::Other)?;
                if r.url.scheme == "https" && next.scheme == "http" {
                    return Ok(resp.response);
                }
                if resp.response.status == 303 || (matches!(resp.response.status, 301 | 302) && r.method == "POST") {
                    r.method = "GET";
                    r.body = None;
                    r.headers.retain(|h| !h.0.eq_ignore_ascii_case("content-type"));
                }
                r.url = next;
                continue;
            }
        }
        return Ok(resp.response);
    }
    Err(Error::Other("too many redirects".into()))
}

struct Answered {
    response: Response,
    location: Option<String>,
}

async fn once(r: &Request<'_>) -> Result<Answered, Error> {
    let origin = r.url.origin();
    let kept = idle().lock().expect("idle").remove(&origin);
    let fresh = kept.is_none();
    let mut c = match kept {
        Some(c) => c,
        None => connect(&r.url).await?,
    };
    let mut head = format!("{} {} HTTP/1.1\r\nHost: {}\r\n", r.method, r.url.path, r.url.host_header());
    head.push_str(&format!("User-Agent: fastrsc-cli/{}\r\n", crate::VERSION));
    for (k, v) in &r.headers {
        head.push_str(&format!("{}: {}\r\n", k, v));
    }
    if let Some(b) = &r.body {
        head.push_str(&format!("Content-Length: {}\r\n", b.len()));
    } else if r.method == "POST" {
        head.push_str("Content-Length: 0\r\n");
    }
    head.push_str("\r\n");
    let mut out = head.into_bytes();
    if let Some(b) = &r.body {
        out.extend_from_slice(b);
    }
    let result = tokio::time::timeout(r.timeout, exchange(&mut c, &out, r.max)).await;
    match result {
        Ok(Ok((a, keep))) => {
            if keep {
                idle().lock().expect("idle").insert(origin, c);
            }
            Ok(a)
        }
        Ok(Err(e)) if !fresh => {
            // A kept connection the server had closed: the request goes again on a new one.
            let _ = e;
            let mut c = connect(&r.url).await?;
            match tokio::time::timeout(r.timeout, exchange(&mut c, &out, r.max)).await {
                Ok(Ok((a, keep))) => {
                    if keep {
                        idle().lock().expect("idle").insert(origin, c);
                    }
                    Ok(a)
                }
                Ok(Err(e)) => Err(Error::Other(e)),
                Err(_) => Err(Error::Other("request timed out".into())),
            }
        }
        Ok(Err(e)) => Err(Error::Other(e)),
        Err(_) => Err(Error::Other("request timed out".into())),
    }
}

async fn exchange(c: &mut Conn, out: &[u8], max: usize) -> Result<(Answered, bool), String> {
    c.io.write_all(out).await.map_err(|e| e.to_string())?;
    c.io.flush().await.map_err(|e| e.to_string())?;
    let head_end = loop {
        if let Some(i) = find(&c.buf, b"\r\n\r\n") {
            break i;
        }
        if c.buf.len() > 64 * 1024 {
            return Err("the answer's head is too long".into());
        }
        if fill(c).await? == 0 {
            return Err("the connection closed before an answer".into());
        }
    };
    let head = String::from_utf8_lossy(&c.buf[..head_end]).into_owned();
    c.buf.drain(..head_end + 4);
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("not an HTTP answer: {}", status_line))?;
    let mut length: Option<usize> = None;
    let mut chunked = false;
    let mut close = status_line.starts_with("HTTP/1.0");
    let mut location = None;
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        let v = v.trim();
        match k.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = v.parse().ok(),
            "transfer-encoding" => chunked = v.to_ascii_lowercase().contains("chunked"),
            "connection" => close = close || v.eq_ignore_ascii_case("close"),
            "location" => location = Some(v.to_string()),
            _ => {}
        }
    }
    let mut body = Vec::new();
    if status / 100 == 1 || status == 204 || status == 304 {
    } else if chunked {
        loop {
            let line = read_line(c).await?;
            let size = usize::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16)
                .map_err(|_| "a bad chunk".to_string())?;
            if size == 0 {
                loop {
                    if read_line(c).await?.is_empty() {
                        break;
                    }
                }
                break;
            }
            read_exact(c, size, &mut body, max).await?;
            read_line(c).await?;
        }
    } else if let Some(n) = length {
        read_exact(c, n, &mut body, max).await?;
    } else {
        close = true;
        loop {
            body.extend_from_slice(&c.buf);
            c.buf.clear();
            if body.len() > max {
                return Err(format!("the answer is larger than {} bytes", max));
            }
            if fill(c).await? == 0 {
                break;
            }
        }
    }
    Ok((Answered { response: Response { status, body }, location }, !close))
}

/// What Java's `HttpClient` says of a connection it could not make.
fn connect_message(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::ConnectionRefused => "Connection refused (connect failed)".into(),
        _ if e.raw_os_error().is_none() => "null".into(),
        _ => e.to_string(),
    }
}

async fn fill(c: &mut Conn) -> Result<usize, String> {
    let mut b = [0u8; 16384];
    let n = c.io.read(&mut b).await.map_err(|e| e.to_string())?;
    c.buf.extend_from_slice(&b[..n]);
    Ok(n)
}

async fn read_line(c: &mut Conn) -> Result<String, String> {
    loop {
        if let Some(i) = find(&c.buf, b"\r\n") {
            let l = String::from_utf8_lossy(&c.buf[..i]).into_owned();
            c.buf.drain(..i + 2);
            return Ok(l);
        }
        if fill(c).await? == 0 {
            return Err("the connection closed mid-answer".into());
        }
    }
}

async fn read_exact(c: &mut Conn, n: usize, body: &mut Vec<u8>, max: usize) -> Result<(), String> {
    let mut left = n;
    while left > 0 {
        if c.buf.is_empty() && fill(c).await? == 0 {
            return Err("the connection closed mid-answer".into());
        }
        let take = std::cmp::min(left, c.buf.len());
        body.extend_from_slice(&c.buf[..take]);
        c.buf.drain(..take);
        left -= take;
        if body.len() > max {
            return Err(format!("the answer is larger than {} bytes", max));
        }
    }
    Ok(())
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

/// A GET's body handed to `body` a block at a time as it is read, on a connection of its own that is not kept, redirects
/// followed as `send` follows them; the status. Only a 200's body is read; `body`'s refusal ends the request with it.
/// The whole of it within `timeout`.
pub async fn stream(
    url: Url,
    timeout: Duration,
    body: &mut dyn FnMut(&[u8]) -> Result<(), String>,
) -> Result<u16, Error> {
    match tokio::time::timeout(timeout, stream_redirected(url, body)).await {
        Ok(r) => r,
        Err(_) => Err(Error::Other("request timed out".into())),
    }
}

async fn stream_redirected(mut url: Url, body: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<u16, Error> {
    for _ in 0..=5 {
        let mut c = connect(&url).await?;
        let head = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: fastrsc-cli/{}\r\nConnection: close\r\n\r\n",
            url.path,
            url.host_header(),
            crate::VERSION
        );
        let other = |e: std::io::Error| Error::Other(e.to_string());
        c.io.write_all(head.as_bytes()).await.map_err(other)?;
        c.io.flush().await.map_err(other)?;
        let (status, length, chunked, location) = stream_head(&mut c).await.map_err(Error::Other)?;
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if let Some(loc) = location {
                let next = url.resolve(&loc).map_err(Error::Other)?;
                if url.scheme == "https" && next.scheme == "http" {
                    return Ok(status);
                }
                url = next;
                continue;
            }
        }
        if status != 200 {
            return Ok(status);
        }
        stream_body(&mut c, length, chunked, body).await.map_err(Error::Other)?;
        return Ok(status);
    }
    Err(Error::Other("too many redirects".into()))
}

/// The answer's status, length, whether it is chunked, and its `Location`.
async fn stream_head(c: &mut Conn) -> Result<(u16, Option<u64>, bool, Option<String>), String> {
    let head_end = loop {
        if let Some(i) = find(&c.buf, b"\r\n\r\n") {
            break i;
        }
        if c.buf.len() > 64 * 1024 {
            return Err("the answer's head is too long".into());
        }
        if fill(c).await? == 0 {
            return Err("the connection closed before an answer".into());
        }
    };
    let head = String::from_utf8_lossy(&c.buf[..head_end]).into_owned();
    c.buf.drain(..head_end + 4);
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("not an HTTP answer: {}", status_line))?;
    let (mut length, mut chunked, mut location) = (None, false, None);
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        let v = v.trim();
        match k.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = v.parse().ok(),
            "transfer-encoding" => chunked = v.to_ascii_lowercase().contains("chunked"),
            "location" => location = Some(v.to_string()),
            _ => {}
        }
    }
    Ok((status, length, chunked, location))
}

async fn stream_body(
    c: &mut Conn,
    length: Option<u64>,
    chunked: bool,
    body: &mut dyn FnMut(&[u8]) -> Result<(), String>,
) -> Result<(), String> {
    if chunked {
        loop {
            let line = read_line(c).await?;
            let size = u64::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16)
                .map_err(|_| "a bad chunk".to_string())?;
            if size == 0 {
                while !read_line(c).await?.is_empty() {}
                return Ok(());
            }
            stream_exact(c, size, body).await?;
            read_line(c).await?;
        }
    }
    if let Some(n) = length {
        return stream_exact(c, n, body).await;
    }
    loop {
        if !c.buf.is_empty() {
            body(&c.buf)?;
            c.buf.clear();
        }
        if fill(c).await? == 0 {
            return Ok(());
        }
    }
}

async fn stream_exact(c: &mut Conn, n: u64, body: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
    let mut left = n;
    while left > 0 {
        if c.buf.is_empty() && fill(c).await? == 0 {
            return Err("the connection closed mid-answer".into());
        }
        let take = std::cmp::min(left, c.buf.len() as u64) as usize;
        body(&c.buf[..take])?;
        c.buf.drain(..take);
        left -= take as u64;
    }
    Ok(())
}
