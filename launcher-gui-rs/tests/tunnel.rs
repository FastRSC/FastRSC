//! The window's tunnel (docs/launcher-tunnel.md §10.2, §10.3), in the test's process, against a stand-in website: the
//! code, signed in and out, the ports bound again and one another program holds, the control port's refusals, a tunnel
//! that cannot start told of and started again, a stop that lets everything go; a headless fastrsc-cli tunnel attached
//! to, left running and taken over from, a stale record, a second tunnel refused. `FASTRSC_CLI` names the headless
//! program (Gradle's `:launcher-gui-rs:cargoTest` sets it).
#![cfg(unix)]

#[path = "../../rust/backbone/tests/common/held_port.rs"]
#[allow(dead_code)]
mod held_port;

use fastrsc_cli::places::Places;
use fastrsc_cli::running::{self, TUNNEL};
use fastrsc_gui::tunnel::{News, State, Tunnel};
use held_port::HeldPort;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn program() -> PathBuf {
    let p = PathBuf::from(std::env::var("FASTRSC_CLI").expect("FASTRSC_CLI names the native fastrsc-cli"));
    assert!(p.is_file(), "no fastrsc-cli at {}", p.display());
    std::fs::canonicalize(p).unwrap()
}

struct Site {
    url: String,
    approved: Arc<AtomicBool>,
    sign_outs: Arc<AtomicUsize>,
}

fn reply(s: &mut TcpStream, status: u16, body: &str) {
    let _ = s.write_all(
        format!(
            "HTTP/1.1 {} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            status,
            body.len(),
            body
        )
        .as_bytes(),
    );
}

fn request(s: &mut TcpStream) -> (String, String) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
        head.push(b[0]);
    }
    let head = String::from_utf8_lossy(&head).to_string();
    let len: usize = head
        .lines()
        .find_map(|l| l.split_once(':').filter(|h| h.0.eq_ignore_ascii_case("content-length")).map(|h| h.1.trim().to_string()))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; len];
    let _ = s.read_exact(&mut body);
    (head, String::from_utf8_lossy(&body).to_string())
}

