//! The map's WebSocket endpoint on the wire, against what Spring Boot and Tomcat answered
//! (`tests/java/LiveMapWireRecorder.java`, `tests/vectors/live_map_ws.pairs`): the endpoint registered as
//! `LiveMapWebConfig` registers the map's stream, [`same_origin`] first, its handler the recorder's probe; each case of
//! `tests/vectors/live_map_ws.script` sent on a connection of its own. Only the `Date` header and the error page's
//! timestamp are masked.

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use fastrsc_http::websocket::{Attributes, CloseStatus, Endpoint, HandshakeInterceptor, WebSocketHandler, WsSession};
use fastrsc_http::{Request, Response, Server, Site};
use fastrsc_live_map::same_origin;
use regex::Regex;

const QUIET_MS: u64 = 400;

/// The recorder's probe.
struct Probe;

impl WebSocketHandler for Probe {
    fn after_connection_established(&self, _: &Arc<WsSession>) -> Result<(), String> {
        Ok(())
    }

    fn handle_text_message(&self, session: &Arc<WsSession>, payload: &str) -> Result<(), String> {
        let r = match payload {
            "close" => session.close(&CloseStatus::POLICY_VIOLATION.with_reason("too many connections")),
            "big" => session.send_text(&"x".repeat(20000)),
            "uni" => session.send_text(&"\u{20ac}".repeat(3000)),
            _ => session.send_text(&format!("echo:{payload}")),
        };
        r.map_err(|e| e.to_string())
    }

    fn after_connection_closed(&self, _: &Arc<WsSession>, _: &CloseStatus) {}
}

fn server() -> SocketAddr {
    let mut site = Site::new();
    let same_origin =
        |req: &Request, res: &mut Response, _: &mut Attributes| same_origin::before_handshake(req, res, &|_: &str| {});
    let interceptors: Vec<Box<dyn HandshakeInterceptor>> = vec![Box::new(same_origin)];
    site.websocket("/api/ws", Endpoint::new(interceptors, Arc::new(Probe))).unwrap();
    let server = Server::bind("127.0.0.1:0", site).unwrap();
    let addr = server.local_addr().unwrap();
    std::thread::spawn(move || server.run());
    addr
}

fn run(script: &str, addr: SocketAddr) -> String {
    let mut out = String::new();
    let mut socket: Option<TcpStream> = None;
    for line in script.lines().filter(|l| !l.is_empty()) {
        out.push_str(line);
        out.push('\n');
        if line.starts_with("case ") {
            let s = TcpStream::connect(addr).unwrap();
            s.set_read_timeout(Some(Duration::from_millis(QUIET_MS))).unwrap();
            socket = Some(s);
        } else if let Some(bytes) = line.strip_prefix("send ") {
            socket.as_mut().unwrap().write_all(&unescape(bytes)).unwrap();
        } else if line == "shut" {
            socket.as_ref().unwrap().shutdown(Shutdown::Write).unwrap();
        } else if line == "read" {
            let s = socket.as_mut().unwrap();
            let mut got = Vec::new();
            let mut closed = false;
            let mut buf = vec![0u8; 65536];
            loop {
                match s.read(&mut buf) {
                    Ok(0) => {
                        closed = true;
                        break;
                    }
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                    Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                        break;
                    }
                    Err(_) => {
                        closed = true;
                        break;
                    }
                }
            }
            if !got.is_empty() {
                out.push_str(&format!("< {}\n", escape(&got)));
            }
            if closed {
                out.push_str("= closed\n");
            }
        } else {
            panic!("script line {line}");
        }
    }
    out
}

fn unescape(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' {
            out.push(b[i]);
            i += 1;
            continue;
        }
        match b[i + 1] {
            b'r' => out.push(b'\r'),
            b'n' => out.push(b'\n'),
            b'\\' => out.push(b'\\'),
            b'x' => {
                out.push(u8::from_str_radix(&s[i + 2..i + 4], 16).unwrap());
                i += 2;
            }
            e => panic!("escape \\{}", e as char),
        }
        i += 2;
    }
    out
}

fn escape(b: &[u8]) -> String {
    let mut s = String::new();
    for &c in b {
        match c {
            b'\\' => s.push_str("\\\\"),
            b'\r' => s.push_str("\\r"),
            b'\n' => s.push_str("\\n"),
            0x20..0x7f => s.push(c as char),
            _ => s.push_str(&format!("\\x{c:02X}")),
        }
    }
    s
}

fn masked(s: &str) -> String {
    let date = Regex::new(r"\\r\\nDate: [^\\]*\\r\\n").unwrap();
    let timestamp = Regex::new(r#"\{"timestamp":"[^"]*""#).unwrap();
    let s = date.replace_all(s, "\\r\\nDate: …\\r\\n");
    timestamp.replace_all(&s, "{\"timestamp\":\"…\"").into_owned()
}

#[test]
fn the_endpoint_answers_on_the_wire_as_spring_boot_and_tomcat_do() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let script = std::fs::read_to_string(dir.join("live_map_ws.script")).unwrap();
    let pairs = std::fs::read_to_string(dir.join("live_map_ws.pairs")).unwrap();
    let got = masked(&run(&script, server()));
    let want = masked(&pairs);
    let cases = |s: &str| -> Vec<String> { s.split("case ").map(str::to_string).collect() };
    let failures: Vec<String> = cases(&want)
        .into_iter()
        .zip(cases(&got))
        .filter(|(w, g)| w != g)
        .map(|(w, g)| format!("want:\n{}\ngot:\n{}", trim(&w), trim(&g)))
        .collect();
    assert!(failures.is_empty(), "{} cases differ:\n{}", failures.len(), failures.join("\n"));
    assert_eq!(want, got);
}

fn trim(s: &str) -> String {
    s.lines()
        .map(|l| if l.len() > 300 { format!("{}… ({} chars)", &l[..300], l.len()) } else { l.to_string() })
        .collect::<Vec<_>>()
        .join("\n")
}
