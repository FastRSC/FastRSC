//! A request at the website's origin for a path of the game process's goes on to the game process, and its answer
//! comes back as the game process gave it: its status, its headers and its body, streamed; the headers of one hop
//! stay behind both ways, a cut-off answer cuts the website's off, and a game process out of reach is a 502.

mod support;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fastrsc_web::http::{Server, Site, Stopper};
use fastrsc_web::map::game_site;
use fastrsc_web::map::map_service::LOWEST;

/// A game process answering by path as each test scripts it, and what it was sent.
struct Game {
    origin: String,
    seen: Arc<Mutex<Vec<String>>>,
}

/// The answer's bytes for a request's target.
fn script(target: &str) -> Vec<u8> {
    if target.starts_with("/api/worlds") {
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-Game: 1\r\nX-Game: 2\r\nCache-Control: max-age=5\r\n\
          Connection: close, X-Hop\r\nX-Hop: gone\r\nKeep-Alive: timeout=5\r\nTransfer-Encoding: chunked\r\n\r\n\
          3\r\n[1,\r\n2\r\n2]\r\n0\r\n\r\n"
            .to_vec()
    } else if target.starts_with("/api/realms/radium/memory") {
        b"HTTP/1.1 201 Created\r\nContent-Length: 7\r\n\r\n{\"a\":1}".to_vec()
    } else if target.starts_with("/api/realms/radium/cut") {
        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n".to_vec()
    } else if target.starts_with("/api/realms/radium/short") {
        b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nhalf".to_vec()
    } else if target.starts_with("/api/realms/radium/head") {
        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 4\r\n\r\n".to_vec()
    } else {
        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec()
    }
}

fn game() -> Game {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bound");
    let origin = format!("http://{}", listener.local_addr().expect("an address"));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(conn) = conn else { continue };
            let s = s.clone();
            std::thread::spawn(move || answer(conn, &s));
        }
    });
    Game { origin, seen }
}

fn answer(conn: TcpStream, seen: &Mutex<Vec<String>>) {
    let mut r = BufReader::new(conn.try_clone().expect("a clone"));
    let mut head = String::new();
    let mut length = 0;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        if line == "\r\n" {
            break;
        }
        if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = v.trim().parse().unwrap_or(0);
        }
        head.push_str(&line);
    }
    let mut body = vec![0; length];
    r.read_exact(&mut body).expect("the body");
    let target = head.split(' ').nth(1).unwrap_or("").to_string();
    seen.lock().expect("the log").push(format!("{head}\r\n{}", String::from_utf8_lossy(&body)));
    let mut conn = conn;
    let _ = conn.write_all(&script(&target));
}

struct Website {
    port: u16,
    stopper: Stopper,
}

impl Drop for Website {
    fn drop(&mut self) {
        self.stopper.stop();
    }
}

fn website(game: &str) -> Website {
    let links = support::links(game, &["radium"]);
    let mut site = Site::new();
    site.filter(
        i32::MIN,
        &["/*"],
        |req: &mut fastrsc_web::http::Request,
         res: &mut fastrsc_web::http::Response,
         chain: fastrsc_web::http::Chain<'_>| {
            res.set_header("Cache-Control", Some("no-store"));
            res.set_header("X-Frame-Options", Some("SAMEORIGIN"));
            chain.next(req, res)
        },
    );
    site.filter(LOWEST, &["/*"], game_site::forwarding(links.game));
    let server = Server::bind("127.0.0.1:0", site).expect("bound");
    let port = server.local_addr().expect("an address").port();
    let stopper = server.stopper().expect("a stopper");
    std::thread::spawn(move || server.run());
    Website { port, stopper }
}

/// The answer's bytes as they came, to the connection's end.
fn wire(port: u16, request: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).expect("a timeout");
    s.write_all(request.as_bytes()).expect("the request");
    let mut all = Vec::new();
    let _ = s.read_to_end(&mut all);
    String::from_utf8_lossy(&all).into_owned()
}

#[test]
fn the_world_list_comes_back_as_the_game_process_gave_it() {
    let g = game();
    let w = website(&g.origin);
    let a = support::get(
        w.port,
        "/api/worlds?since=3",
        &[("Connection", "X-Mine"), ("X-Mine", "1"), ("Accept", "application/json")],
    );
    assert_eq!(200, a.status);
    assert_eq!("[1,2]", a.text());
    assert_eq!(vec!["1", "2"], a.all("X-Game"), "every value of a header");
    assert_eq!(Some("max-age=5".into()), a.header("Cache-Control"), "the game process's, over the website's own");
    assert_eq!(
        Some("SAMEORIGIN".into()),
        a.header("X-Frame-Options"),
        "the website's where the game process sets none"
    );
    assert_eq!(Some("application/json".into()), a.header("Content-Type"));
    assert!(a.header("X-Hop").is_none() && a.header("Keep-Alive").is_none(), "one hop's: {:?}", a.headers);
    let seen = g.seen.lock().expect("the log").join("\n");
    assert!(seen.starts_with("GET /api/worlds?since=3 HTTP/1.1\r\n"), "the target as sent: {seen}");
    assert!(seen.contains("Accept: application/json\r\n"), "{seen}");
    assert!(!seen.contains("X-Mine") && !seen.contains(&format!("Host: 127.0.0.1:{}", w.port)), "one hop's: {seen}");
}

