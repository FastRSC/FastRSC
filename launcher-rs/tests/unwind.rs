//! A panic ends only what it happened in: a client's session (its reading, or the world's bytes for it on the link's
//! reader) closes that client and its channel while the other clients go on, and a link's task that panics is a lost
//! link whose channels reattach on another. The tunnel runs in the test, against a stand-in website and a stand-in world
//! JVM's bot transport; the panics come from the test hooks `session::PANIC_ON` and `link::PANIC_ON`.

use fastrsc_cli::botlink::link;
use fastrsc_cli::botlink::wire::{self, In, Out};
use fastrsc_cli::characters::Characters;
use fastrsc_cli::prelogin::channel_frames;
use fastrsc_cli::prelogin::codes;
use fastrsc_cli::prelogin::frame_reader::Head;
use fastrsc_cli::site::SiteApi;
use fastrsc_cli::store::Machine;
use fastrsc_cli::token::MachineToken;
use fastrsc_cli::tunnel::{self, Tunnel, session};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

const SESSION_PANIC: &[u8] = b"panic-this-session";
const LINK_PANIC: &[u8] = b"panic-this-link";
const LINK_PANIC_KIND: u64 = 40;
const WAIT: Duration = Duration::from_secs(10);

fn hooks() {
    let _ = session::PANIC_ON.set(|b| b.windows(SESSION_PANIC.len()).any(|w| w == SESSION_PANIC));
    let _ = link::PANIC_ON.set(|kind, b| kind == LINK_PANIC_KIND && b == LINK_PANIC);
}

/// The website: the realm, its world on `link`, and the user's characters Wren and Robin in it.
fn site(link: String) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let link = link.clone();
            std::thread::spawn(move || {
                let _ = s.set_read_timeout(Some(WAIT));
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
                    head.push(b[0]);
                }
                let head = String::from_utf8_lossy(&head).to_string();
                let path = head.split(' ').nth(1).unwrap_or("").to_string();
                let body = match path.as_str() {
                    "/api/site" => {
                        r#"{"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false}]}"#.into()
                    }
                    "/api/worlds" => {
                        r#"[{"world":1,"realm":"kimchi","name":"1","live":true,"players":3,"full":false}]"#.into()
                    }
                    "/api/launcher/me" => format!(
                        r#"{{"user":{{"label":"wren","name":"Wren"}},"session":{{"id":1,"kind":"launcher","label":"pc"}},"characters":[{{"id":1,"account":"Wren","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null}},{{"id":2,"account":"Robin","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null}}],"worlds":[{{"world":1,"realm":"kimchi","players":3,"full":false,"link":"{}"}}]}}"#,
                        link
                    ),
                    _ => r#"{"error":"not_found","message":"no"}"#.to_string(),
                };
                let _ = s.write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .as_bytes(),
                );
            });
        }
    });
    url
}

/// What the stand-in world saw: a link connected, a channel opened (reattach only or not), a client's frame, a CLOSE.
#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Hello(usize),
    Open { link: usize, user: String, reattach: bool },
    Data { link: usize, user: String, bytes: Vec<u8> },
    Close { link: usize, user: String },
}

/// A world JVM's bot transport, uncompressed: every OPEN answered OK, every client frame answered `00 03 42`.
struct World {
    port: u16,
    seen: mpsc::UnboundedReceiver<Seen>,
    /// Each link's sender and its channels' users, by id.
    links: Arc<Mutex<Vec<(mpsc::UnboundedSender<Vec<u8>>, HashMap<i32, String>)>>>,
}

const ANSWER: [u8; 3] = [0, 3, 0x42];

