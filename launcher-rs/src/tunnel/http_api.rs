//! The HTTP API on a realm's port (docs/launcher-tunnel.md §7, the launcher's `HttpApi`), one request a connection.

use super::directory::Directory;
use crate::characters::{self, Characters, WriteError};
use crate::json::{self, Map, Value};
use crate::jstr;

/// Where a request's bytes come from, one at a time: None at the end, Err for a read that failed or timed out.
pub trait Source {
    fn next(&mut self) -> impl std::future::Future<Output = Result<Option<u8>, ()>> + Send;
}

/// Bytes in hand, for a test.
pub struct Slice<'a>(pub &'a [u8], pub usize);

impl Source for Slice<'_> {
    async fn next(&mut self) -> Result<Option<u8>, ()> {
        if self.1 < self.0.len() {
            self.1 += 1;
            Ok(Some(self.0[self.1 - 1]))
        } else {
            Ok(None)
        }
    }
}

pub const MAX_HEAD: usize = 16 * 1024;
pub const MAX_BODY: usize = 4096;
pub const UPGRADE: &str = "fastrsc-game";

/// What the API reads and writes.
pub trait Backend {
    fn token_matches(&self, offered: &str) -> bool;
    fn directory(&self) -> std::sync::Arc<Directory>;
    fn characters(&self) -> &Characters;
}

pub struct Request {
    pub method: String,
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|h| h.0 == name).map(|h| h.1.as_str())
    }
}

/// An answer; `world` the world a `101` upgrade's login goes to.
pub struct Response {
    pub status: u16,
    pub json: String,
    pub world: Option<String>,
}

fn resp(status: u16, json: String) -> Response {
    Response { status, json, world: None }
}

pub enum ReadError {
    TooLarge(String),
    Io,
}

/// One request from `next`, a byte at a time (None at the end); None for one that is not an HTTP request.
pub async fn read<S: Source>(src: &mut S) -> Result<Option<Request>, ReadError> {
    let mut head: Vec<u8> = Vec::new();
    let mut state = 0;
    while state < 4 {
        let Some(c) = src.next().await.map_err(|_| ReadError::Io)? else { return Ok(None) };
        head.push(c);
        if head.len() > MAX_HEAD {
            return Err(ReadError::TooLarge(format!("the request's head is over {} bytes", MAX_HEAD)));
        }
        state = if c == b'\r' && (state == 0 || state == 2) {
            state + 1
        } else if c == b'\n' && (state == 1 || state == 3) {
            state + 1
        } else if c == b'\r' {
            1
        } else {
            0
        };
    }
    let text: String = head.iter().map(|b| *b as char).collect();
    let mut lines: Vec<&str> = text.split("\r\n").collect();
    while lines.len() > 1 && lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    let start: Vec<&str> = split_java(lines[0], ' ');
    if start.len() != 3 || !start[2].starts_with("HTTP/1.") {
        return Ok(None);
    }
    let mut headers: Vec<(String, String)> = Vec::new();
    for l in &lines[1..] {
        let Some(colon) = l.find(':') else { continue };
        if colon == 0 {
            continue;
        }
        let name = jstr::lower_root(jstr::strip(&l[..colon]));
        let value = jstr::strip(&l[colon + 1..]).to_string();
        if headers.iter().any(|h| h.0 == name) {
            return Ok(None);
        }
        headers.push((name, value));
    }
    let mut body = Vec::new();
    if headers.iter().any(|h| h.0 == "transfer-encoding") {
        return Ok(None);
    }
    if let Some((_, length)) = headers.iter().find(|h| h.0 == "content-length") {
        let Some(n) = parse_int(length) else { return Ok(None) };
        if n < 0 {
            return Ok(None);
        }
        if n as usize > MAX_BODY {
            return Err(ReadError::TooLarge(format!("the body is over {} bytes", MAX_BODY)));
        }
        for _ in 0..n {
            match src.next().await.map_err(|_| ReadError::Io)? {
                Some(b) => body.push(b),
                None => return Ok(None),
            }
        }
    }
    Ok(Some(Request { method: start[0].into(), target: start[1].into(), headers, body }))
}