#[test]
fn a_post_goes_on_with_its_body_and_its_answers_status() {
    let g = game();
    let w = website(&g.origin);
    let a = support::send(
        w.port,
        "POST",
        "/api/realms/radium/memory",
        Some("{\"ask\":1}"),
        &[("Authorization", "Bearer t")],
    );
    assert_eq!(201, a.status);
    assert_eq!("{\"a\":1}", a.text());
    let seen = g.seen.lock().expect("the log").join("\n");
    assert!(seen.starts_with("POST /api/realms/radium/memory HTTP/1.1\r\n"), "{seen}");
    assert!(seen.contains("Authorization: Bearer t\r\n") && seen.ends_with("\r\n{\"ask\":1}"), "{seen}");
}

#[test]
fn the_websites_own_paths_stay_its_own() {
    let g = game();
    let w = website(&g.origin);
    assert_eq!(404, support::get(w.port, "/api/realms", &[]).status);
    assert!(g.seen.lock().expect("the log").is_empty());
}

#[test]
fn an_answer_cut_off_cuts_the_websites_off() {
    let g = game();
    let w = website(&g.origin);
    let chunked = wire(w.port, "GET /api/realms/radium/cut HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(
        chunked.contains("Transfer-Encoding: chunked") && chunked.ends_with("5\r\nhello\r\n"),
        "no last chunk: {chunked:?}"
    );
    let short = wire(w.port, "GET /api/realms/radium/short HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(short.contains("Content-Length: 10\r\n") && short.ends_with("\r\n\r\nhalf"), "{short:?}");
}

#[test]
fn a_head_reads_no_body() {
    let g = game();
    let w = website(&g.origin);
    let head = wire(w.port, "HEAD /api/realms/radium/head HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 200 \r\n") && head.contains("Content-Length: 4\r\n"), "{head:?}");
    assert!(head.ends_with("\r\n\r\n"), "{head:?}");
}

#[test]
fn a_game_process_out_of_reach_is_a_502() {
    let closed = TcpListener::bind("127.0.0.1:0").expect("bound");
    let origin = format!("http://{}", closed.local_addr().expect("an address"));
    drop(closed);
    let w = website(&origin);
    assert_eq!(502, support::get(w.port, "/api/worlds", &[]).status);
}

/// A body past what the website hands on is refused with 413 before any of it goes on, and a body past what the
/// website reads at all is refused so for any route; either ends the connection.
#[test]
fn a_body_past_its_bound_is_refused_and_never_handed_on() {
    let g = game();
    let w = website(&g.origin);
    for length in [(1 << 20) + 1, (16 << 20) + 1] {
        let a = wire(
            w.port,
            &format!(
                "POST /api/realms/radium/memory HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\n\
                 Content-Length: {length}\r\n\r\n{{"
            ),
        );
        assert!(a.starts_with("HTTP/1.1 413 "), "{length}: {a}");
    }
    assert!(g.seen.lock().expect("the log").is_empty(), "nothing handed on");
}

/// While one caller reads the lists again from a game process slow to answer, the others take the lists read before
/// at once, rather than each waiting its turn to read them too.
#[test]
fn a_slow_read_of_the_lists_holds_up_only_its_reader() {
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
    let listener = TcpListener::bind("127.0.0.1:0").expect("bound");
    let origin = format!("http://{}", listener.local_addr().expect("an address"));
    let hang = Arc::new(AtomicBool::new(false));
    let h = hang.clone();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for conn in listener.incoming() {
            let Ok(conn) = conn else { continue };
            if h.load(Ordering::SeqCst) {
                held.push(conn);
            }
        }
    });
    let now = Arc::new(AtomicI64::new(0));
    let n = now.clone();
    let site = Arc::new(game_site::GameSite::new(
        origin.clone(),
        origin,
        Vec::new(),
        Box::new(|_| None),
        Box::new(move || n.load(Ordering::SeqCst)),
    ));
    let first = site.lists();
    assert_eq!(first.worlds, "[]");
    hang.store(true, Ordering::SeqCst);
    now.store(2 * game_site::FRESH_NANOS, Ordering::SeqCst);
    let reader = {
        let site = site.clone();
        std::thread::spawn(move || site.lists())
    };
    std::thread::sleep(Duration::from_millis(300));
    let at = std::time::Instant::now();
    let other = site.lists();
    assert!(at.elapsed() < Duration::from_millis(500), "waited {:?}", at.elapsed());
    assert!(Arc::ptr_eq(&other, &first), "the lists read before");
    reader.join().expect("the reader");
}

