//! The tunnel's surroundings for the tests that run it: a stand-in website and a stand-in world JVM's bot transport.

#![allow(dead_code)]

use fastrsc_cli::botlink::link;
use fastrsc_cli::botlink::wire::{self, In, Out};
use fastrsc_cli::characters::Characters;
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::store::Machine;
use fastrsc_cli::token::MachineToken;
use fastrsc_cli::tunnel::{self, Tunnel};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

pub const WAIT: Duration = Duration::from_secs(10);

/// The website: the realm Kimchi, its world 1 on `link`, and the user's characters Wren and Robin in it; while down,
/// every request answered 503.
pub struct Site {
    pub url: String,
    up: Arc<AtomicBool>,
    worlds_reads: Arc<AtomicUsize>,
}

impl Site {
    pub fn start(link: String) -> Site {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        let up = Arc::new(AtomicBool::new(true));
        let worlds_reads = Arc::new(AtomicUsize::new(0));
        let (is_up, reads) = (up.clone(), worlds_reads.clone());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let (link, is_up, reads) = (link.clone(), is_up.clone(), reads.clone());
                std::thread::spawn(move || {
                    let _ = s.set_read_timeout(Some(WAIT));
                    let mut head = Vec::new();
                    let mut b = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
                        head.push(b[0]);
                    }
                    let head = String::from_utf8_lossy(&head).to_string();
                    let path = head.split(' ').nth(1).unwrap_or("").to_string();
                    if path == "/api/worlds" {
                        reads.fetch_add(1, Ordering::SeqCst);
                    }
                    let (status, body) = if !is_up.load(Ordering::SeqCst) {
                        ("503 Service Unavailable", r#"{"error":"unavailable","message":"restarting"}"#.to_string())
                    } else {
                        ("200 OK", Site::body(&path, &link))
                    };
                    let _ = s.write_all(
                        format!(
                            "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            status,
                            body.len(),
                            body
                        )
                        .as_bytes(),
                    );
                });
            }
        });
        Site { url, up, worlds_reads }
    }

    fn body(path: &str, link: &str) -> String {
        match path {
            "/api/site" => r#"{"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false}]}"#.into(),
            "/api/worlds" => r#"[{"world":1,"realm":"kimchi","name":"1","live":true,"players":3,"full":false}]"#.into(),
            "/api/launcher/me" => format!(
                r#"{{"user":{{"label":"wren","name":"Wren"}},"session":{{"id":1,"kind":"launcher","label":"pc"}},"characters":[{{"id":1,"account":"Wren","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null}},{{"id":2,"account":"Robin","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null}}],"worlds":[{{"world":1,"realm":"kimchi","players":3,"full":false,"link":"{}"}}]}}"#,
                link
            ),
            _ => r#"{"error":"not_found","message":"no"}"#.to_string(),
        }
    }

    pub fn set_up(&self, up: bool) {
        self.up.store(up, Ordering::SeqCst);
    }

    /// Whether it is up, to set from elsewhere.
    pub fn up(&self) -> Arc<AtomicBool> {
        self.up.clone()
    }

    /// The requests for the worlds so far: one a read of the website.
    pub fn worlds_reads(&self) -> usize {
        self.worlds_reads.load(Ordering::SeqCst)
    }
}

/// The launcher's tunnel on the website at `site`, its machine token in `dir`, signed in as `session` says; and the
/// token. Its log lines go to stderr and to `lines`.
pub fn tunnel(
    site: &str,
    dir: &std::path::Path,
    session: Arc<Mutex<Option<Machine>>>,
    lines: Arc<Mutex<Vec<String>>>,
) -> (Arc<Tunnel>, String) {
    let token = Arc::new(MachineToken::load(&dir.join(".token")).unwrap());
    let log: link::Log = Arc::new(move |l: &str| {
        eprintln!("tunnel: {}", l);
        lines.lock().unwrap().push(l.to_string());
    });
    let t = Tunnel::new(
        Arc::new(SiteApi::new(site, &format!("{}/release/", site), None)),
        session,
        token.clone(),
        Characters::new(dir),
        log.clone(),
        tunnel::link_options(log),
        "127.0.0.1".parse().unwrap(),
    );
    (t, token.token())
}

pub fn machine(site: &str) -> Machine {
    Machine { site: site.to_string(), token: "session-token".into(), label: "pc".into() }
}

/// A port nothing listens on now.
pub fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// What the stand-in world saw: a link connected, a channel opened (reattach only or not), a client's frame, a CLOSE.
#[derive(Debug, Clone, PartialEq)]
pub enum Seen {
    Hello(usize),
    Open { link: usize, user: String, reattach: bool },
    Data { link: usize, user: String, bytes: Vec<u8> },
    Close { link: usize, user: String },
}

/// A world JVM's bot transport, uncompressed: WELCOME with `CONFIGS`, every OPEN answered OK, every client frame
/// answered `00 03 42`.
pub struct World {
    pub port: u16,
    seen: mpsc::UnboundedReceiver<Seen>,
    /// Each link's sender and its channels' users, by id.
    links: Arc<Mutex<Vec<(mpsc::UnboundedSender<Vec<u8>>, HashMap<i32, String>)>>>,
}

pub const ANSWER: [u8; 3] = [0, 3, 0x42];
/// The configs frame WELCOME carries: its length, a body, the world's RSA exponent and modulus, two bytes after.
pub const CONFIGS: &[u8] = b"\x00\x12x\n65537\n12345\nab";

