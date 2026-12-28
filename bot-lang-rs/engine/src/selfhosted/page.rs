//! The engine's port (docs/self-hosted-bots.md §5.1): its control API (`control`) and the local page, one build of the
//! website's frontend (`PAGE=local`) from the engine's install, with what the page reads: its source (`local`), the
//! scripts folder (`folder`) and the bots' watch on a WebSocket (`hub`). Nothing comes from another origin.
//!
//! Every request's `Host` is a loopback name with a port (421 else), against DNS rebinding, and its `Origin`, if it has
//! one, the page's own (403 else). The page's files are served with nothing more: a browser's navigation and its loads of
//! a page's scripts carry no secret, and the files are the install's, the same for everyone. Every call (the control
//! API's routes and all of `/api/`) carries the port's secret, as `Authorization: Bearer <secret>`; a WebSocket, which a
//! page cannot give a header, offers it as a subprotocol beside `fastrsc`, which the answer names. The launcher opens
//! the page at `http://127.0.0.1:<port>/#<secret>`, and the page keeps the secret for the tab. No CORS header is ever
//! sent, and a preflight is refused.
//!
//! - `GET /api/live`, a WebSocket: the events `hosted`, `bot` and `botStatus` (`hub`), each `{"event", "data"}`; the page
//!   sends `{"watch": <name>}` for one bot's `bot` events, sent it whole first, and `{"vars": true}` for its variables.

use super::control;
use super::driver::Engine;
use super::folder::{Answer, ScriptsFolder};
use super::hub::News;
use super::local::{self, Me};
use fastrsc_cli::tunnel::http_api::{self, Request};
use futures_util::{SinkExt, StreamExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::Role;

/// The most a request's head holds.
pub const MAX_HEAD: usize = 16 * 1024;
/// The most a request's body holds: a script file, and its JSON's quoting.
pub const MAX_BODY: usize = super::folder::MAX_BYTES + 64 * 1024;
/// The subprotocol the page's WebSocket speaks.
pub const PROTOCOL: &str = "fastrsc";
/// The routes of the control API (`control`), whatever their method.
pub const CONTROL: [&str; 5] = ["/bots", "/bots/run", "/bots/stop", "/scripts/copy", "/engine/stop"];

/// What the port serves.
pub struct Page {
    pub engine: Arc<Engine>,
    pub secret: String,
    /// The port it listens on: the page's own origin's.
    pub port: u16,
    /// The page's files: the install's `page/`, None where it has none.
    pub dir: Option<PathBuf>,
    pub folder: Arc<ScriptsFolder>,
    pub me: Me,
}

/// An answer.
#[derive(Debug)]
pub struct Out {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Out {
    pub fn json(status: u16, json: String) -> Out {
        Out { status, headers: vec![("content-type".into(), "application/json".into())], body: json.into_bytes() }
    }

    fn error(status: u16, code: &str, message: &str) -> Out {
        Out::json(status, http_api::error(code, message))
    }
}

impl From<Answer> for Out {
    fn from(a: Answer) -> Out {
        Out { status: a.status, headers: a.headers, body: a.body }
    }
}

/// The page's files are what `q` asks for, which need no secret: a GET or HEAD of no call's route.
pub fn is_static(q: &Request) -> bool {
    let path = path_of(&q.target);
    (q.method == "GET" || q.method == "HEAD")
        && !path.starts_with("/api/")
        && path != "/api"
        && !CONTROL.contains(&path)
}

fn path_of(target: &str) -> &str {
    target.split(['?', '#']).next().unwrap_or("")
}

fn header<'a>(q: &'a Request, name: &str) -> Option<&'a str> {
    q.headers.iter().find(|h| h.0 == name).map(|h| h.1.as_str())
}

/// Whether `origin` is the page's own, on `port`.
pub fn own_origin(origin: &str, port: u16) -> bool {
    ["127.0.0.1", "localhost", "[::1]"].iter().any(|h| origin.eq_ignore_ascii_case(&format!("http://{h}:{port}")))
}

/// Whether `q` offers the secret: as a bearer, or, opening a WebSocket, as one of its subprotocols.
fn offers(q: &Request, secret: &str) -> bool {
    let bearer = header(q, "authorization").and_then(|a| a.strip_prefix("Bearer ")).unwrap_or("");
    if fastrsc_cli::token::equal(Some(bearer), Some(secret)) {
        return true;
    }
    header(q, "sec-websocket-protocol")
        .is_some_and(|p| p.split(',').any(|o| fastrsc_cli::token::equal(Some(o.trim()), Some(secret))))
}