fn site() -> Site {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let approved = Arc::new(AtomicBool::new(false));
    let sign_outs = Arc::new(AtomicUsize::new(0));
    let (a, so) = (approved.clone(), sign_outs.clone());
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let (a, so) = (a.clone(), so.clone());
            std::thread::spawn(move || {
                let (head, _) = request(&mut s);
                let path = head.split(' ').nth(1).unwrap_or("").split('?').next().unwrap_or("").to_string();
                let bearer = head.lines().any(|l| l.eq_ignore_ascii_case("authorization: bearer session-token"));
                match path.as_str() {
                    "/api/site" => reply(
                        &mut s,
                        200,
                        r#"{"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false},{"realm":"radium","label":"Radium","authenticClients":true}]}"#,
                    ),
                    "/api/worlds" => reply(
                        &mut s,
                        200,
                        r#"[{"world":1,"realm":"kimchi","name":"1","live":true,"players":3,"full":false},{"world":2,"realm":"radium","name":"2","live":true,"players":5,"full":true}]"#,
                    ),
                    "/api/launcher/device" => reply(
                        &mut s,
                        200,
                        r#"{"deviceCode":"device-1","userCode":"WXYZ-1234","interval":1,"expiresIn":600}"#,
                    ),
                    "/api/launcher/label" => reply(&mut s, 200, r#"{"label":"pc"}"#),
                    "/api/launcher/token" => {
                        if a.load(Ordering::SeqCst) {
                            reply(
                                &mut s,
                                200,
                                r#"{"token":"session-token","session":{"id":1,"kind":"launcher","label":"pc"}}"#,
                            )
                        } else {
                            reply(&mut s, 400, r#"{"error":"authorization_pending","message":"not yet"}"#)
                        }
                    }
                    "/api/launcher/signout" => {
                        so.fetch_add(1, Ordering::SeqCst);
                        a.store(false, Ordering::SeqCst);
                        reply(&mut s, 200, "{}")
                    }
                    "/api/launcher/me" if bearer => reply(
                        &mut s,
                        200,
                        r#"{"user":{"label":"wren","name":"Wren"},"session":{"id":1,"kind":"launcher","label":"pc"},"characters":[{"id":1,"account":"Wren","realm":"kimchi","combatLevel":3,"totalLevel":32,"online":null},{"id":2,"account":"Wren","realm":"radium","combatLevel":3,"totalLevel":32,"online":2}],"worlds":[{"world":1,"realm":"kimchi","players":3,"full":false,"link":"ws://127.0.0.1:9/ws/k"},{"world":2,"realm":"radium","players":5,"full":true,"link":"ws://127.0.0.1:9/ws/r"}]}"#,
                    ),
                    "/api/launcher/me" => reply(&mut s, 401, r#"{"error":"session","message":"no such session"}"#),
                    _ => reply(&mut s, 404, r#"{"error":"not_found","message":"no"}"#),
                }
            });
        }
    });
    Site { url, approved, sign_outs }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

struct Fixture {
    dir: PathBuf,
    site: Site,
    tunnel: Arc<Tunnel>,
    ends: Arc<Mutex<Vec<String>>>,
    headless: Option<Child>,
    /// The realms' ports and any the test binds again, no other test's while the fixture holds them.
    held: Vec<HeldPort>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.tunnel.stop();
        if let Some(h) = self.headless.as_mut() {
            libc_kill(h.id(), 15);
            let _ = h.wait();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn libc_kill(pid: u32, sig: i32) {
    unsafe {
        libc::kill(pid as i32, sig);
    }
}

fn places(dir: &Path) -> Places {
    Places::current(Some(dir))
}

fn ports(dir: &Path, kimchi: u16, radium: u16) {
    std::fs::write(dir.join("config/settings.properties"), format!("port.kimchi={}\nport.radium={}\n", kimchi, radium))
        .unwrap();
}

fn fixture(name: &str) -> Fixture {
    let dir = std::env::temp_dir().join(format!("fastrsc-gui-tunnel-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("config")).unwrap();
    let held = vec![HeldPort::take(), HeldPort::take()];
    ports(&dir, held[0].number, held[1].number);
    let site = site();
    let ends = Arc::new(Mutex::new(Vec::new()));
    let e = ends.clone();
    let p = places(&dir);
    let token = fastrsc_cli::token::MachineToken::load(&fastrsc_cli::token::file(None, &p.folders)).unwrap();
    let headless = fastrsc_cli::headless::Headless {
        api: Arc::new(fastrsc_cli::site::SiteApi::new(&site.url, &format!("{}/rel/", site.url), Some("pc".into()))),
        places: p,
        trusted: Vec::new(),
        token: Arc::new(token),
        label: "pc".into(),
        version: "source".into(),
        bind: std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
        args: Vec::new(),
    };
    let tunnel = Tunnel::new(
        headless,
        dir.join("logs/tunnel.log"),
        move |n| {
            if let News::Ended(why) = n {
                e.lock().unwrap().push(why);
            }
        },
    );
    Fixture { dir, site, tunnel, ends, headless: None, held }
}

impl Fixture {
    fn until(&self, what: &str, f: impl Fn(&State) -> bool) -> State {
        let end = Instant::now() + Duration::from_secs(30);
        while Instant::now() < end {
            let s = self.tunnel.state();
            if f(&s) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("no {}: the last {:?}; ends {:?}", what, self.tunnel.state(), self.ends.lock().unwrap());
    }

    fn headless_command(&self) -> Command {
        let mut c = Command::new(program());
        c.args(["tunnel", "--home", self.dir.to_str().unwrap(), "--site", &self.site.url])
            .args(["--release", &format!("{}/rel/", self.site.url)])
            .env("FASTRSC_NO_UPDATE", "1")
            .env_remove("FASTRSC_BIND")
            .env_remove("FASTRSC_TOKEN_FILE")
            .stdin(Stdio::null());
        c
    }

    /// A headless fastrsc-cli tunnel in the same data folder, running and recorded before the window starts.
    fn start_headless(&mut self) -> u32 {
        let h = self.headless_command().stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let pid = h.id();
        self.headless = Some(h);
        let end = Instant::now() + Duration::from_secs(30);
        while running::find(&places(&self.dir), TUNNEL).is_none() {
            assert!(Instant::now() < end, "the headless tunnel runs");
            std::thread::sleep(Duration::from_millis(50));
        }
        pid
    }
}

fn status(port: u16, request: &str) -> u16 {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(request.as_bytes()).unwrap();
    let mut a = String::new();
    let _ = s.read_to_string(&mut a);
    a[9..12].parse().unwrap()
}

#[test]
fn the_start_reads_the_website_binds_the_ports_and_shows_the_code_then_signed_in_the_users_characters() {
    let f = fixture("start");
    f.tunnel.start();
    let s = f.tunnel.await_start(-1, Duration::from_secs(30)).expect("a first state");
    assert!(s.started() && !s.signed_in);
    assert_eq!(f.until("a code", |x| x.code.is_some()).code.as_deref(), Some("WXYZ-1234"));
    assert_eq!(s.realm_keys(), vec!["kimchi", "radium"]);
    assert!(s.directory.me.is_none());
    assert_eq!(s.ports.len(), 2, "both realms' ports bound while signed out: {:?}", s.port_failures);

    f.site.approved.store(true, Ordering::SeqCst);
    let i = f.until("signed in", |x| x.signed_in && x.directory.me.is_some());
    assert!(i.code.is_none());
    assert_eq!(i.directory.me.as_ref().unwrap().user, "Wren");
    assert_eq!(i.directory.online("wren", "RADIUM"), Some(2), "online in the realm it is in");
    assert_eq!(i.directory.online("Wren", "kimchi"), None);
    assert_eq!(
        fastrsc_cli::characters::Characters::new(&f.dir.join("FastRSC")).read("Wren", "radium").unwrap().as_deref(),
        Some("default"),
        "each character given its file"
    );
    assert_eq!(i.games, 0);

    f.tunnel.sign_out().unwrap();
    let out = f.until("signed out", |x| !x.signed_in && x.code.is_some());
    assert!(out.directory.me.is_none(), "the user's characters forgotten");
    assert_eq!(f.site.sign_outs.load(Ordering::SeqCst), 1, "the session ended on the website");
}

#[test]
fn the_ports_are_bound_again_from_the_settings_and_one_another_program_holds_is_said_plainly() {
    let mut f = fixture("ports");
    f.tunnel.start();
    f.tunnel.await_start(-1, Duration::from_secs(30)).expect("a first state");
    f.held.push(HeldPort::take());
    let kimchi = f.held[2].number;
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let held = taken.local_addr().unwrap().port();
    ports(&f.dir, kimchi, held);
    let s = f.tunnel.rebind().unwrap();
    assert_eq!(f.tunnel.state().port("kimchi"), kimchi as i64);
    assert_eq!(s.port_failures.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), vec!["radium"]);
    assert_eq!(
        s.port_failure.as_deref(),
        Some(
            format!("Port {} is in use, perhaps by another FastRSC launcher. Stop it, or change it in Settings.", held)
                .as_str()
        )
    );
}

#[test]
fn the_control_port_takes_its_secret_alone_from_this_machine_and_no_web_page() {
    let f = fixture("control");
    f.tunnel.start();
    f.tunnel.await_start(-1, Duration::from_secs(30)).expect("a first state");
    let p = f.tunnel.control_port().unwrap();
    assert_eq!(status(p, &format!("GET /control/state HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", p)), 401);
    assert_eq!(
        status(
            p,
            &format!(
                "GET /control/state HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer abcdefghij0123456789\r\n\r\n",
                p
            )
        ),
        401,
        "the machine token is not its secret"
    );
    assert_eq!(
        status(p, &format!("GET /control/state HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: http://x\r\n\r\n", p)),
        403
    );
    assert_eq!(status(p, &format!("GET /control/state HTTP/1.1\r\nHost: evil.example:{}\r\n\r\n", p)), 421);
}

#[test]
fn a_tunnel_that_cannot_start_is_told_of_and_started_again() {
    let f = fixture("unstartable");
    let data = places(&f.dir).data;
    std::fs::write(&data, "a file where the data folder goes").unwrap();
    f.tunnel.start();
    let end = Instant::now() + Duration::from_secs(30);
    while f.ends.lock().unwrap().len() < 2 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    let ends = f.ends.lock().unwrap().clone();
    assert!(ends.len() >= 2, "told, and tried again: {:?}", ends);
    assert!(ends[0].starts_with("the tunnel could not start: "), "{:?}", ends);
    assert_eq!(f.tunnel.last_error().as_ref(), ends.last());
    std::fs::remove_file(&data).unwrap();
    let s = f.until("its first state once it can start", |x| x.started() && x.ports.len() == 2);
    assert_eq!(s.code.as_deref(), Some("WXYZ-1234"));
    assert!(f.tunnel.own());
}

#[test]
fn stopped_the_tunnel_lets_its_ports_and_the_data_folder_go_and_is_not_started_again() {
    let f = fixture("stopped");
    f.tunnel.start();
    let s = f.until("its ports", |x| x.started() && x.ports.len() == 2);
    assert!(f.tunnel.own());
    assert_eq!(running::find(&places(&f.dir), TUNNEL).map(|r| r.pid), Some(std::process::id()), "its record");
    let control = f.tunnel.control_port().unwrap();
    assert!(f.tunnel.stop());
    assert!(!f.tunnel.own());
    for (realm, port) in &s.ports {
        assert!(TcpListener::bind(("127.0.0.1", *port as u16)).is_ok(), "{}'s port {} let go", realm, port);
    }
    assert!(TcpStream::connect(("127.0.0.1", control)).is_err(), "its control port closed");
    assert!(!running::file(&places(&f.dir), TUNNEL).exists(), "its record removed");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(f.ends.lock().unwrap().is_empty(), "a stop asked for is no end to tell");
    assert!(!f.tunnel.own(), "not started again");

    f.tunnel.resume();
    f.until("its ports again, after resume", |x| x.started() && x.version != s.version && x.ports.len() == 2);
    assert!(f.tunnel.own());
    assert!(f.tunnel.stop());
}

#[test]
fn a_headless_tunnel_running_first_is_attached_to_and_left_running_when_the_window_closes() {
    let mut f = fixture("attached");
    let pid = f.start_headless();
    f.tunnel.start();
    f.tunnel.await_start(-1, Duration::from_secs(30)).expect("a first state");
    assert!(f.tunnel.attached());
    assert_eq!(f.until("a code", |x| x.code.is_some()).code.as_deref(), Some("WXYZ-1234"), "the headless one's sign-in");
    assert!(!f.tunnel.own(), "no tunnel of the window's own");

    f.site.approved.store(true, Ordering::SeqCst);
    let i = f.until("signed in", |x| x.signed_in && x.directory.me.is_some() && x.ports.len() == 2);
    assert_eq!(i.directory.me.as_ref().unwrap().user, "Wren");

    assert!(f.tunnel.stop());
    std::thread::sleep(Duration::from_millis(500));
    assert!(running::pid_alive(pid), "closing the window leaves the tunnel running");
    assert!(running::find(&places(&f.dir), TUNNEL).is_some());
    assert!(f.ends.lock().unwrap().is_empty());
}

#[test]
fn the_attached_tunnel_stopping_the_window_starts_its_own() {
    let mut f = fixture("takeover");
    let pid = f.start_headless();
    f.tunnel.start();
    f.tunnel.await_start(-1, Duration::from_secs(30)).expect("a first state");
    assert!(f.tunnel.attached());
    let mut h = f.headless.take().unwrap();
    libc_kill(pid, 15);
    h.wait().unwrap();
    let end = Instant::now() + Duration::from_secs(30);
    while (f.tunnel.attached() || !f.tunnel.own() || f.tunnel.control_port().is_none())
        && Instant::now() < end
    {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(*f.ends.lock().unwrap(), vec![format!("pid {} ended", pid)], "told once");
    assert!(!f.tunnel.attached());
    f.until("its own tunnel's state", |x| x.started() && x.ports.len() == 2);
    let own = running::find(&places(&f.dir), TUNNEL).expect("recorded");
    assert_eq!(own.pid, std::process::id(), "the window's own tunnel holds the data folder");
}

#[test]
fn a_stale_record_is_ignored_and_a_second_tunnel_is_refused() {
    let f = fixture("stale");
    let data = places(&f.dir).data;
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(running::file(&places(&f.dir), TUNNEL), format!("pid=999999999\nport={}\nsecret=old\n", free_port()))
        .unwrap();
    f.tunnel.start();
    f.tunnel.await_start(-1, Duration::from_secs(30)).expect("a first state");
    assert!(!f.tunnel.attached(), "a stale record is no tunnel");
    let own = running::find(&places(&f.dir), TUNNEL).expect("the window's own record, over the stale one");
    assert_eq!(own.pid, std::process::id());

    let out = f.headless_command().stderr(Stdio::piped()).stdout(Stdio::piped()).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert_eq!(said.trim(), running::already(own.pid));
}
