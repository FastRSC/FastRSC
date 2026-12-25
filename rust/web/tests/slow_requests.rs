//! `SlowRequestsTest`, translated: [`SlowRequests`] logs a request at or over its threshold with where its time went,
//! and nothing of one under it; [`StallWatch`] logs the process not running for its threshold. The requests are sent to
//! a site served on a loopback port, as the filter sees them there.
//!
//! The Java's monitor contention (`blocked`) is not asserted: a Rust process has no contention counters, and the line
//! says `-` for it.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fastrsc_web::http::{Body, Reply, Server, Site};
use fastrsc_web::slow_requests::{self, SlowRequests};
use fastrsc_web::stall_watch::{self, StallWatch};
use regex::Regex;

type Lines = Arc<Mutex<Vec<String>>>;

/// A site with `filter` over `/api/*` and `GET /api/hiscores/{realm}` running `work`, served on a loopback port.
fn serve(filter: SlowRequests, work: impl Fn() + Send + Sync + 'static) -> SocketAddr {
    let mut site = Site::new();
    site.filter(i32::MIN, &slow_requests::PATTERNS, filter);
    site.route(&["GET"], &["/api/hiscores/{realm}"], move |_, _| {
        work();
        Ok(Reply::Body(Body::Json("{}".into())))
    })
    .unwrap();
    let server = Server::bind("127.0.0.1:0", site).expect("bound");
    let addr = server.local_addr().expect("its address");
    std::thread::spawn(move || server.run());
    addr
}

fn get(addr: SocketAddr) {
    let mut c = TcpStream::connect(addr).expect("connected");
    c.write_all(b"GET /api/hiscores/radium HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").expect("sent");
    let mut out = String::new();
    c.read_to_string(&mut out).expect("answered");
    assert!(out.starts_with("HTTP/1.1 200 "), "{out}");
}

fn logger(lines: &Lines) -> impl Fn(&str) + Send + Sync + 'static {
    let lines = lines.clone();
    move |l| lines.lock().unwrap().push(l.to_string())
}

#[test]
fn a_slow_request_is_logged_with_where_its_time_went() {
    let lines: Lines = Arc::default();
    let thread: Arc<Mutex<String>> = Arc::default();
    let t = thread.clone();
    let addr = serve(SlowRequests::new(Duration::from_millis(200), logger(&lines)), move || {
        *t.lock().unwrap() = std::thread::current().name().unwrap_or("").to_string();
        std::thread::sleep(Duration::from_millis(300));
        slow_requests::database(40_000_000);
        slow_requests::database(2_000_000);
    });
    get(addr);

    let lines = lines.lock().unwrap();
    assert_eq!(1, lines.len(), "{lines:?}");
    let line = Regex::new(
        r"^slow request: GET /api/hiscores/\{realm\} 200 in (\d+) ms on (.+): cpu (\d+) ms, blocked - ms \(-\), waited - ms \(-\), db (\d+) ms \((\d+)\), gc (\d+) ms, in flight 1 then 1$",
    )
    .unwrap();
    let m = line.captures(&lines[0]).unwrap_or_else(|| panic!("{}", lines[0]));
    assert!(m[1].parse::<i64>().unwrap() >= 200, "took");
    assert_eq!(*thread.lock().unwrap(), &m[2]);
    assert_eq!("42", &m[4], "db time");
    assert_eq!("2", &m[5], "db calls");
}

#[test]
fn a_quick_request_is_not_logged_and_calls_outside_one_are_not_counted() {
    let lines: Lines = Arc::default();
    get(serve(SlowRequests::new(Duration::from_secs(5), logger(&lines)), || slow_requests::database(1)));
    assert!(lines.lock().unwrap().is_empty());

    slow_requests::database(9_000_000_000);
    get(serve(SlowRequests::new(Duration::ZERO, logger(&lines)), || {}));
    let lines = lines.lock().unwrap();
    assert_eq!(1, lines.len());
    assert!(lines[0].starts_with("slow request: GET /api/hiscores/{realm} 200 in "), "{}", lines[0]);
    assert!(lines[0].contains(", db 0 ms (0), "), "{}", lines[0]);
}

#[test]
fn a_stall_of_the_process_is_logged() {
    let lines: Lines = Arc::default();
    let (logged, wait) = mpsc::channel();
    let stalled = Arc::new(Mutex::new(false));
    let l = lines.clone();
    let watch = StallWatch::with(
        Duration::from_millis(200),
        Box::new(move |ms| {
            let mut s = stalled.lock().unwrap();
            std::thread::sleep(Duration::from_millis(if *s { ms } else { ms + 400 }));
            *s = true;
        }),
        move |line: &str| {
            l.lock().unwrap().push(line.to_string());
            let _ = logged.send(());
        },
    );
    wait.recv_timeout(Duration::from_secs(5)).expect("logged");
    std::thread::sleep(Duration::from_millis(3 * stall_watch::PERIOD_MS));
    watch.close();
    let lines = lines.lock().unwrap();
    assert_eq!(1, lines.len(), "{lines:?}");
    let m = Regex::new(r"^website stalled: (\d+) ms, gc \d+ ms$").unwrap().captures(&lines[0]).expect("the line");
    assert!(m[1].parse::<i64>().unwrap() >= 400, "{}", lines[0]);
}