/// A website whose game origin is its own hands a request on once: the second hop answers 508, and so does the first.
#[test]
fn a_game_origin_that_names_the_website_ends_in_508() {
    let port = TcpListener::bind("127.0.0.1:0").expect("a port").local_addr().expect("an address").port();
    let links = support::links(&format!("http://127.0.0.1:{port}"), &["radium"]);
    let mut site = Site::new();
    site.filter(LOWEST, &["/*"], game_site::forwarding(links.game));
    let server = Server::bind(format!("127.0.0.1:{port}"), site).expect("bound");
    let stopper = server.stopper().expect("a stopper");
    std::thread::spawn(move || server.run());
    let w = Website { port, stopper };
    let a = wire(w.port, "GET /api/worlds HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    assert!(a.starts_with("HTTP/1.1 508 "), "{a}");
    let b = wire(w.port, "GET /api/worlds HTTP/1.1\r\nHost: x\r\nFastrsc-Forwarded: 1\r\nConnection: close\r\n\r\n");
    assert!(b.starts_with("HTTP/1.1 508 "), "{b}");
}

/// The website reads the lists at its own origin of the game process's, and pages are pointed at theirs.
#[test]
fn the_website_reads_the_lists_at_its_local_origin() {
    let g = game();
    let site = game_site::GameSite::new(
        "https://game.example.org".to_string(),
        g.origin.clone(),
        Vec::new(),
        Box::new(|_| None),
        Box::new(|| 0),
    );
    assert_eq!("[1,2]", site.lists().worlds);
    assert_eq!("https://game.example.org", site.origin());
}

/// A list that cannot be read again is the one read last, and stays empty where none was read.
#[test]
fn a_list_that_cannot_be_read_is_the_one_read_last() {
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
    let listener = TcpListener::bind("127.0.0.1:0").expect("bound");
    let origin = format!("http://{}", listener.local_addr().expect("an address"));
    let down = Arc::new(AtomicBool::new(true));
    let d = down.clone();
    std::thread::spawn(move || {
        let seen = Mutex::new(Vec::new());
        for conn in listener.incoming() {
            let Ok(conn) = conn else { continue };
            if !d.load(Ordering::SeqCst) {
                answer(conn, &seen);
            }
        }
    });
    let now = Arc::new(AtomicI64::new(0));
    let n = now.clone();
    let site = game_site::GameSite::new(
        origin.clone(),
        origin,
        Vec::new(),
        Box::new(|_| None),
        Box::new(move || n.load(Ordering::SeqCst)),
    );
    assert_eq!("[]", site.lists().worlds, "none read yet");
    down.store(false, Ordering::SeqCst);
    now.store(2 * game_site::FRESH_NANOS, Ordering::SeqCst);
    assert_eq!("[1,2]", site.lists().worlds);
    down.store(true, Ordering::SeqCst);
    now.store(4 * game_site::FRESH_NANOS, Ordering::SeqCst);
    assert_eq!("[1,2]", site.lists().worlds, "the list read last");
}

/// An answer of the game process's that is no list, the empty 200 its ports give before its routes are made, is no
/// read: the list read last stays, and none stays empty.
#[test]
fn an_answer_that_is_no_list_is_no_read() {
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
    let listener = TcpListener::bind("127.0.0.1:0").expect("bound");
    let origin = format!("http://{}", listener.local_addr().expect("an address"));
    let empty = Arc::new(AtomicBool::new(true));
    let e = empty.clone();
    std::thread::spawn(move || {
        let seen = Mutex::new(Vec::new());
        for conn in listener.incoming() {
            let Ok(mut conn) = conn else { continue };
            if e.load(Ordering::SeqCst) {
                let mut head = [0u8; 1024];
                let _ = conn.read(&mut head);
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
            } else {
                answer(conn, &seen);
            }
        }
    });
    let now = Arc::new(AtomicI64::new(0));
    let n = now.clone();
    let site = game_site::GameSite::new(
        origin.clone(),
        origin,
        Vec::new(),
        Box::new(|_| None),
        Box::new(move || n.load(Ordering::SeqCst)),
    );
    assert_eq!("[]", site.lists().worlds, "none read yet");
    assert_eq!("{}", site.lists().realm_players);
    empty.store(false, Ordering::SeqCst);
    now.store(2 * game_site::FRESH_NANOS, Ordering::SeqCst);
    assert_eq!("[1,2]", site.lists().worlds);
    empty.store(true, Ordering::SeqCst);
    now.store(4 * game_site::FRESH_NANOS, Ordering::SeqCst);
    assert_eq!("[1,2]", site.lists().worlds, "the list read last");
}