impl World {
    async fn start() -> World {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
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
                            .bytes(&[])
                            .control(wire::WELCOME);
                        let _ = out.send(welcome);
                    }
                    wire::OPEN => {
                        let id = i.uv_int()?;
                        let _world = i.uv()?;
                        let _version = i.uv()?;
                        let name = i.str()?;
                        let _uid = i.i64()?;
                        let _limits = i.bytes()?;
                        let reattach = i.remaining() > 0 && i.uv()? & wire::REATTACH_ONLY != 0;
                        links.lock().unwrap()[n].1.insert(id, name.clone());
                        let _ = seen.send(Seen::Open { link: n, user: name, reattach });
                        let _ = out.send(Out::new().uv(id as u64).u8(0).u8(0).uv(0).control(wire::OPENED));
                    }
                    wire::CLOSE => {
                        let id = i.uv_int()?;
                        let _ = seen.send(Seen::Close { link: n, user: user(id) });
                        let _ = out.send(Out::new().uv(id as u64).u8(wire::CLOSED_ANSWER).control(wire::CLOSED));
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
    async fn until(&mut self, what: &str, want: impl Fn(&Seen) -> bool) -> Seen {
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
    fn send_to(&self, user: &str, bytes: &[u8]) {
        let l = self.links.lock().unwrap();
        let (out, channels) = l.last().expect("a link");
        let id = channels.iter().find(|(_, u)| u.as_str() == user).map(|(id, _)| *id).expect("the user's channel");
        let _ = out.send(wire::frame(wire::data_head(id), bytes));
    }

    /// A control frame of `kind` on the newest link.
    fn send_control(&self, kind: u64, payload: &[u8]) {
        let l = self.links.lock().unwrap();
        let _ = l.last().expect("a link").0.send(wire::frame(kind * 2 + 1, payload));
    }

    fn links(&self) -> usize {
        self.links.lock().unwrap().len()
    }
}

struct Fixture {
    world: World,
    tunnel: Arc<Tunnel>,
    port: u16,
    token: String,
    dir: std::path::PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn fixture(name: &str) -> Fixture {
    hooks();
    let world = World::start().await;
    let site = site(format!("tcp://127.0.0.1:{}", world.port));
    let dir = std::env::temp_dir().join(format!("fastrsc-unwind-{}-{}", name, std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let token = Arc::new(MachineToken::load(&dir.join(".token")).unwrap());
    let machine = Machine { site: site.clone(), token: "session-token".into(), label: "pc".into() };
    let log: link::Log = Arc::new(|l: &str| eprintln!("tunnel: {}", l));
    let tunnel = Tunnel::new(
        Arc::new(SiteApi::new(&site, &format!("{}/release/", site), None)),
        Arc::new(Mutex::new(Some(machine))),
        token.clone(),
        Characters::new(&dir),
        log.clone(),
        tunnel::link_options(log),
        "127.0.0.1".parse().unwrap(),
    );
    tunnel.refresh().await.expect("the website read");
    assert!(tunnel.listen(&[("kimchi".to_string(), 0)]).is_empty(), "the port bound");
    let port = tunnel.ports()[0].1;
    Fixture { world, tunnel, port, token: token.token(), dir }
}

/// A custom client's login, `user` with the machine token: its connection, once its answer is read.
async fn login(f: &mut Fixture, user: &str) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", f.port)).await.unwrap();
    let mut p = vec![0u8];
    p.extend_from_slice(&10001i32.to_be_bytes());
    p.extend_from_slice(format!("{}\n{}\n", user, f.token).as_bytes());
    p.extend_from_slice(&7i64.to_be_bytes());
    s.write_all(&channel_frames::encode(0, &p, Head::U16)).await.unwrap();
    let mut code = [0u8; 1];
    tokio::time::timeout(WAIT, s.read_exact(&mut code)).await.expect("an answer").expect("an answer");
    assert_eq!(code[0], 0, "{} logged in", user);
    f.world.until("the open", |s| matches!(s, Seen::Open { user: u, .. } if u == user)).await;
    s
}

/// A frame of the client's to the world and the world's answer back.
async fn exchange(f: &mut Fixture, s: &mut TcpStream, user: &str) {
    let frame = channel_frames::encode(7, &[1], Head::U16);
    s.write_all(&frame).await.unwrap();
    let seen = f.world.until("the client's frame", |s| matches!(s, Seen::Data { user: u, .. } if u == user)).await;
    let Seen::Data { bytes, .. } = seen else { unreachable!() };
    assert_eq!(bytes, frame, "{}'s frame as sent", user);
    let mut back = [0u8; 3];
    tokio::time::timeout(WAIT, s.read_exact(&mut back)).await.expect("the answer").expect("the answer");
    assert_eq!(back, ANSWER, "the world's answer to {}", user);
}

/// The client's connection closed by the launcher, whatever it was still sent.
async fn closed(s: &mut TcpStream) {
    let mut b = [0u8; 256];
    let r = tokio::time::timeout(WAIT, async {
        loop {
            match s.read(&mut b).await {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
        }
    })
    .await;
    assert!(r.is_ok(), "the connection was closed");
}

#[tokio::test]
async fn a_session_that_panics_reading_its_client_ends_alone() {
    let mut f = fixture("client").await;
    let mut wren = login(&mut f, "Wren").await;
    let mut robin = login(&mut f, "Robin").await;
    exchange(&mut f, &mut wren, "Wren").await;
    exchange(&mut f, &mut robin, "Robin").await;
    wren.write_all(&channel_frames::encode(7, SESSION_PANIC, Head::U16)).await.unwrap();
    closed(&mut wren).await;
    f.world.until("Wren's channel closed", |s| matches!(s, Seen::Close { user, .. } if user == "Wren")).await;
    exchange(&mut f, &mut robin, "Robin").await;
    assert_eq!(f.world.links(), 1, "the link kept");
    assert_eq!(f.tunnel.games(), 1, "Wren's connection let go");
    let mut again = login(&mut f, "Wren").await;
    exchange(&mut f, &mut again, "Wren").await;
}

#[tokio::test]
async fn a_session_that_panics_on_its_worlds_bytes_ends_alone() {
    let mut f = fixture("world").await;
    let mut wren = login(&mut f, "Wren").await;
    let mut robin = login(&mut f, "Robin").await;
    exchange(&mut f, &mut wren, "Wren").await;
    f.world.send_to("Wren", SESSION_PANIC);
    closed(&mut wren).await;
    f.world.until("Wren's channel closed", |s| matches!(s, Seen::Close { user, .. } if user == "Wren")).await;
    exchange(&mut f, &mut robin, "Robin").await;
    assert_eq!(f.world.links(), 1, "the link kept");
    assert_eq!(f.tunnel.games(), 1, "Wren's connection let go");
}

#[tokio::test]
async fn a_link_whose_task_panics_is_lost_and_its_channels_reattach() {
    let mut f = fixture("link").await;
    let mut wren = login(&mut f, "Wren").await;
    let mut robin = login(&mut f, "Robin").await;
    exchange(&mut f, &mut wren, "Wren").await;
    f.world.send_control(LINK_PANIC_KIND, LINK_PANIC);
    f.world.until("a second link", |s| *s == Seen::Hello(1)).await;
    for user in ["Wren", "Robin"] {
        f.world
            .until("a reattach", |s| matches!(s, Seen::Open { link: 1, user: u, reattach: true } if u == user))
            .await;
    }
    exchange(&mut f, &mut wren, "Wren").await;
    exchange(&mut f, &mut robin, "Robin").await;
    assert_eq!(f.tunnel.games(), 2, "both clients kept");
}

/// The username hash of `name`, as an authentic client sends it.
fn hash(name: &str) -> i64 {
    let mut h = 0i64;
    for c in name.to_ascii_lowercase().chars() {
        h = h * 37
            + match c {
                'a'..='z' => c as i64 - 'a' as i64 + 1,
                '0'..='9' => c as i64 - '0' as i64 + 27,
                _ => 0,
            };
    }
    h
}

#[tokio::test]
async fn a_login_of_the_oldest_layout_naming_an_isaac_familys_version_is_refused() {
    let mut f = fixture("rev69").await;
    // Version 69's layout, its protocol field naming 235: the token right and the character the user's.
    let h = hash("Wren");
    let mut p = vec![0u8, 0, 69];
    p.extend_from_slice(&((h >> 32) as u16).to_be_bytes());
    p.extend_from_slice(&(h as u32).to_be_bytes());
    p.extend_from_slice(f.token.as_bytes());
    p.extend_from_slice(&235u16.to_be_bytes());
    p.extend_from_slice(&[0; 8]);
    assert_eq!(p.len(), 39);
    let mut s = TcpStream::connect(("127.0.0.1", f.port)).await.unwrap();
    s.write_all(&channel_frames::encode(0, &p, Head::One)).await.unwrap();
    let mut got = Vec::new();
    tokio::time::timeout(WAIT, s.read_to_end(&mut got)).await.expect("closed").expect("read");
    assert_eq!(got, vec![0, 0, codes::CLIENT_UPDATED as u8], "refused, as a version of no family is");
    let mut robin = login(&mut f, "Robin").await;
    exchange(&mut f, &mut robin, "Robin").await;
}

#[test]
fn a_receiver_that_panics_closes_its_channel_and_the_link_reads_on() {
    let opened = |id: u64| Out::new().uv(id).u8(0).u8(0).uv(0).control(wire::OPENED);
    let mut b = Vec::new();
    b.extend_from_slice(&opened(0));
    b.extend_from_slice(&opened(1));
    b.extend_from_slice(&wire::frame(wire::data_head(0), b"boom"));
    b.extend_from_slice(&wire::frame(wire::data_head(1), b"fine"));
    b.extend_from_slice(&wire::frame(wire::data_head(0), b"after"));
    let got = Arc::new(Mutex::new(Vec::<Vec<u8>>::new()));
    let g = got.clone();
    let receiver: link::Receiver = Arc::new(move |d: &[u8]| {
        if d == b"boom" {
            panic!("a receiver's panic");
        }
        g.lock().unwrap().push(d.to_vec());
        Ok(())
    });
    assert!(link::feed_detached(&[&b], false, &[0, 1], Some(receiver)).is_ok(), "the link read on");
    assert_eq!(*got.lock().unwrap(), vec![b"fine".to_vec()], "channel 0 ended, channel 1 kept");
}
