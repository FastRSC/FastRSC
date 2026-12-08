//! A client's connection that needs what the launcher does not know yet waits for it: its realm's worlds the website
//! has not told since the sign-in, the website restarting, or its world's JVM restarting. It is answered once they are
//! there, and refused as before once the tunnel's wait has passed.

mod common;
use common::stand_in::*;
use fastrsc_cli::prelogin::channel_frames;
use fastrsc_cli::prelogin::codes;
use fastrsc_cli::prelogin::frame_reader::Head;
use fastrsc_cli::store::Machine;
use fastrsc_cli::tunnel::{self, Tunnel};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// How long the website or the world is away.
const AWAY: Duration = Duration::from_millis(700);
const CUSTOM: i32 = 10001;

struct Fixture {
    tunnel: Arc<Tunnel>,
    site: Site,
    session: Arc<Mutex<Option<Machine>>>,
    lines: Arc<Mutex<Vec<String>>>,
    port: u16,
    token: String,
    dir: std::path::PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The tunnel listening on Kimchi's port, the website read once, signed in or not, the world's JVM's link on `link`.
async fn fixture(name: &str, link: u16, signed_in: bool) -> Fixture {
    let site = Site::start(format!("tcp://127.0.0.1:{}", link));
    let dir = std::env::temp_dir().join(format!("fastrsc-waits-{}-{}", name, std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let session = Arc::new(Mutex::new(if signed_in { Some(machine(&site.url)) } else { None }));
    let lines = Arc::new(Mutex::new(Vec::new()));
    let (tunnel, token) = tunnel(&site.url, &dir, session.clone(), lines.clone());
    tunnel.refresh().await.expect("the website read");
    assert!(tunnel.listen(&[("kimchi".to_string(), 0)]).is_empty(), "the port bound");
    let port = tunnel.ports()[0].1;
    Fixture { tunnel, site, session, lines, port, token, dir }
}

impl Fixture {
    /// Signed in while the website is down, as when a sign-in's first read meets a restart: the realms and worlds
    /// known from the read signed out, the user's characters and their worlds' links not.
    fn signed_in_while_down(&self) {
        self.site.set_up(false);
        *self.session.lock().unwrap() = Some(machine(&self.site.url));
    }

    fn logged(&self, line: &str) -> bool {
        self.lines.lock().unwrap().iter().any(|l| l == line)
    }
}

/// The website up again after `AWAY`.
fn back_after(site: &Site) {
    let up = site.up();
    tokio::spawn(async move {
        tokio::time::sleep(AWAY).await;
        up.store(true, Ordering::SeqCst);
    });
}

/// The custom client's configs request, and all it is sent until the launcher closes the connection.
async fn configs(port: u16) -> Vec<u8> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    s.write_all(&channel_frames::encode(19, &[], Head::U16)).await.unwrap();
    let mut got = Vec::new();
    tokio::time::timeout(WAIT * 3, s.read_to_end(&mut got)).await.expect("closed").expect("read");
    got
}

/// The custom client's login of `user` with the machine token: its connection and the login's answer.
async fn login(f: &Fixture, user: &str) -> (TcpStream, u8) {
    let mut s = TcpStream::connect(("127.0.0.1", f.port)).await.unwrap();
    let mut p = vec![0u8];
    p.extend_from_slice(&CUSTOM.to_be_bytes());
    p.extend_from_slice(format!("{}\n{}\n", user, f.token).as_bytes());
    p.extend_from_slice(&7i64.to_be_bytes());
    s.write_all(&channel_frames::encode(0, &p, Head::U16)).await.unwrap();
    let mut code = [0u8; 1];
    tokio::time::timeout(WAIT * 3, s.read_exact(&mut code)).await.expect("an answer").expect("an answer");
    (s, code[0])
}

fn launcher_configs() -> Vec<u8> {
    let k = tunnel::launcher_keys();
    channel_frames::with_key(CONFIGS, &k.exponent, &k.modulus).unwrap()
}

#[tokio::test]
async fn configs_asked_for_before_the_website_tells_the_worlds_are_answered_once_it_does() {
    let world = World::start().await;
    let f = fixture("configs", world.port, false).await;
    f.signed_in_while_down();
    let before = f.site.worlds_reads();
    let started = Instant::now();
    let clients: Vec<_> = (0..12).map(|_| tokio::spawn(configs(f.port))).collect();
    back_after(&f.site);
    for c in clients {
        assert_eq!(c.await.unwrap(), launcher_configs(), "the realm's configs, the launcher's key in them");
    }
    assert!(started.elapsed() >= AWAY, "answered once the website was back");
    let reads = f.site.worlds_reads() - before;
    assert!(reads <= 6, "the clients waiting at once share the website's reads: {} reads", reads);
}

#[tokio::test]
async fn configs_whose_worlds_the_website_never_tells_are_refused_after_the_wait() {
    let world = World::start().await;
    let f = fixture("configs-deadline", world.port, false).await;
    f.tunnel.set_wait(AWAY);
    f.signed_in_while_down();
    let started = Instant::now();
    assert_eq!(configs(f.port).await, Vec::<u8>::new(), "the connection closed with no configs");
    assert!(started.elapsed() >= AWAY, "refused once the wait had passed, not before");
    assert!(f.logged("a client on kimchi's port: java.io.IOException: no world of kimchi is known"));
}

#[tokio::test]
async fn a_login_before_the_website_tells_the_users_characters_goes_in_once_it_does() {
    let mut world = World::start().await;
    let f = fixture("login", world.port, false).await;
    f.signed_in_while_down();
    let started = Instant::now();
    back_after(&f.site);
    let (_s, code) = login(&f, "Wren").await;
    assert_eq!(code, 0, "logged in");
    assert!(started.elapsed() >= AWAY, "answered once the website was back");
    world.until("the open", |s| matches!(s, Seen::Open { user, .. } if user == "Wren")).await;
}

#[tokio::test]
async fn a_login_while_its_worlds_jvm_is_down_goes_in_once_it_is_up() {
    let port = free_port();
    let f = fixture("jvm", port, true).await;
    let started = Instant::now();
    let up = tokio::spawn(async move {
        tokio::time::sleep(AWAY).await;
        World::start_on(port).await
    });
    let (_s, code) = login(&f, "Wren").await;
    assert_eq!(code, 0, "logged in");
    assert!(started.elapsed() >= AWAY, "answered once the JVM was up");
    let mut world = up.await.unwrap();
    world.until("the open", |s| matches!(s, Seen::Open { user, .. } if user == "Wren")).await;
}

#[tokio::test]
async fn a_login_whose_worlds_jvm_stays_down_is_refused_after_the_wait() {
    let f = fixture("jvm-deadline", free_port(), true).await;
    f.tunnel.set_wait(AWAY);
    let started = Instant::now();
    let (_s, code) = login(&f, "Wren").await;
    assert_eq!(code, codes::for_version(CUSTOM, codes::SERVER_REJECT) as u8, "refused as no world to open");
    // A refused connect to loopback takes Windows about 2 s.
    assert!(started.elapsed() < AWAY + Duration::from_secs(5), "not long past the wait");
    assert!(f.lines.lock().unwrap().iter().any(|l| l.starts_with("world 1 cannot be reached")));
}
