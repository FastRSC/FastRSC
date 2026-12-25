//! The realms' live routes' exchanges, as a recording: a fixed realm scene (the worlds' feeds, the clock, the shots'
//! random) and the requests made of it, each answer written down byte for byte.

#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};

use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::{Node, Value};
use fastrsc_map::row::COLUMNS;
use sha2::{Digest, Sha256};

/// The clock every card is drawn by: frame [`FRAME`] of the realms' clock, 1234 ms in.
pub const NOW_MS: i64 = 1_798_106_401_234;
pub const FRAME: i64 = NOW_MS / 5000;
/// The shots' random's seed.
pub const SEED: i64 = 7;

const LOOK: &str = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";

fn hello(world: i32, name: &str) -> String {
    let columns = Value::Array(COLUMNS.iter().map(|c| Value::str(*c)).collect()).to_json();
    format!(
        "{{\"e\":\"hello\",\"d\":{{\"world\":{world},\"realm\":\"kimchi\",\"name\":\"{name}\",\"interval\":1,\
         \"tickMs\":640,\"columns\":{columns}}}}}"
    )
}

/// World 1001 live with a crowd, world 1002 heard from but not yet ticking, world 1 never heard from.
pub fn feed(w: &mut FeedWorld) {
    let player = |key: i64, x: i64, z: i64, dir: i64, flags: i64| {
        format!("[{key},0,{x},{z},\"P{key}\",{dir},null,10,10,3,\"{LOOK}\",null,null,null,null,null,null,null,{flags}]")
    };
    match w.number() {
        1001 => {
            w.apply_json(&Node::parse(&hello(1001, "Kimchi 1")).expect("JSON"), NOW_MS - 9000).expect("the hello");
            let players = [
                player(1, 137, 508, 0, 0),
                player(2, 146, 511, 4, 0),
                player(3, 150, 506, 0, 0),
                player(4, 141, 509, 0, 0),
                player(5, 149, 508, 5, 4),
            ]
            .join(",");
            for (tick, at) in [(10, NOW_MS - 3640), (11, NOW_MS - 3000)] {
                let body = if tick == 10 {
                    format!(
                        "\"full\":true,\"players\":{{\"u\":[{players}]}},\"npcs\":{{\"u\":[[100,11,144,510,null,2]]}},\
                         \"ground\":{{\"u\":[[200,10,139,507,null,null,null,null,null,null,null,null,null,null,null,\
                         null,null,null,32,5]]}}"
                    )
                } else {
                    "\"players\":{\"p\":[[2,2,147]]}".to_string()
                };
                let tick = format!(
                    "{{\"e\":\"tick\",\"d\":{{\"tick\":{tick},{body},\"ticks\":[[{tick},1500,0,null,5],[{},2100,0,null,5]]}}}}",
                    tick - 1
                );
                w.apply_json(&Node::parse(&tick).expect("JSON"), at).expect("the tick");
            }
        }
        1002 => {
            w.apply_json(&Node::parse(&hello(1002, "Kimchi 2")).expect("JSON"), NOW_MS - 9000).expect("the hello");
        }
        _ => {}
    }
}

/// The requests, in order, each on a connection of its own.
pub fn requests() -> Vec<String> {
    let get = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    let n = FRAME;
    let mut out = vec![
        get("/api/worlds"),
        get("/api/realms/players"),
        get("/api/realms/players"),
        get(&format!("/api/realms/kimchi/card3d/{n}.jpg")),
        get(&format!("/api/realms/kimchi/card3d/{}.jpg", n + 1)),
        get(&format!("/api/realms/kimchi/card3d/{}.jpg", n - 1)),
        get(&format!("/api/realms/kimchi/card3d/{n}.jpg")),
        get(&format!("/api/realms/kimchi/card3d/{}.jpg", n + 2)),
        get(&format!("/api/realms/kimchi/card3d/{}.jpg", n - 2)),
        get(&format!("/api/realms/radium/card3d/{n}.jpg")),
        get(&format!("/api/realms/nowhere/card3d/{n}.jpg")),
        get("/api/realms/kimchi/card3d/abc.jpg"),
        get(&format!("/api/realms/kimchi/card.jpg?v={n}")),
        get("/api/realms/kimchi/card.jpg"),
        get(&format!("/api/realms/kimchi/card.jpg?v={}", n - 50)),
        get("/api/realms/kimchi/card.jpg?v="),
        get("/api/realms/kimchi/card.jpg?v=x"),
        get("/api/realms/radium/card.jpg"),
        get("/api/realms/nowhere/card.jpg"),
        "HEAD /api/worlds HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n".to_string(),
        "POST /api/worlds HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\
         Connection: close\r\n\r\n{}"
            .to_string(),
        "POST /api/worlds HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
        "OPTIONS /api/realms/players HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n".to_string(),
        get("/api/worlds"),
    ];
    // A keep-alive connection's two requests.
    out.push(
        "GET /api/worlds HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\nGET /api/realms/players HTTP/1.1\r\nHost: \
         127.0.0.1\r\nConnection: close\r\n\r\n"
            .to_string(),
    );
    out
}

/// `request` sent on a connection of its own, and everything the site sent back until it closed it.
pub fn exchange(addr: SocketAddr, request: &str) -> Vec<u8> {
    let mut s = TcpStream::connect(addr).expect("connect");
    s.write_all(request.as_bytes()).expect("the request");
    let mut out = Vec::new();
    s.read_to_end(&mut out).expect("the answer");
    out
}

/// The exchanges as lines: `> <request>`, `< <response>`, escaped as WebWireRecorder escapes them.
pub fn record(addr: SocketAddr) -> String {
    let mut out = String::new();
    for r in requests() {
        let answer = exchange(addr, &r);
        out.push_str("> ");
        out.push_str(&escape(r.as_bytes()));
        out.push('\n');
        out.push_str("< ");
        out.push_str(&escape(&answer));
        out.push('\n');
    }
    out
}

pub fn escape(b: &[u8]) -> String {
    let mut out = String::new();
    for &c in b {
        match c {
            b'\r' => out.push_str("\\r"),
            b'\n' => out.push_str("\\n"),
            b'\t' => out.push_str("\\t"),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7E => out.push(c as char),
            _ => out.push_str(&format!("\\x{c:02x}")),
        }
    }
    out
}

/// A recording with what changes from run to run masked: each `Date` header's value and each error's `timestamp`;
/// and each JPEG's body, as escaped, by its SHA-256 and length.
pub fn masked(pairs: &str) -> String {
    let mut out = String::new();
    for line in pairs.lines() {
        let line = mask(&mask(line, "\\r\\nDate: ", "\\r\\n"), "\"timestamp\":\"", "\"");
        const JPEG: &str = "\\r\\nContent-Type: image/jpeg\\r\\n";
        const BODY: &str = "\\r\\n\\r\\n";
        match (line.find(JPEG), line.find(BODY)) {
            (Some(j), Some(b)) if line.starts_with("< ") && j < b => {
                let body = &line[b + BODY.len()..];
                let digest: String = Sha256::digest(body.as_bytes()).iter().map(|x| format!("{x:02x}")).collect();
                out.push_str(&line[..b + BODY.len()]);
                out.push_str(&format!("<jpeg sha256={digest} escaped={}>", body.len()));
            }
            _ => out.push_str(&line),
        }
        out.push('\n');
    }
    out
}

/// `line` with the text between each `from` and the next `to` after it masked.
fn mask(line: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(from) {
        let start = at + from.len();
        out.push_str(&rest[..start]);
        out.push_str("<masked>");
        let end = rest[start..].find(to).map_or(rest.len(), |e| start + e);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}
