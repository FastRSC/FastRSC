//! What the map's translated tests share: `FakeSessions` ([`fake_sessions`]), `TestLinks` ([`links`]), the game
//! process they read the worlds of ([`game`]),
//! `MapRealmsTest.bake` ([`bake`]), a map service started as `MapService.start` starts one ([`start`]), JUnit's
//! `@TempDir` ([`TempDir`]), and requests as Java's `HttpClient` and a raw socket send them ([`send`], [`raw`]).
#![allow(dead_code)]

pub mod fake_sessions;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use fastrsc_backbone::deployment::MapTokenKey;
use fastrsc_java::properties::Properties;
use fastrsc_map::json::Node;
use fastrsc_map_bake::baked_tree::{self, BakedTree, Info};
use fastrsc_map_bake::world_bake;
use fastrsc_web::http::date::now_ms;
use fastrsc_web::http::{Body, Entity, Reply, Server, Site};
use fastrsc_web::map::game_site::GameSite;
use fastrsc_web::map::map_service::{Extensions, Links, MapService, RealmData};
use fastrsc_web::map::map_settings::MapSettings;
use fastrsc_web::map::map_tokens::MapTokens;
use fastrsc_web::map::staff_logins::StaffLogins;

/// A folder of the test's own, deleted when it is dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> TempDir {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "{name}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the test's folder");
        TempDir(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

/// A test class's `static @TempDir`: a folder of the test binary's own, emptied, which outlives its tests.
pub fn class_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the class's folder");
    dir
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The jar's resources (`fastrsc/web/…`), as the test classpath holds them.
pub fn classpath() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/main/resources"))
}

pub fn properties(entries: &[(&str, &str)]) -> Properties {
    let mut p = Properties::new();
    for (k, v) in entries {
        p.put(k.to_string(), v.to_string());
    }
    p
}

/// `TestLinks.KEY`.
pub fn key() -> MapTokenKey {
    MapTokenKey { id: 1, secret: vec![0; 32], created_ms: 0 }
}

/// `System.nanoTime`'s stand-in.
pub fn nano_time() -> i64 {
    static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);
    ORIGIN.elapsed().as_nanos() as i64
}

/// A game process's world list: each world of `worlds` by number and realm, its link `<origin>/ws/<name>` where
/// `names` names its endpoint, a browser world where `browser`; none of them live.
pub fn listing(worlds: &[(i32, &str)], origin: &str, names: &HashMap<i32, String>, browser: bool) -> String {
    let mut out = Vec::new();
    for (n, realm) in worlds {
        let link = names.get(n).map(|name| format!("{origin}/ws/{name}"));
        out.push(format!(
            "{{\"world\":{n},\"realm\":\"{realm}\",\"name\":\"{n}\",\"live\":false,\"players\":null,\"full\":false,\
             \"tickMs\":null,\"tick\":null,\"link\":{},\"browser\":{},\"pending\":false}}",
            link.as_ref().map_or("null".to_string(), |l| format!("\"{l}\"")),
            browser && link.is_some()
        ));
    }
    format!("[{}]", out.join(","))
}

/// A game process answering `/api/worlds` with `worlds` and `/api/realms/players` with `{}`, served for good; its
/// origin.
pub fn game(worlds: String) -> String {
    let mut site = Site::new();
    site.route(&["GET"], &["/api/worlds"], move |_, _| {
        Ok(Reply::Entity(Entity::new(200).body(Body::Json(worlds.clone()))))
    })
    .expect("the world list");
    site.route(&["GET"], &["/api/realms/players"], |_, _| {
        Ok(Reply::Entity(Entity::new(200).body(Body::Json("{}".into()))))
    })
    .expect("the realms' cards");
    let server = Server::bind("127.0.0.1:0", site).expect("bound");
    let port = server.local_addr().expect("an address").port();
    std::thread::spawn(move || server.run());
    format!("http://127.0.0.1:{port}")
}

/// `TestLinks.of`: the game process at `game`, and tokens signed by [`key`].
pub fn links(game: &str, realms: &[&str]) -> Links {
    let tokens = Arc::new(MapTokens::new(Box::new(|| Ok(key())), Box::new(now_ms)));
    let t = tokens.clone();
    Links {
        game: Arc::new(GameSite::new(
            game.to_string(),
            game.to_string(),
            realms.iter().map(|r| r.to_string()).collect(),
            Box::new(move |realm| t.site(realm).ok()),
            Box::new(nano_time),
        )),
        tokens,
    }
}

/// `TestLinks.none`: no game process to read.
pub fn no_links() -> Links {
    links("http://127.0.0.1:9", &[])
}

/// A map service, closed when it is dropped.
pub struct Service(pub MapService);

impl Drop for Service {
    fn drop(&mut self) {
        self.0.close();
    }
}

impl Service {
    pub fn port(&self) -> u16 {
        self.0.port()
    }
}

/// `MapService.start(settings, realms, logins, links, extensions)`: each realm's bake opened, the map's classpath the
/// test's.
pub fn start(
    settings: MapSettings,
    logins: Arc<dyn StaffLogins>,
    links: Links,
    extensions: Extensions,
) -> Result<Service, String> {
    let mut realms = Vec::new();
    for r in &settings.realms {
        realms.push(RealmData { realm: r.clone(), tree: Arc::new(BakedTree::open(&r.bake_dir)?) });
    }
    MapService::start(
        settings,
        realms,
        logins,
        links,
        extensions,
        classpath(),
        Arc::new(now_ms),
        Arc::new(|_| Arc::new(|_, _| {})),
    )
    .map(Service)
}