/// Whether `q` may be answered on port `port` of secret `secret`, else the refusal.
pub fn access(q: &Request, secret: &str, port: u16) -> Result<(), Out> {
    if !header(q, "host").is_some_and(http_api::loopback_host) {
        return Err(Out::error(421, "host", "Host must be 127.0.0.1, [::1] or localhost, with a port"));
    }
    if header(q, "origin").is_some_and(|o| !own_origin(o, port)) {
        return Err(Out::error(403, "origin", "a request from another web page is refused"));
    }
    if q.method == "OPTIONS" {
        return Err(Out::error(405, "method", "no preflight is answered"));
    }
    if is_static(q) || offers(q, secret) {
        return Ok(());
    }
    Err(Out::error(401, "token", "the port's secret is wanted"))
}

/// The port's requests answered, each connection on a task of its own, until the listener fails; the scripts folder
/// followed for the page's lab meanwhile.
pub async fn serve(listener: TcpListener, page: Arc<Page>) {
    let follow = page.folder.clone();
    tokio::spawn(async move { follow.follow().await });
    while let Ok((s, _)) = listener.accept().await {
        let page = page.clone();
        tokio::spawn(async move { connection(s, &page).await });
    }
}

enum Read {
    Request(Request),
    Refused(Out),
    Gone,
}

async fn read(r: &mut BufReader<&mut TcpStream>) -> Read {
    let mut head = Vec::new();
    loop {
        let n = match r.read_until(b'\n', &mut head).await {
            Ok(n) => n,
            Err(_) => return Read::Gone,
        };
        if n == 0 {
            return Read::Gone;
        }
        if head.len() > MAX_HEAD {
            return Read::Refused(Out::error(413, "too_large", "the request's head is too large"));
        }
        if head.ends_with(b"\r\n\r\n") || head == b"\r\n" {
            break;
        }
    }
    let text = String::from_utf8_lossy(&head).into_owned();
    let mut lines = text.split("\r\n");
    let start: Vec<&str> = lines.next().unwrap_or("").split(' ').collect();
    let [method, target, version] = start[..] else {
        return Read::Refused(Out::error(400, "bad_request", "not an HTTP request"));
    };
    if !version.starts_with("HTTP/1.") {
        return Read::Refused(Out::error(400, "bad_request", "not an HTTP request"));
    }
    let mut headers: Vec<(String, String)> = Vec::new();
    for l in lines.filter(|l| !l.is_empty()) {
        let Some((k, v)) = l.split_once(':') else { continue };
        let k = k.trim().to_ascii_lowercase();
        if headers.iter().any(|h| h.0 == k) {
            return Read::Refused(Out::error(400, "bad_request", "a header twice"));
        }
        headers.push((k, v.trim().to_owned()));
    }
    if headers.iter().any(|h| h.0 == "transfer-encoding") {
        return Read::Refused(Out::error(400, "bad_request", "a body of a known length is wanted"));
    }
    let length = match headers.iter().find(|h| h.0 == "content-length").map(|h| h.1.parse::<usize>()) {
        None => 0,
        Some(Ok(n)) if n <= MAX_BODY => n,
        Some(Ok(_)) => return Read::Refused(Out::error(413, "too_large", "the body is too large")),
        Some(Err(_)) => return Read::Refused(Out::error(400, "bad_request", "a bad Content-Length")),
    };
    let mut body = vec![0; length];
    if r.read_exact(&mut body).await.is_err() {
        return Read::Gone;
    }
    Read::Request(Request { method: method.into(), target: target.into(), headers, body })
}

async fn write(s: &mut TcpStream, out: Out, head_only: bool) {
    let mut h = format!("HTTP/1.1 {} {}\r\n", out.status, reason(out.status));
    for (k, v) in &out.headers {
        h.push_str(&format!("{k}: {v}\r\n"));
    }
    h.push_str(&format!(
        "content-length: {}\r\nx-content-type-options: nosniff\r\nconnection: close\r\n\r\n",
        out.body.len()
    ));
    let mut bytes = h.into_bytes();
    if !head_only {
        bytes.extend_from_slice(&out.body);
    }
    let _ = s.write_all(&bytes).await;
    let _ = s.flush().await;
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        412 => "Precondition Failed",
        413 => "Content Too Large",
        421 => "Misdirected Request",
        428 => "Precondition Required",
        _ => "",
    }
}

