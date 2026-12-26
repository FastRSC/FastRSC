//! The website's HTTP on the wire, byte for byte as the Java website answers it: `tests/vectors/web_http.script`
//! replayed against `fastrsc_web::http`, each response compared with what `WebWireRecorder` recorded from the Java
//! website into `tests/vectors/web_http.pairs`.
//!
//! The site here registers what the recording reached: the recorder's probe routes (`WireProbe`, `WireProbePage`),
//! the website's filters (`SlowRequests`, `WriteGuard`, `CachePolicy`, `RateLimit` with its clock fixed and 3 reads, 2
//! writes a minute, `StaffGuard` with no session, `BuildHeader` with no build), a stand-in for the hiscores route
//! without its realm, `Home`, `SiteIcons`, `PlayEndpoints`, `HostPages`, and Spring Boot's own resource handlers, over
//! the same files with the same modification time.
//!
//! Masked before comparing, as they are times or chosen at random:
//! - the `Date` header's value;
//! - the `timestamp` of Spring Boot's JSON error body (an ISO instant of the same length either side);
//! - the whitelabel error page's `<div id='created'>` text, and the page's `Content-Length` by the difference in that
//!   text's length.

use fastrsc_java::properties::Properties;
use fastrsc_map::json::{Node, quote};
use fastrsc_web::http::{Body, Entity, Failure, Reply, Request, Resources, Server, Site};
use fastrsc_web::logger::Logger;
use fastrsc_web::map::build_header::BuildHeader;
use fastrsc_web::map::cache_policy::CachePolicy;
use fastrsc_web::map::client_address::ClientAddress;
use fastrsc_web::map::game_site::GameSite;
use fastrsc_web::map::map_service::HostPage;
use fastrsc_web::map::map_settings::{self, MapSettings};
use fastrsc_web::map::page_build::PageBuild;
use fastrsc_web::map::play_endpoints::{self, PlayEndpoints};
use fastrsc_web::map::staff_auth::StaffAuth;
use fastrsc_web::map::staff_logins::{Live, StaffLogins, Unreachable};
use fastrsc_web::map::{host_pages, write_guard};
use fastrsc_web::rate_limit::{self, RateLimit};
use fastrsc_web::slow_requests::{self, SlowRequests};
use fastrsc_web::staff_guard::{self, Available, StaffGuard};
use fastrsc_web::{home, site_icons};
use regex::Regex;
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

/// `WebWireRecorder.MTIME`: 2026-01-02T03:04:05.678Z.
const MTIME_MS: u64 = 1_767_323_045_678;

/// `WebWireRecorder.LIMIT_CLOCK`.
const LIMIT_CLOCK: i64 = 1_798_106_400_000;

#[test]
fn answers_as_the_java_website() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("http_wire");
    let _ = fs::remove_dir_all(&root);
    write_files(&root);
    let server = Server::bind("127.0.0.1:0", site(&root)).expect("bind");
    let addr = server.local_addr().expect("address");
    std::thread::spawn(move || server.run());

    let vectors = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let script = fs::read_to_string(vectors.join("web_http.script")).expect("script");
    let expected = fs::read_to_string(vectors.join("web_http.pairs")).expect("pairs");
    let got = run(&script, addr);

    let masks = Masks::new();
    let want: Vec<String> = expected.lines().map(|l| masks.apply(l)).collect();
    let have: Vec<String> = got.lines().map(|l| masks.apply(l)).collect();
    let mut case = "";
    let mut wrong = Vec::new();
    for i in 0..want.len().max(have.len()) {
        let (w, h) = (want.get(i).map_or("", String::as_str), have.get(i).map_or("", String::as_str));
        if let Some(name) = w.strip_prefix("case ") {
            case = name;
        }
        if w != h {
            wrong.push(format!("case {case}, line {}:\n  java: {w}\n  rust: {h}", i + 1));
        }
    }
    let responses = want.iter().filter(|l| l.starts_with("< ")).count();
    assert!(wrong.is_empty(), "{} of {responses} lines differ:\n{}", wrong.len(), wrong.join("\n"));
}

struct Masks {
    date: Regex,
    timestamp: Regex,
    created: Regex,
    length: Regex,
}