/// `MapRealmsTest.bake`: a stand-in bake of `key` into `bake_dir`, each file a bake holds, its contents its path and
/// the key, and a gzipped copy of `api/items/defs`; with `more`, each `(path, contents)` among its files.
pub fn bake(bake_dir: &Path, key: &str, has3d: bool, more: &[(&str, String)]) -> Info {
    let files = bake_dir.join("staging");
    let write = |path: &str, bytes: &[u8]| {
        let out = files.join(path);
        std::fs::create_dir_all(out.parent().expect("a folder")).expect("the file's folder");
        std::fs::write(out, bytes).expect("a bake's file");
    };
    for f in baked_tree::required(has3d) {
        write(&f, format!("{f} of {key}").as_bytes());
    }
    if has3d {
        write("api/world3d/bundle/f0_0.bin", &[0x1f, 0x8b]);
    }
    write("api/items/defs.gz", &world_bake::gzip(format!("api/items/defs of {key}").as_bytes()));
    for (path, contents) in more {
        write(path, contents.as_bytes());
    }
    let hash = baked_tree::hash(&files).expect("the bake's hash");
    std::fs::rename(&files, bake_dir.join(&hash)).expect("the bake's folder");
    let info = Info {
        format: baked_tree::FORMAT.into(),
        hash,
        key: key.into(),
        world: key.into(),
        conf: None,
        inputs: "inputs".into(),
        has3d,
        baked: "2026-01-01T00:00:00Z".into(),
    };
    write_info(bake_dir, &info);
    info
}

pub fn write_info(bake_dir: &Path, info: &Info) {
    std::fs::write(bake_dir.join(baked_tree::INFO), info.to_pretty_json()).expect("bake.json");
}

/// Jackson's `JsonNode.equals`: an object's properties in any order.
pub fn same_json(a: &Node, b: &Node) -> bool {
    match (a, b) {
        (Node::Object(x), Node::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.iter().any(|(l, w)| k == l && same_json(v, w)))
        }
        (Node::Array(x), Node::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_json(v, w)),
        _ => a == b,
    }
}

/// An answer, its body as sent less its transfer coding.
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    /// The first value of `name`'s, if any.
    pub fn header(&self, name: &str) -> Option<String> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone())
    }

    pub fn all(&self, name: &str) -> Vec<String> {
        self.headers.iter().filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone()).collect()
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// `method path` with `json` as its body and `headers`, as Java's `HttpClient` sends it.
pub fn send(port: u16, method: &str, path: &str, json: Option<&str>, headers: &[(&str, &str)]) -> Answer {
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
    for (n, v) in headers {
        req.push_str(&format!("{n}: {v}\r\n"));
    }
    if let Some(j) = json {
        req.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", j.len()));
    } else if method != "GET" && method != "HEAD" {
        req.push_str("Content-Length: 0\r\n");
    }
    req.push_str("\r\n");
    req.push_str(json.unwrap_or(""));
    let all = exchange(port, req.as_bytes());
    let split = find(&all, b"\r\n\r\n").expect("a head");
    let head = String::from_utf8_lossy(&all[..split]).into_owned();
    let mut lines = head.split("\r\n");
    let status = lines.next().and_then(|l| l.split(' ').nth(1)).and_then(|c| c.parse().ok()).expect("a status");
    let headers: Vec<(String, String)> =
        lines.filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim().to_string(), v.trim().to_string())).collect();
    let rest = &all[split + 4..];
    let chunked =
        headers.iter().any(|(n, v)| n.eq_ignore_ascii_case("Transfer-Encoding") && v.eq_ignore_ascii_case("chunked"));
    let body = if method == "HEAD" {
        Vec::new()
    } else if chunked {
        dechunk(rest)
    } else {
        rest.to_vec()
    };
    Answer { status, headers, body }
}

pub fn get(port: u16, path: &str, headers: &[(&str, &str)]) -> Answer {
    send(port, "GET", path, None, headers)
}

/// `StaffFloorPathsTest.send`: `method target` sent as written, with `headers` (whole lines), on a socket of its
/// own; the status, the head and the body as they came, as ISO-8859-1.
pub fn raw(port: u16, method: &str, target: &str, headers: &[&str]) -> (u16, String, String) {
    let mut req = format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n");
    for h in headers {
        req.push_str(h);
        req.push_str("\r\n");
    }
    req.push_str("Connection: close\r\n\r\n");
    let all = exchange(port, req.as_bytes());
    let text: String = all.iter().map(|&b| char::from(b)).collect();
    let (head, body) = match text.find("\r\n\r\n") {
        Some(i) => (text[..i].to_string(), text[i + 4..].to_string()),
        None => (text.clone(), String::new()),
    };
    let status = head.split(' ').nth(1).and_then(|c| c.parse().ok()).expect("a status");
    (status, head, body)
}

fn exchange(port: u16, request: &[u8]) -> Vec<u8> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).expect("a timeout");
    s.write_all(request).expect("the request");
    let mut all = Vec::new();
    s.read_to_end(&mut all).expect("the answer");
    all
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn dechunk(mut rest: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let Some(eol) = find(rest, b"\r\n") else { return out };
        let size = String::from_utf8_lossy(&rest[..eol]);
        let size = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).expect("a chunk's size");
        rest = &rest[eol + 2..];
        if size == 0 {
            return out;
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
}
