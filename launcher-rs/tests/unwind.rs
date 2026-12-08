//! A panic ends only what it happened in: a client's session (its reading, or the world's bytes for it on the link's
//! reader) closes that client and its channel while the other clients go on, and a link's task that panics is a lost
//! link whose channels reattach on another. The tunnel runs in the test, against a stand-in website and a stand-in world
//! JVM's bot transport; the panics come from the test hooks `session::PANIC_ON` and `link::PANIC_ON`.

mod common;
use common::stand_in::*;
use fastrsc_cli::botlink::link;
use fastrsc_cli::botlink::wire::{self, Out};
use fastrsc_cli::prelogin::channel_frames;
use fastrsc_cli::prelogin::codes;
use fastrsc_cli::prelogin::frame_reader::Head;
use fastrsc_cli::tunnel::{Tunnel, session};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const SESSION_PANIC: &[u8] = b"panic-this-session";
const LINK_PANIC: &[u8] = b"panic-this-link";
const LINK_PANIC_KIND: u64 = 40;

fn hooks() {
    let _ = session::PANIC_ON.set(|b| b.windows(SESSION_PANIC.len()).any(|w| w == SESSION_PANIC));
    let _ = link::PANIC_ON.set(|kind, b| kind == LINK_PANIC_KIND && b == LINK_PANIC);
}

struct Fixture {
    world: World,
    _site: Site,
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
    let site = Site::start(format!("tcp://127.0.0.1:{}", world.port));
    let dir = std::env::temp_dir().join(format!("fastrsc-unwind-{}-{}", name, std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (tunnel, token) =
        tunnel(&site.url, &dir, Arc::new(Mutex::new(Some(machine(&site.url)))), Arc::new(Mutex::new(Vec::new())));
    tunnel.refresh().await.expect("the website read");
    assert!(tunnel.listen(&[("kimchi".to_string(), 0)]).is_empty(), "the port bound");
    let port = tunnel.ports()[0].1;
    Fixture { world, _site: site, tunnel, port, token, dir }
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