impl World {
    pub async fn start() -> World {
        World::start_on(0).await
    }

    pub async fn start_on(port: u16) -> World {
        let l = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, seen) = mpsc::unbounded_channel();
        let links: Arc<Mutex<Vec<(mpsc::UnboundedSender<Vec<u8>>, HashMap<i32, String>)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let all = links.clone();
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                let (out_tx, out_rx) = mpsc::unbounded_channel();
                let n = {
                    let mut l = all.lock().unwrap();
                    l.push((out_tx.clone(), HashMap::new()));
                    l.len() - 1
                };
                tokio::spawn(World::serve(s, n, tx.clone(), out_tx, out_rx, all.clone()));
            }
        });
        World { port, seen, links }
    }

    async fn serve(
        s: TcpStream,
        n: usize,
        seen: mpsc::UnboundedSender<Seen>,
        out: mpsc::UnboundedSender<Vec<u8>>,
        mut out_rx: mpsc::UnboundedReceiver<Vec<u8>>,
        links: Arc<Mutex<Vec<(mpsc::UnboundedSender<Vec<u8>>, HashMap<i32, String>)>>>,
    ) {
        let (mut r, mut w) = s.into_split();
        tokio::spawn(async move {
            while let Some(b) = out_rx.recv().await {
                if w.write_all(&b).await.is_err() {
                    return;
                }
            }
        });
        let mut preamble = [0u8; 5];
        if r.read_exact(&mut preamble).await.is_err() {
            return;
        }
        let mut reader = wire::Reader::new(wire::MAX_FRAME);
        let mut buf = vec![0u8; 16384];
        let user = |id: i32| links.lock().unwrap()[n].1.get(&id).cloned().unwrap_or_default();
        loop {
            let got = match r.read(&mut buf).await {
                Ok(0) | Err(_) => return,
                Ok(g) => g,
            };
            let _ = reader.feed(&buf[..got], &mut |f, _| {
                if f.data() {
                    let _ = seen.send(Seen::Data { link: n, user: user(f.channel()), bytes: f.payload.clone() });
                    let _ = out.send(wire::frame(wire::data_head(f.channel()), &ANSWER));
                    return Ok(());
                }
                let mut i = In::new(&f.payload);
                match f.kind() {
                    wire::HELLO => {
                        let _ = seen.send(Seen::Hello(n));
                        let welcome = Out::new()
                            .uv(wire::PROTOCOL as u64)
                            .uv(0)
                            .str("kimchi")
                            .uv(1)
                            .uv(1)
                            .uv(64)
                            .uv(65536)
                            .uv(4)
                            .uv(5)
                            .uv(30)
                            .bytes(CONFIGS)
                            .control(wire::WELCOME);
                        let _ = out.send(welcome);
                    }
                    wire::OPEN => {
                        let id = i.uv_int(i32::MAX)?;
                        let _world = i.uv()?;
                        let _version = i.uv()?;
                        let name = i.str(i32::MAX)?;
                        let _uid = i.i64()?;
                        let _limits = i.bytes(i32::MAX)?;
                        let reattach = i.remaining() > 0 && i.uv()? & wire::REATTACH_ONLY != 0;
                        links.lock().unwrap()[n].1.insert(id, name.clone());
                        let _ = seen.send(Seen::Open { link: n, user: name, reattach });
                        let _ = out.send(Out::new().uv(id as u64).u8(0).u8(0).uv(0).control(wire::OPENED));
                    }
                    wire::CLOSE => {
                        let id = i.uv_int(i32::MAX)?;
                        let _ = seen.send(Seen::Close { link: n, user: user(id) });
                        let _ = out.send(Out::new().uv(id as u64).u8(wire::ANSWER).control(wire::CLOSED));
                    }
                    wire::PING => {
                        let nonce = i.uv()?;
                        let _ = out.send(Out::new().uv(nonce).control(wire::PONG));
                    }
                    _ => {}
                }
                Ok(())
            });
        }
    }

    /// The next thing seen that `want` takes, the others passed over.
    pub async fn until(&mut self, what: &str, want: impl Fn(&Seen) -> bool) -> Seen {
        let got = tokio::time::timeout(WAIT, async {
            loop {
                match self.seen.recv().await {
                    Some(s) if want(&s) => return s,
                    Some(_) => {}
                    None => panic!("the world ended"),
                }
            }
        })
        .await;
        got.unwrap_or_else(|_| panic!("the world never saw {}", what))
    }

    /// `bytes` as DATA on `user`'s channel of the newest link.
    pub fn send_to(&self, user: &str, bytes: &[u8]) {
        let l = self.links.lock().unwrap();
        let (out, channels) = l.last().expect("a link");
        let id = channels.iter().find(|(_, u)| u.as_str() == user).map(|(id, _)| *id).expect("the user's channel");
        let _ = out.send(wire::frame(wire::data_head(id), bytes));
    }

    /// A control frame of `kind` on the newest link.
    pub fn send_control(&self, kind: u64, payload: &[u8]) {
        let l = self.links.lock().unwrap();
        let _ = l.last().expect("a link").0.send(wire::frame(kind * 2 + 1, payload));
    }

    pub fn links(&self) -> usize {
        self.links.lock().unwrap().len()
    }
}