async fn connection(mut s: TcpStream, page: &Page) {
    let q = {
        let mut r = BufReader::new(&mut s);
        match read(&mut r).await {
            Read::Request(q) => q,
            Read::Refused(out) => return write(&mut s, out, false).await,
            Read::Gone => return,
        }
    };
    if let Err(out) = access(&q, &page.secret, page.port) {
        return write(&mut s, out, false).await;
    }
    let path = path_of(&q.target).to_owned();
    if path == "/api/live" {
        return live(s, page, &q).await;
    }
    if path == "/api/folder/events" && q.method == "GET" {
        return events(s, page).await;
    }
    let out = answer(page, &q, &path);
    write(&mut s, out, q.method == "HEAD").await;
}

/// The answer to `q`, let in, on `path`.
pub fn answer(page: &Page, q: &Request, path: &str) -> Out {
    if CONTROL.contains(&path) {
        let r = control::route(&page.engine, q);
        return Out::json(r.status, r.json);
    }
    if let Some(route) = path.strip_prefix("/api/folder/") {
        let Some(route) = local::decode(route) else { return Out::error(400, "bad_request", "a bad path") };
        return match page.folder.answer(&q.method, &route, &q.headers, &q.body) {
            Some(a) => a.into(),
            None => Out::error(405, "method", "GET"),
        };
    }
    if path == "/api/me/scripts/file" && q.method == "GET" {
        let (status, json) = local::script_text(&page.folder, q.target.split_once('?').map_or("", |t| t.1));
        return Out::json(status, json);
    }
    if path == "/api" || path.starts_with("/api/") {
        return match local::answer(&page.engine, &page.folder, &page.me, &q.method, path, &q.body) {
            Some((status, json)) => Out::json(status, json),
            None => Out::error(404, "not_found", "no such route"),
        };
    }
    match &page.dir {
        Some(dir) => file(dir, path),
        None => Out::error(404, "no_page", "this engine was installed without its page"),
    }
}

/// The page's file at `path` under `dir`: a path with no extension that is no file is the page, which routes itself.
fn file(dir: &Path, path: &str) -> Out {
    let Some(path) = local::decode(path) else { return Out::error(400, "bad_request", "a bad path") };
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if segments.iter().any(|s| *s == ".." || *s == "." || s.contains('\\') || s.contains(':')) {
        return Out::error(404, "not_found", "no such file");
    }
    let at = segments.iter().fold(dir.to_path_buf(), |p, s| p.join(s));
    let ext = segments.last().and_then(|l| l.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase());
    let (at, ext) = match (std::fs::metadata(&at).is_ok_and(|m| m.is_file()), ext) {
        (true, ext) => (at, ext),
        (false, None) => (dir.join("index.html"), Some("html".into())),
        (false, Some(_)) => return Out::error(404, "not_found", "no such file"),
    };
    let Ok(body) = std::fs::read(&at) else { return Out::error(404, "not_found", "no such file") };
    let kind = match ext.as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    };
    let cache = if ext.as_deref() == Some("html") { "no-cache" } else { "max-age=3600" };
    Out {
        status: 200,
        headers: vec![("content-type".into(), kind.into()), ("cache-control".into(), cache.into())],
        body,
    }
}

/// The scripts folder's changes as server-sent events: `open` at once, then `changed` at each.
async fn events(mut s: TcpStream, page: &Page) {
    let mut changes = page.folder.changes();
    let head =
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-store\r\nconnection: close\r\n\r\n";
    if s.write_all(head.as_bytes()).await.is_err() || s.write_all(b"event: open\ndata:\n\n").await.is_err() {
        return;
    }
    let mut gone = [0u8; 1];
    loop {
        tokio::select! {
            c = changes.changed() => {
                if c.is_err() || s.write_all(b"event: changed\ndata:\n\n").await.is_err() {
                    return;
                }
            }
            _ = s.read(&mut gone) => return,
        }
    }
}