impl Masks {
    fn new() -> Masks {
        Masks {
            date: Regex::new(r"\\r\\nDate: [^\\]*\\r\\n").unwrap(),
            timestamp: Regex::new(r#"\{"timestamp":"[^"]*""#).unwrap(),
            created: Regex::new(r"<div id='created'>([^<]*)</div>").unwrap(),
            length: Regex::new(r"\\r\\nContent-Length: ([0-9]+)\\r\\n").unwrap(),
        }
    }

    fn apply(&self, line: &str) -> String {
        if !line.starts_with("< ") {
            return line.to_string();
        }
        let mut s = self.date.replace_all(line, r"\r\nDate: *\r\n").into_owned();
        s = self.timestamp.replace_all(&s, r#"{"timestamp":"*""#).into_owned();
        if let Some(c) = self.created.captures(&s) {
            let shorter = c[1].len() as i64 - 1;
            s = self.created.replace(&s, "<div id='created'>*</div>").into_owned();
            if let Some(l) = self.length.captures(&s) {
                let n: i64 = l[1].parse().unwrap();
                let masked = format!(r"\r\nContent-Length: {}\r\n", n - shorter);
                s = self.length.replace(&s, masked.as_str()).into_owned();
            }
        }
        s
    }
}

/// `WebWireRecorder.files()`, under `root` as the recorder lays them out.
fn write_files(root: &Path) {
    let pages = "cp/fastrsc/web/pages/";
    let files: Vec<(String, Vec<u8>)> = vec![
        (format!("{pages}home/assets/index-probe1.js"), b"console.log(\"probe\");\n".to_vec()),
        (format!("{pages}home/assets/probe.css"), b"body { color: #123; }\n".to_vec()),
        (format!("{pages}home/assets/probe.svg"), b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>\n".to_vec()),
        (format!("{pages}home/assets/probe.wasm"), vec![0, b'a', b's', b'm', 1, 0, 0, 0]),
        (format!("{pages}home/assets/probe.json"), b"{\"a\":1}\n".to_vec()),
        (format!("{pages}home/assets/probe.txt"), "h\u{e9}llo, w\u{f6}rld\n".as_bytes().to_vec()),
        (format!("{pages}home/assets/probe.html"), b"<p>probe</p>\n".to_vec()),
        (format!("{pages}home/assets/probe.mjs"), b"export {};\n".to_vec()),
        (format!("{pages}home/assets/probe.woff2"), vec![b'w', b'O', b'F', b'2', 0, 1]),
        (format!("{pages}home/assets/probe.png"), vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n']),
        (format!("{pages}home/assets/probe.map"), b"{\"version\":3}\n".to_vec()),
        (format!("{pages}home/assets/probe.unknownext"), b"what am I\n".to_vec()),
        (format!("{pages}home/assets/LICENSE"), b"no extension\n".to_vec()),
        (format!("{pages}home/assets/sub/deep.js"), b"deep;\n".to_vec()),
        (format!("{pages}home/assets/with space.js"), b"spaced;\n".to_vec()),
        (format!("{pages}home/assets/caf\u{e9}.js"), b"accented;\n".to_vec()),
        (format!("{pages}home/assets/empty.js"), Vec::new()),
        (format!("{pages}home/assets/digits.txt"), b"0123456789abcdefghij".to_vec()),
        (format!("{pages}home/index.html"), b"<!doctype html><p>home</p>\n".to_vec()),
        (format!("{pages}lab/index.html"), b"<!doctype html><p>lab</p>\n".to_vec()),
        (format!("{pages}lab/probe.txt"), b"lab file\n".to_vec()),
        (format!("{pages}lab/assets/lab-1.js"), b"lab;\n".to_vec()),
        (format!("{pages}lab/sub/deeper.txt"), b"deeper\n".to_vec()),
        ("cp/fastrsc/web/icons/favicon.ico".into(), vec![0, 0, 1, 0, 1, 0]),
        ("cp/fastrsc/web/icons/manifest.webmanifest".into(), b"{\"name\":\"probe\"}\n".to_vec()),
        ("cp/fastrsc/web/icons/icon-192.png".into(), vec![0x89, b'P', b'N', b'G', 1, 9, 2]),
        ("cp/fastrsc/web/map/play/frame.html".into(), b"<!doctype html><title>frame</title>\n".to_vec()),
        ("client/teavm/classes.js".into(), b"teavm();\n".to_vec()),
        ("client/cache/data.bin".into(), vec![1, 2, 3, 4, 5]),
        ("client/pack/p.zip".into(), vec![b'P', b'K', 3, 4]),
        ("client/index.html".into(), b"<p>never served</p>\n".to_vec()),
    ];
    let mtime = UNIX_EPOCH + Duration::from_millis(MTIME_MS);
    for (name, bytes) in files {
        let p = root.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, bytes).unwrap();
        fs::File::options().write(true).open(&p).unwrap().set_modified(mtime).unwrap();
    }
    fs::create_dir_all(root.join("cp/fastrsc/web/pages/world")).unwrap();
}

/// `HIGHEST_PRECEDENCE` and the website's filters' orders above it.
const HIGHEST: i32 = i32::MIN;

/// No session is ever started in the recording.
struct NoLogins;

impl StaffLogins for NoLogins {
    fn resolve(&self, _: &str) -> Result<Option<Live>, Unreachable> {
        Ok(None)
    }

    fn logout(&self, _: &str) -> Result<(), Unreachable> {
        Ok(())
    }
}

/// The recording's database, always there.
struct Reachable;

impl Available for Reachable {
    fn available(&self) -> bool {
        true
    }
}

fn site(root: &Path) -> Site {
    let cp = root.join("cp");
    let pages = cp.join("fastrsc/web/pages");
    let log: Logger = Arc::new(|_, _| {});
    let mut props = Properties::new();
    for (k, v) in [
        ("data_root", "root"),
        ("realm_conf", "radium.conf"),
        ("client_cache", "cache"),
        ("bake_dir", "bake"),
        ("worlds", "1"),
        ("link_origin", "ws://127.0.0.1:1"),
        ("play_client", "client"),
    ] {
        props.put(k.to_string(), v.to_string());
    }
    let settings = Arc::new(MapSettings::of(&props, root).expect("the map's settings"));
    let clock: Arc<dyn Fn() -> i64 + Send + Sync> = Arc::new(|| LIMIT_CLOCK);
    let auth = Arc::new(StaffAuth::new(Arc::new(NoLogins), clock, |_| {}, map_settings::COOKIE, &[], log.clone()));
    let host_pages = vec![
        HostPage::new("/", pages.join("home"), &home::ROUTES).unwrap(),
        HostPage::page("/map", pages.join("world")).unwrap(),
        HostPage::page("/lab/bots", pages.join("lab")).unwrap(),
    ];

    let mut s = Site::new();
    s.resources("/webjars/**", Resources::new(Vec::<PathBuf>::new())).unwrap();
    s.resources("/**", Resources::new(Vec::<PathBuf>::new())).unwrap();

    s.filter(HIGHEST, &slow_requests::PATTERNS, SlowRequests::new(Duration::from_secs(3600), |_| {}));
    s.filter(HIGHEST, &["/*"], write_guard::filter);
    s.filter(HIGHEST + 1, &["/*"], CachePolicy::new(&[], auth.clone(), &host_pages).unwrap());
    let addresses = ClientAddress::parse("", "", false).unwrap();
    s.filter(HIGHEST + 5, &rate_limit::PATTERNS, RateLimit::new(addresses, || LIMIT_CLOCK, 3, 2));
    s.filter(HIGHEST + 10, &staff_guard::PATTERNS, StaffGuard::new(Arc::new(Reachable), auth));
    s.filter(i32::MAX, &["/*"], BuildHeader::new(Arc::new(PageBuild { value: None })));

    home::routes(&mut s).unwrap();
    s.route(&["GET"], &["/api/hiscores/{realm}/{name}"], |_, _| {
        Ok(Reply::Entity(
            Entity::new(404).body(Body::Json(r#"{"error":"not_found","message":"no realm probe"}"#.into())),
        ))
    })
    .unwrap();
    site_icons::configure(&cp, &mut s).unwrap();
    probe_routes(&mut s);

    let game = Arc::new(GameSite::new(
        "http://127.0.0.1:9".into(),
        "http://127.0.0.1:9".into(),
        Vec::new(),
        Box::new(|_| None),
        Box::new(|| 0),
    ));
    let play = Arc::new(PlayEndpoints::new(settings.clone(), game, cp));
    play.routes(&mut s).unwrap();
    play_endpoints::client_files(&settings, &mut s).unwrap();
    host_pages::resource_handlers(&host_pages, &mut s).unwrap();
    host_pages::view_controllers(&host_pages, &mut s).unwrap();
    s
}

fn json(s: &str) -> Reply {
    Reply::Body(Body::Json(s.to_string()))
}

fn ok_json(s: &str) -> Reply {
    Reply::Entity(Entity::new(200).body(Body::Json(s.to_string())))
}

fn bad() -> Failure {
    Failure::status(400)
}

/// Spring's conversion of a parameter to a number (`NumberUtils.parseNumber` of the text without white space): a
/// type mismatch is a 400.
fn number(text: &str, min: i64, max: i64) -> Result<i64, Failure> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let (neg, digits) = match t.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, t.strip_prefix('+').unwrap_or(&t)),
    };
    let hex = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")).or_else(|| digits.strip_prefix('#'));
    let n = match hex {
        Some(h) if !h.is_empty() && !h.starts_with(['-', '+']) => i128::from_str_radix(h, 16).map_err(|_| bad())?,
        _ if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => {
            digits.parse::<i128>().map_err(|_| bad())?
        }
        _ => return Err(bad()),
    };
    let n = if neg { -n } else { n };
    if n < i128::from(min) || n > i128::from(max) {
        return Err(bad());
    }
    Ok(n as i64)
}

/// An optional parameter with a default: the default for none or an empty value.
fn param_or(req: &mut Request, name: &str, default: &str) -> Result<String, Failure> {
    Ok(match req.param(name)? {
        Some(v) if !v.is_empty() => v.to_string(),
        _ => default.to_string(),
    })
}

fn opt(v: Option<&str>) -> String {
    v.map_or("null".into(), quote)
}

fn list(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|s| quote(s)).collect::<Vec<_>>().join(","))
}