/// `String.split(c)`: trailing empty strings removed.
fn split_java(s: &str, c: char) -> Vec<&str> {
    let mut v: Vec<&str> = s.split(c).collect();
    while v.len() > 1 && v.last().map(|x| x.is_empty()).unwrap_or(false) {
        v.pop();
    }
    if v.len() == 1 && v[0].is_empty() && s.is_empty() {
        return v;
    }
    v
}

/// `Integer.parseInt`.
fn parse_int(s: &str) -> Option<i64> {
    let t = s.strip_prefix('+').unwrap_or(s);
    if t.is_empty()
        || t == "-"
        || !t.trim_start_matches('-').bytes().all(|b| b.is_ascii_digit())
        || t.matches('-').count() > 1
    {
        return None;
    }
    if t.contains('-') && !t.starts_with('-') {
        return None;
    }
    let v: i64 = t.parse().ok()?;
    if v > i32::MAX as i64 || v < i32::MIN as i64 { None } else { Some(v) }
}

pub fn error(code: &str, message: &str) -> String {
    json::write(&Value::Map(Map::new().with("error", code).with("message", message)))
}

/// `(?i)(127\.0\.0\.1|\[::1]|localhost):[1-9][0-9]{0,4}`.
pub fn loopback_host(h: &str) -> bool {
    let lower = h.to_ascii_lowercase();
    let port = ["127.0.0.1:", "[::1]:", "localhost:"].iter().find_map(|p| lower.strip_prefix(p));
    match port {
        Some(p) => {
            let b = p.as_bytes();
            !b.is_empty() && b.len() <= 5 && (b'1'..=b'9').contains(&b[0]) && b.iter().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

/// The answer to `q` on `realm`'s port.
pub fn answer(backend: &dyn Backend, realm: &str, q: &Request) -> Response {
    if q.header("origin").is_some() {
        return resp(403, error("origin", "a request from a web page is refused"));
    }
    match q.header("host") {
        Some(h) if loopback_host(h) => {}
        _ => return resp(421, error("host", "Host must be 127.0.0.1, [::1] or localhost, with a port")),
    }
    if q.method == "OPTIONS" {
        return resp(405, error("method", "no preflight is answered"));
    }
    if !authorized(backend, q) {
        return resp(
            401,
            error("unauthorized", "the machine token is the key: Authorization: Bearer <token> or X-Api-Key: <token>"),
        );
    }
    if !q.body.is_empty() {
        let t = q.header("content-type").unwrap_or("");
        let t = jstr::lower_root(t).replace(' ', "");
        if t != "application/json" && t != "application/json;charset=utf-8" {
            return resp(415, error("content_type", "a body is application/json"));
        }
    }
    let mut path = q.target.clone();
    let mut character = None;
    if let Some(c) = path.strip_prefix("/worlds?character=") {
        let c = c.to_string();
        path = "/worlds".into();
        if c.is_empty() || c.contains('&') || c.contains('=') {
            return resp(400, error("bad_request", "/worlds takes one query, character=<name>"));
        }
        character = Some(c);
    }
    if path.contains('?') || path.contains('#') {
        return resp(404, error("not_found", "no such route"));
    }
    let r: Result<Response, Fail> = (|| {
        if path == "/play" {
            return Ok(if q.method == "POST" { play(backend, realm, q) } else { not_allowed() });
        }
        if path == "/worlds" {
            if q.method != "GET" {
                return Ok(not_allowed());
            }
            let c = match character {
                Some(c) => Some(url_decode(&c).map_err(Fail::Bad)?),
                None => None,
            };
            return worlds(backend, realm, c.as_deref());
        }
        if path == "/characters" {
            return if q.method == "GET" { characters_route(backend, realm) } else { Ok(not_allowed()) };
        }
        if let Some(rest) = path.strip_prefix("/characters/") {
            if let Some(raw) = rest.strip_suffix("/world") {
                if raw.is_empty() || raw.contains('/') {
                    return Ok(resp(404, error("not_found", "no such route")));
                }
                let name = url_decode(&raw.replace('+', "%2B")).map_err(Fail::Bad)?;
                return if q.method == "POST" { set_world(backend, realm, &name, &q.body) } else { Ok(not_allowed()) };
            }
        }
        Ok(resp(404, error("not_found", "no such route")))
    })();
    match r {
        Ok(r) => r,
        Err(Fail::Io(m)) => resp(500, error("io", &m)),
        Err(Fail::Bad(m)) => resp(400, error("bad_request", &m)),
    }
}

enum Fail {
    Io(String),
    Bad(String),
}

impl From<WriteError> for Fail {
    fn from(e: WriteError) -> Fail {
        match e {
            WriteError::Argument(m) => Fail::Bad(m),
            WriteError::Io(m) => Fail::Io(m),
        }
    }
}

fn authorized(backend: &dyn Backend, q: &Request) -> bool {
    if let Some(auth) = q.header("authorization") {
        if auth.len() >= 7 && auth.is_char_boundary(7) && auth[..7].eq_ignore_ascii_case("Bearer ") {
            return backend.token_matches(jstr::strip(&auth[7..]));
        }
    }
    match q.header("x-api-key") {
        Some(k) => backend.token_matches(jstr::strip(k)),
        None => false,
    }
}

/// `URLDecoder.decode(s, UTF_8)`; Err with its `IllegalArgumentException`'s message.
pub fn url_decode(s: &str) -> Result<String, String> {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut text = String::new();
    let mut i = 0;
    while i < n {
        let mut c = chars[i];
        match c {
            '+' => {
                text.push(' ');
                i += 1;
            }
            '%' => {
                let mut bytes = Vec::new();
                while i + 2 < n && c == '%' {
                    let digit = |c: char| -> Result<u8, String> {
                        match c.to_digit(16) {
                            Some(d) if c.is_ascii() => Ok(d as u8),
                            _ => Err(format!(
                                "URLDecoder: Illegal hex characters in escape (%) pattern - not a hexadecimal digit: \"{}\" = {}",
                                c, c as u32
                            )),
                        }
                    };
                    let v = digit(chars[i + 1])? << 4 | digit(chars[i + 2])?;
                    bytes.push(v);
                    i += 3;
                    if i < n {
                        c = chars[i];
                    }
                }
                if i < n && c == '%' {
                    return Err("URLDecoder: Incomplete trailing escape (%) pattern".into());
                }
                text.push_str(&String::from_utf8_lossy(&bytes));
            }
            _ => {
                text.push(c);
                i += 1;
            }
        }
    }
    Ok(text)
}

fn value(world: &str) -> Value {
    if characters::number(world) { Value::Long(world.parse().expect("a number")) } else { Value::Str(world.into()) }
}

fn worlds(backend: &dyn Backend, realm: &str, character: Option<&str>) -> Result<Response, Fail> {
    let d = backend.directory();
    let list: Vec<Value> = d
        .worlds(realm)
        .iter()
        .map(|w| {
            Value::Map(
                Map::new()
                    .with("world", w.world as i64)
                    .with("population", w.players as i64)
                    .with("full", w.full)
                    .with("live", w.live),
            )
        })
        .collect();
    let mut o = Map::new()
        .with("realm", realm)
        .with("default", d.default_world(realm).map(|w| Value::Long(w.world as i64)).unwrap_or(Value::Null))
        .with("worlds", Value::List(list));
    if let Some(c) = character {
        let name = d.character_in(&crate::prelogin::usernames::sanitize(c), realm);
        let current = match name {
            Some(n) => value(&backend.characters().world(&n, realm).map_err(Fail::Io)?),
            None => Value::Null,
        };
        o.put("current", current);
    }
    Ok(resp(200, json::write(&Value::Map(o))))
}

fn characters_route(backend: &dyn Backend, realm: &str) -> Result<Response, Fail> {
    let d = backend.directory();
    let mut list = Vec::new();
    for name in d.character_names(Some(realm)) {
        let mut all = Map::new();
        for r in d.realm_keys() {
            let v = if d.character_in(&name, &r).is_none() {
                None
            } else {
                backend.characters().read(&name, &r).map_err(Fail::Io)?
            };
            if let Some(v) = v {
                all.put(&jstr::lower_root(&r), value(&v));
            }
        }
        let o = Map::new()
            .with("name", name.as_str())
            .with("world", value(&backend.characters().world(&name, realm).map_err(Fail::Io)?))
            .with("worlds", Value::Map(all))
            .with("online", d.online(&name, realm).map(|o| Value::Long(o as i64)).unwrap_or(Value::Null));
        list.push(Value::Map(o));
    }
    Ok(resp(200, json::write(&Value::Map(Map::new().with("realm", realm).with("characters", Value::List(list))))))
}

fn play(backend: &dyn Backend, realm: &str, q: &Request) -> Response {
    let upgrade = q.header("upgrade").unwrap_or("");
    let connection =
        q.header("connection").unwrap_or("").split(',').any(|t| jstr::strip(t).eq_ignore_ascii_case("upgrade"));
    if !connection || !upgrade.eq_ignore_ascii_case(UPGRADE) {
        return resp(
            426,
            error("upgrade", &format!("POST /play upgrades the connection: Connection: Upgrade, Upgrade: {}", UPGRADE)),
        );
    }
    let w = body_world(&q.body);
    if matches!(&w, Some(Value::Str(s)) if s == characters::DEFAULT) {
        return Response { status: 101, json: String::new(), world: Some(characters::DEFAULT.into()) };
    }
    let Some(Value::Long(n)) = w else {
        return resp(400, error("bad_request", "the body is {\"world\": <number> or \"default\"}"));
    };
    let d = backend.directory();
    match d.world(realm, n as i32) {
        None => resp(404, error("unknown_world", &format!("world {} is not one of {}'s", n, realm))),
        Some(world) if world.full => resp(409, error("full", &format!("world {} is full", n))),
        Some(_) => Response { status: 101, json: String::new(), world: Some(n.to_string()) },
    }
}

fn body_world(body: &[u8]) -> Option<Value> {
    json::object(&String::from_utf8_lossy(body)).ok()?.get("world").cloned()
}

fn set_world(backend: &dyn Backend, realm: &str, name: &str, body: &[u8]) -> Result<Response, Fail> {
    let d = backend.directory();
    let Some(character) = d.character_in(name, realm) else {
        return Ok(resp(404, error("not_found", &format!("no character of yours in {} is called {}", realm, name))));
    };
    let Ok(o) = json::object(&String::from_utf8_lossy(body)) else {
        return Ok(resp(400, error("bad_request", "the body is {\"world\": <number> or \"default\"}")));
    };
    let world = match o.get("world") {
        Some(Value::Str(s)) if s == characters::DEFAULT => characters::DEFAULT.to_string(),
        Some(Value::Long(n)) if d.world(realm, *n as i32).is_some() => n.to_string(),
        _ => {
            return Ok(resp(
                400,
                error("bad_request", &format!("the world is \"default\" or one of {}'s worlds", realm)),
            ));
        }
    };
    backend.characters().write(&character, realm, &world)?;
    Ok(resp(200, json::write(&Value::Map(Map::new().with("name", character.as_str()).with("world", value(&world))))))
}

fn not_allowed() -> Response {
    resp(405, error("method", "not a method of this route"))
}

/// The answer's bytes on the wire.
pub fn bytes(r: &Response) -> Vec<u8> {
    if r.status == 101 {
        return format!("HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: {}\r\n\r\n", UPGRADE)
            .into_bytes();
    }
    let body = format!("{}\n", r.json).into_bytes();
    let mut out = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        r.status,
        reason(r.status),
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(&body);
    out
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        409 => "Conflict",
        421 => "Misdirected Request",
        426 => "Upgrade Required",
        _ => "Error",
    }
}

/// One request read and answered: the answer, after which the connection closes unless it is a `101`.
pub async fn serve<S: Source>(backend: &(dyn Backend + Sync), realm: &str, src: &mut S) -> Result<Response, ()> {
    match read(src).await {
        Ok(Some(q)) => Ok(answer(backend, realm, &q)),
        Ok(None) => Ok(resp(400, error("bad_request", "not an HTTP request"))),
        Err(ReadError::TooLarge(m)) => Ok(resp(413, error("too_large", &m))),
        Err(ReadError::Io) => Err(()),
    }
}