/// The bots' watch on a WebSocket (`hub`).
async fn live(mut s: TcpStream, page: &Page, q: &Request) {
    let upgrade = header(q, "upgrade").is_some_and(|u| u.eq_ignore_ascii_case("websocket"));
    let key = header(q, "sec-websocket-key");
    let ours = header(q, "sec-websocket-protocol").is_some_and(|p| p.split(',').any(|o| o.trim() == PROTOCOL));
    let (Some(key), true, true) = (key, upgrade, ours) else {
        return write(&mut s, Out::error(426, "upgrade", "a WebSocket of the fastrsc subprotocol"), false).await;
    };
    let accept = tokio_tungstenite::tungstenite::handshake::derive_accept_key(key.as_bytes());
    let head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: \
         {accept}\r\nsec-websocket-protocol: {PROTOCOL}\r\n\r\n"
    );
    if s.write_all(head.as_bytes()).await.is_err() {
        return;
    }
    let ws = WebSocketStream::from_raw_socket(s, Role::Server, None).await;
    let (mut tx, mut rx) = ws.split();
    let mut news = page.engine.hub().subscribe();
    let event = |e: &str, data: &str| Message::text(format!("{{\"event\":\"{e}\",\"data\":{data}}}"));
    let hosted = || event("hosted", &local::hosted(&page.engine).to_string());
    let mut watched: Option<String> = None;
    let mut first = vec![hosted()];
    first.extend(page.engine.hub().statuses().iter().map(|s| event("botStatus", s)));
    for m in first {
        if tx.send(m).await.is_err() {
            return;
        }
    }
    loop {
        let out: Vec<Message> = tokio::select! {
            n = news.recv() => match n {
                Ok(News::Hosted) => vec![hosted()],
                Ok(News::Bot { name, event: e, json }) => {
                    if e == "bot" && watched.as_deref() != Some(name.as_str()) {
                        continue;
                    }
                    vec![event(e, &json)]
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    let mut all = vec![hosted()];
                    all.extend(page.engine.hub().statuses().iter().map(|s| event("botStatus", s)));
                    all.extend(watched.as_deref().and_then(|w| page.engine.hub().whole(w)).map(|w| event("bot", &w)));
                    all
                }
                Err(_) => return,
            },
            m = rx.next() => match m {
                Some(Ok(Message::Text(t))) => {
                    let v: serde_json::Value = serde_json::from_str(&t).unwrap_or_default();
                    if let Some(name) = v["watch"].as_str() {
                        watched = Some(name.to_ascii_lowercase());
                        page.engine.hub().whole(name).map(|w| vec![event("bot", &w)]).unwrap_or_default()
                    } else {
                        if v["vars"] == serde_json::Value::Bool(true)
                            && let Some(w) = &watched
                        {
                            page.engine.ask_vars(w);
                        }
                        continue;
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                Some(Ok(_)) => continue,
            },
        };
        for m in out {
            if tx.send(m).await.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef";
    const PORT: u16 = 41000;

    fn request(method: &str, target: &str, headers: &[(&str, &str)]) -> Request {
        Request {
            method: method.into(),
            target: target.into(),
            headers: headers.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
            body: Vec::new(),
        }
    }

    fn status(q: &Request) -> u16 {
        access(q, SECRET, PORT).err().map_or(200, |o| o.status)
    }

    const HOST: (&str, &str) = ("host", "127.0.0.1:41000");
    const BEARER: (&str, &str) = ("authorization", "Bearer 0123456789abcdef");
    const OWN: (&str, &str) = ("origin", "http://127.0.0.1:41000");

    #[test]
    fn a_call_with_the_secret_from_the_pages_own_origin_or_none_is_let_in() {
        assert_eq!(status(&request("GET", "/api/me/hosted", &[HOST, BEARER])), 200);
        assert_eq!(status(&request("GET", "/api/me/hosted", &[HOST, BEARER, OWN])), 200);
        assert_eq!(status(&request("POST", "/bots/run", &[HOST, BEARER, OWN])), 200);
        assert_eq!(status(&request("GET", "/bots", &[("host", "localhost:41000"), BEARER])), 200);
        assert_eq!(status(&request("GET", "/bots", &[HOST, BEARER, ("origin", "http://localhost:41000")])), 200);
        let ws = [HOST, OWN, ("upgrade", "websocket"), ("sec-websocket-protocol", "fastrsc, 0123456789abcdef")];
        assert_eq!(status(&request("GET", "/api/live", &ws)), 200);
    }

    #[test]
    fn a_wrong_secret_is_refused() {
        for q in [
            request("GET", "/api/me/hosted", &[HOST]),
            request("GET", "/api/me/hosted", &[HOST, ("authorization", "Bearer 0123456789abcdee")]),
            request("GET", "/api/me/hosted", &[HOST, ("authorization", "0123456789abcdef")]),
            request("POST", "/bots/run", &[HOST, ("authorization", "Bearer ")]),
            request("GET", "/bots", &[HOST, OWN]),
            request("PUT", "/api/folder/files/a.ts", &[HOST, OWN]),
            request("GET", "/api/live", &[HOST, OWN, ("sec-websocket-protocol", "fastrsc, nope")]),
            request("GET", "/api/live", &[HOST, OWN, ("sec-websocket-protocol", "fastrsc")]),
        ] {
            assert_eq!(status(&q), 401, "{} {}", q.method, q.target);
        }
    }

    #[test]
    fn a_foreign_origin_is_refused() {
        for origin in ["http://evil.example", "http://127.0.0.1:41001", "https://127.0.0.1:41000", "null"] {
            let o = ("origin", origin);
            assert_eq!(status(&request("GET", "/api/me/hosted", &[HOST, BEARER, o])), 403, "{origin}");
            assert_eq!(status(&request("POST", "/bots/run", &[HOST, BEARER, o])), 403, "{origin}");
            assert_eq!(status(&request("GET", "/", &[HOST, o])), 403, "{origin}: the page itself");
        }
    }

    #[test]
    fn a_host_not_of_loopback_is_refused() {
        for host in ["evil.example:41000", "127.0.0.1", "192.168.1.2:41000", "127.0.0.1.evil.example:41000"] {
            let h = ("host", host);
            assert_eq!(status(&request("GET", "/api/me/hosted", &[h, BEARER])), 421, "{host}");
            assert_eq!(status(&request("GET", "/", &[h])), 421, "{host}: the page itself");
        }
        assert_eq!(status(&request("GET", "/api/me/hosted", &[BEARER])), 421, "no Host");
    }

    #[test]
    fn the_pages_files_need_no_secret_and_every_call_does() {
        assert_eq!(status(&request("GET", "/", &[HOST])), 200);
        assert_eq!(status(&request("GET", "/bots/kimchi/Wren", &[HOST])), 200);
        assert_eq!(status(&request("GET", "/assets/index-1.js", &[HOST, OWN])), 200);
        assert_eq!(status(&request("POST", "/", &[HOST])), 401);
        assert_eq!(status(&request("GET", "/api/folder/files", &[HOST])), 401);
        assert_eq!(status(&request("GET", "/bots", &[HOST])), 401);
        assert_eq!(status(&request("GET", "/bots/run", &[HOST])), 401);
        assert_eq!(status(&request("OPTIONS", "/api/me/hosted", &[HOST, OWN])), 405);
    }

    #[test]
    fn a_file_outside_the_page_is_none_and_a_route_is_the_page() {
        let dir = std::env::temp_dir().join(format!("fastrsc-page-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("page/assets")).unwrap();
        std::fs::write(dir.join("page/index.html"), "<p>page</p>").unwrap();
        std::fs::write(dir.join("page/assets/app.js"), "1;").unwrap();
        std::fs::write(dir.join("secret.ts"), "").unwrap();
        let page = dir.join("page");
        assert_eq!(file(&page, "/").body, b"<p>page</p>");
        assert_eq!(file(&page, "/bots/kimchi/Wren").body, b"<p>page</p>");
        let js = file(&page, "/assets/app.js");
        assert_eq!((js.body.as_slice(), js.headers[0].1.as_str()), (&b"1;"[..], "text/javascript; charset=utf-8"));
        assert_eq!(file(&page, "/assets/..%2F..%2Fsecret.ts").status, 404);
        assert_eq!(file(&page, "/../secret.ts").status, 404);
        assert_eq!(file(&page, "/assets/missing.js").status, 404);
        std::fs::create_dir_all(dir.join("page/kimchi/items")).unwrap();
        std::fs::write(dir.join("page/kimchi/items/defs-full"), "{}").unwrap();
        let defs = file(&page, "/kimchi/items/defs-full");
        assert_eq!((defs.body.as_slice(), defs.headers[0].1.as_str()), (&b"{}"[..], "application/octet-stream"));
        assert_eq!(file(&page, "/kimchi/items").body, b"<p>page</p>", "a folder: the page");
        assert_eq!(file(&page, "/kimchi/items/defs").body, b"<p>page</p>", "no file: the page");
        let _ = std::fs::remove_dir_all(dir);
    }
}