/// `WireProbe`'s routes in their order, then `WireProbePage`'s.
fn probe_routes(s: &mut Site) {
    let p = |path: &str| format!("/api/probe{path}");
    let get = &["GET"][..];
    s.route(get, &[&p("/map")], |_, _| {
        Ok(ok_json(
            r#"{"zeta":1,"alpha":"x é ☃ \"q\" \\ </script>","list":[1,2.5,true],"nil":null,"long":9007199254740992}"#,
        ))
    })
    .unwrap();
    s.route(get, &[&p("/record")], |_, _| Ok(json(r#"{"name":"ab\"c","count":3,"tags":["x","y"]}"#))).unwrap();
    s.route(get, &[&p("/sparse")], |_, _| Ok(json(r#"{"kept":"k"}"#))).unwrap();
    s.route(get, &[&p("/list")], |_, _| Ok(json(r#"[{"a":1},{}]"#))).unwrap();
    s.route(get, &[&p("/text")], |_, _| Ok(Reply::Body(Body::Text("plain é text".into())))).unwrap();
    s.route(get, &[&p("/bytes")], |_, _| Ok(Reply::Entity(Entity::new(200).body(Body::Bytes(vec![0, 1, 2, 255])))))
        .unwrap();
    s.route(get, &[&p("/png")], |_, _| {
        Ok(Reply::Entity(
            Entity::new(200)
                .header("Content-Type", "image/png")
                .header("Cache-Control", "max-age=60")
                .body(Body::Bytes(vec![0x89, b'P', b'N', b'G'])),
        ))
    })
    .unwrap();
    s.route(get, &[&p("/html")], |_, _| {
        Ok(Reply::Entity(
            Entity::new(200)
                .header("Content-Type", "text/html;charset=UTF-8")
                .header("Cache-Control", "no-cache")
                .header("X-Frame-Options", "SAMEORIGIN")
                .body(Body::Bytes("<p>hé</p>".as_bytes().to_vec())),
        ))
    })
    .unwrap();
    s.route(get, &[&p("/void")], |_, _| Ok(Reply::Entity(Entity::new(204)))).unwrap();
    s.route(get, &[&p("/notfound")], |_, _| Ok(Reply::Entity(Entity::new(404)))).unwrap();
    s.route(get, &[&p("/status")], |_, _| {
        Ok(Reply::Entity(
            Entity::new(409)
                .header("Retry-After", "5")
                .header("Cache-Control", "no-store")
                .body(Body::Json(r#"{"error":"taken"}"#.into())),
        ))
    })
    .unwrap();
    s.route(get, &[&p("/teapot")], |_, _| {
        Ok(Reply::Entity(Entity::new(418).body(Body::Json(r#"{"error":"teapot"}"#.into()))))
    })
    .unwrap();
    s.route(get, &[&p("/redirect")], |_, _| Ok(Reply::Entity(Entity::new(302).header("Location", "/somewhere?x=1"))))
        .unwrap();
    s.route(get, &[&p("/cookie")], |_, _| {
        Ok(Reply::Entity(
            Entity::new(200)
                .header("Set-Cookie", "fastrsc_session=tok; Path=/; HttpOnly; SameSite=Lax")
                .header("Set-Cookie", "old=; Path=/; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT")
                .body(Body::Json(r#"{"ok":true}"#.into())),
        ))
    })
    .unwrap();
    s.route(get, &[&p("/items/{id}")], |req, _| {
        let id = number(req.var("id").unwrap_or(""), i64::MIN, i64::MAX)?;
        let limit = number(&param_or(req, "limit", "10")?, i32::MIN.into(), i32::MAX.into())?;
        let q = req.param("q")?.map(str::to_string);
        Ok(json(&format!(r#"{{"id":{id},"limit":{limit},"q":{}}}"#, opt(q.as_deref()))))
    })
    .unwrap();
    s.route(get, &[&p("/names/{name}")], |req, _| Ok(json(&format!(r#"{{"name":{}}}"#, opt(req.var("name"))))))
        .unwrap();
    s.route(get, &[&p("/names/{name}/{realm}")], |req, _| {
        Ok(json(&format!(r#"{{"name":{},"realm":{}}}"#, opt(req.var("name")), opt(req.var("realm")))))
    })
    .unwrap();
    s.route(get, &[&p("/digits/{n:[0-9]+}")], |req, _| Ok(json(&format!(r#"{{"n":{}}}"#, opt(req.var("n")))))).unwrap();
    s.route(get, &[&p("/need")], |req, _| {
        let q = req.param("q")?.map(str::to_string).ok_or_else(bad)?;
        let page = number(&param_or(req, "page", "1")?, i64::MIN, i64::MAX)?;
        Ok(json(&format!(r#"{{"q":{},"page":{page}}}"#, quote(&q))))
    })
    .unwrap();
    s.route(get, &[&p("/request")], |req, _| {
        let mut o = format!(
            r#"{{"method":{},"uri":{},"query":{},"servletPath":{},"protocol":{},"remote":{},"params":{{"#,
            quote(req.method()),
            quote(req.uri()),
            opt(req.query()),
            quote(req.servlet_path()),
            quote(req.protocol()),
            quote(&req.remote_addr())
        );
        let params: Vec<String> = req.params()?.iter().map(|(n, v)| format!("{}:{}", quote(n), list(v))).collect();
        o.push_str(&params.join(","));
        o.push_str(r#"},"headers":{"#);
        let headers: Vec<String> = req
            .header_names()
            .iter()
            .map(|n| {
                let values: Vec<String> = req.headers(n).iter().map(|v| v.to_string()).collect();
                format!("{}:{}", quote(n), list(&values))
            })
            .collect();
        o.push_str(&headers.join(","));
        let cookies: Vec<String> = req.cookies().iter().map(|(n, v)| format!("{n}={v}")).collect();
        o.push_str(&format!(r#"}},"cookies":{}}}"#, list(&cookies)));
        Ok(json(&o))
    })
    .unwrap();
    s.route(&["POST"], &[&p("/echo")], |req, _| {
        let body = req.body()?;
        if body.is_empty() {
            return Err(bad());
        }
        let node = Node::parse_bytes(body).map_err(|_| bad())?;
        Ok(json(&item(&node).ok_or_else(bad)?))
    })
    .unwrap();
    s.route(&["POST"], &[&p("/tree")], |req, _| {
        let body = req.body()?;
        let out = if body.is_empty() {
            r#"{"none":true}"#.to_string()
        } else {
            Node::parse_bytes(body).map_err(|_| bad())?.to_json()
        };
        Ok(ok_json(&out))
    })
    .unwrap();
    s.route(&["PUT"], &[&p("/both")], |_, _| Ok(json(r#"{"did":"put"}"#))).unwrap();
    s.route(get, &[&p("/throw")], |_, _| Err(Failure::Thrown(500))).unwrap();
    s.route(get, &[&p("/unavailable")], |_, _| {
        Err(Failure::Entity(
            Entity::new(503)
                .header("Cache-Control", "no-store")
                .body(Body::Json(r#"{"error":"database_unavailable","message":"database unavailable"}"#.into())),
        ))
    })
    .unwrap();
    s.route(get, &[&p("/big")], |_, _| {
        let items: Vec<String> = (0..1500).map(|i| format!("item {i}")).collect();
        Ok(json(&list(&items)))
    })
    .unwrap();
    s.route(get, &[&p("/bigbytes")], |_, _| {
        let b: Vec<u8> = (0..20_000).map(|i| b'a' + (i % 26) as u8).collect();
        Ok(Reply::Entity(Entity::new(200).header("Content-Type", "text/plain").body(Body::Bytes(b))))
    })
    .unwrap();
    s.route(get, &[&p("/written")], |_, res| {
        res.set_content_type(Some("text/plain"));
        res.write(b"written by hand\n");
        Ok(Reply::Written)
    })
    .unwrap();
    s.route(get, &[&p("/flushed")], |_, res| {
        res.set_content_type(Some("application/json"));
        res.write(b"[1,");
        res.flush();
        res.write(b"2]");
        Ok(Reply::Written)
    })
    .unwrap();
    s.route(&[], &[&p("/any")], |req, _| Ok(json(&format!(r#"{{"method":{}}}"#, quote(req.method()))))).unwrap();

    s.route(get, &["/probe-page"], |_, _| Ok(json(r#"{"page":true}"#))).unwrap();
    s.route(get, &["/probe-page/failing"], |_, _| Err(Failure::Thrown(500))).unwrap();
    s.route(&["DELETE"], &[&p("/both")], |_, _| Ok(json(r#"{"did":"delete"}"#))).unwrap();
}

/// `WireProbe.Item` read by Jackson and written back: `name` and `tags` may be null or absent, `count` is required;
/// any other property fails.
fn item(node: &Node) -> Option<String> {
    let Node::Object(props) = node else { return None };
    let (mut name, mut count, mut tags) = ("null".to_string(), None, "null".to_string());
    for (k, v) in props {
        match (k.as_str(), v) {
            ("name", Node::Str(s)) => name = quote(s),
            ("name", Node::Null) => name = "null".into(),
            ("count", Node::Int(n)) => count = Some(*n),
            ("tags", Node::Null) => tags = "null".into(),
            ("tags", Node::Array(a)) => {
                let mut out = Vec::new();
                for e in a {
                    match e {
                        Node::Str(s) => out.push(s.clone()),
                        _ => return None,
                    }
                }
                tags = list(&out);
            }
            _ => return None,
        }
    }
    Some(format!(r#"{{"name":{name},"count":{},"tags":{tags}}}"#, count?))
}

/// `WebWireRecorder.run`: the pairs file's text for `script` against the server at `addr`.
fn run(script: &str, addr: SocketAddr) -> String {
    let mut w = String::new();
    let mut conn: Option<BufReader<TcpStream>> = None;
    for line in script.split('\n') {
        w.push_str(line);
        w.push('\n');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
        match cmd {
            "case" => {
                let s = TcpStream::connect(addr).expect("connect");
                s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
                conn = Some(BufReader::new(s));
            }
            "send" => send(conn.as_mut().unwrap(), &bytes(rest)),
            "sendx" => {
                let (n, b) = rest.split_once(' ').unwrap();
                send(conn.as_mut().unwrap(), &bytes(b).repeat(n.parse().unwrap()));
            }
            "read" => {
                w.push_str(&response(conn.as_mut().unwrap(), rest == "head"));
                w.push('\n');
            }
            "readn" => {
                for _ in 0..rest.parse::<usize>().unwrap() {
                    w.push_str(&response(conn.as_mut().unwrap(), false));
                    w.push('\n');
                }
            }
            "pause" => std::thread::sleep(Duration::from_millis(rest.parse().unwrap())),
            "shut" => {
                let _ = conn.as_mut().unwrap().get_ref().shutdown(Shutdown::Write);
            }
            "end" => {
                w.push_str(&closed(conn.as_mut().unwrap()));
                w.push('\n');
            }
            _ => panic!("not a script line: {line}"),
        }
    }
    if w.ends_with("\n\n") {
        w.pop();
    }
    w
}

fn send(c: &mut BufReader<TcpStream>, b: &[u8]) {
    let s = c.get_mut();
    let _ = s.write_all(b).and_then(|_| s.flush());
}

fn closed(c: &mut BufReader<TcpStream>) -> String {
    c.get_ref().set_read_timeout(Some(Duration::from_millis(500))).unwrap();
    let mut b = [0u8; 1];
    let r = match c.read(&mut b) {
        Ok(0) => "= closed".to_string(),
        Ok(_) => format!("= more {}", escape(&b)),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => "= open".to_string(),
        Err(_) => "= closed".to_string(),
    };
    c.get_ref().set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    r
}

enum Cut {
    Eof,
    Broken,
}

fn byte(c: &mut BufReader<TcpStream>) -> Result<Option<u8>, Cut> {
    let mut b = [0u8; 1];
    match c.read(&mut b) {
        Ok(0) => Ok(None),
        Ok(_) => Ok(Some(b[0])),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
            panic!("no answer in 10 s")
        }
        Err(_) => Err(Cut::Broken),
    }
}

/// `WebWireRecorder.response`.
fn response(c: &mut BufReader<TcpStream>, head: bool) -> String {
    let mut got = Vec::new();
    match read_response(c, head, &mut got) {
        Ok(()) => format!("< {}", escape(&got)),
        Err(Cut::Eof) if got.is_empty() => "= eof".to_string(),
        Err(_) => format!("< {}\n= cut", escape(&got)),
    }
}

fn read_response(c: &mut BufReader<TcpStream>, head: bool, got: &mut Vec<u8>) -> Result<(), Cut> {
    loop {
        let Some(b) = byte(c)? else { return Err(Cut::Eof) };
        got.push(b);
        if got.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let text = String::from_utf8_lossy(&got[..got.len() - 4]).into_owned();
    let mut lines = text.split("\r\n");
    let status: u16 = lines.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    let (mut chunked, mut length) = (false, -1i64);
    for l in lines {
        let (n, v) = l.split_once(':').unwrap();
        let (n, v) = (n.trim().to_ascii_lowercase(), v.trim());
        if n == "transfer-encoding" && v.eq_ignore_ascii_case("chunked") {
            chunked = true;
        } else if n == "content-length" {
            length = v.parse().unwrap();
        }
    }
    if status < 200 || status == 204 || status == 304 || head {
        return Ok(());
    }
    let mid = |e: Cut| match e {
        Cut::Eof => Cut::Broken,
        e => e,
    };
    if chunked {
        loop {
            let size = read_line(c, got).map_err(mid)?;
            let n = i64::from_str_radix(size.split(';').next().unwrap().trim(), 16).unwrap();
            if n == 0 {
                while !read_line(c, got).map_err(mid)?.is_empty() {}
                break;
            }
            copy(c, got, n + 2).map_err(mid)?;
        }
    } else if length >= 0 {
        copy(c, got, length).map_err(mid)?;
    } else {
        loop {
            let buf = c.fill_buf().map_err(|_| Cut::Broken)?;
            if buf.is_empty() {
                break;
            }
            let n = buf.len();
            got.extend_from_slice(buf);
            c.consume(n);
        }
    }
    Ok(())
}

fn read_line(c: &mut BufReader<TcpStream>, got: &mut Vec<u8>) -> Result<String, Cut> {
    let mut line = Vec::new();
    loop {
        let Some(b) = byte(c)? else { return Err(Cut::Eof) };
        got.push(b);
        if b == b'\n' {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(String::from_utf8_lossy(&line).into_owned());
        }
        line.push(b);
    }
}

fn copy(c: &mut BufReader<TcpStream>, got: &mut Vec<u8>, n: i64) -> Result<(), Cut> {
    for _ in 0..n {
        let Some(b) = byte(c)? else { return Err(Cut::Eof) };
        got.push(b);
    }
    Ok(())
}

/// `WebWireRecorder.bytes`.
fn bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut chars = s.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c != '\\' {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            continue;
        }
        match chars.next().map(|(_, e)| e) {
            Some('r') => out.push(b'\r'),
            Some('n') => out.push(b'\n'),
            Some('t') => out.push(b'\t'),
            Some('\\') => out.push(b'\\'),
            Some('x') => {
                out.push(u8::from_str_radix(&s[i + 2..i + 4], 16).unwrap());
                chars.next();
                chars.next();
            }
            e => panic!("escape {e:?} in {s}"),
        }
    }
    out
}

/// `WebWireRecorder.escape`.
fn escape(b: &[u8]) -> String {
    let mut s = String::new();
    for &c in b {
        match c {
            b'\\' => s.push_str("\\\\"),
            b'\r' => s.push_str("\\r"),
            b'\n' => s.push_str("\\n"),
            0x20..0x7f => s.push(c as char),
            _ => s.push_str(&format!("\\x{c:02x}")),
        }
    }
    s
}
