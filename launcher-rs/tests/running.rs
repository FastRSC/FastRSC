//! One tunnel a data folder (docs/launcher-tunnel.md §10.3): a second refused, a stale record ignored, and a port another
//! program holds told plainly.

use fastrsc_cli::places::Places;
use fastrsc_cli::running::{self, Running, TUNNEL};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn home(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fastrsc-cli-running-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn places(home: &Path) -> Places {
    Places::of(&|_| None, "linux", "x64", home, Some(home))
}

fn cli(home: &Path, site: &str, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fastrsc-cli"));
    c.args(args)
        .args(["--home", home.to_str().unwrap(), "--site", site, "--release", &format!("{}/rel/", site)])
        .env_remove("FASTRSC_TOKEN_FILE")
        .env_remove("FASTRSC_BIND")
        .env("FASTRSC_NO_UPDATE", "1")
        .stdin(Stdio::null());
    c
}

fn until<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        if let Some(v) = f() {
            return v;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("no {}", what);
}

#[cfg(unix)]
fn stop(c: &mut Child) -> i32 {
    unsafe {
        libc::kill(c.id() as i32, libc::SIGTERM);
    }
    c.wait().unwrap().code().unwrap_or(-1)
}

#[test]
#[cfg(unix)]
fn a_second_tunnel_in_the_same_data_folder_is_refused_with_the_first_ones_pid() {
    let h = home("second");
    let s = site();
    let mut first = cli(&h, &s, &["tunnel"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let r = until("first tunnel", || running::find(&places(&h), TUNNEL));
    assert_eq!(r.pid, first.id());

    let second = cli(&h, &s, &["tunnel"]).output().unwrap();
    assert_eq!(second.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&second.stderr).trim(), format!("FastRSC is already running (pid {})", r.pid));
    assert!(second.stdout.is_empty(), "nothing else said: {}", String::from_utf8_lossy(&second.stdout));

    let window = cli(&h, &s, &["tunnel", "--control"]).env("FASTRSC_CONTROL_TOKEN", "abc").output().unwrap();
    assert_eq!(window.status.code(), Some(1), "a window's child refused too");
    assert!(String::from_utf8_lossy(&window.stderr).contains(&format!("FastRSC is already running (pid {})", r.pid)));

    assert_eq!(stop(&mut first), 0);
    assert!(!running::file(&places(&h), TUNNEL).exists(), "its record removed on a clean exit");
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
#[cfg(unix)]
fn a_stale_record_is_ignored_and_written_over() {
    let h = home("stale");
    let p = places(&h);
    std::fs::create_dir_all(&p.data).unwrap();
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    std::fs::write(running::file(&p, TUNNEL), format!("pid=999999999\nport={}\nsecret=old\n", free)).unwrap();
    let mut t = cli(&h, &site(), &["tunnel"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let r = until("the tunnel's own record", || running::find(&p, TUNNEL));
    assert_eq!(r.pid, t.id());
    assert_ne!(r.secret, "old");
    assert_eq!(stop(&mut t), 0);
    let _ = std::fs::remove_dir_all(&h);
}

/// A website that answers the realms and the worlds, and nothing else.
fn site() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut b = [0u8; 4096];
            let n = s.read(&mut b).unwrap_or(0);
            let req = String::from_utf8_lossy(&b[..n]).to_string();
            let path = req.split(' ').nth(1).unwrap_or("");
            let (status, body) = match path {
                "/api/site" => (200, r#"{"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false}]}"#),
                "/api/worlds" => {
                    (200, r#"[{"world":1,"realm":"kimchi","name":"1","live":true,"players":3,"full":false}]"#)
                }
                _ => (404, r#"{"error":"not_found","message":"no"}"#),
            };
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
    });
    format!("http://127.0.0.1:{}", port)
}

#[test]
#[cfg(unix)]
fn a_port_another_program_holds_is_told_plainly() {
    let h = home("held");
    let held = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port();
    std::fs::create_dir_all(h.join("config")).unwrap();
    std::fs::write(h.join("config/settings.properties"), format!("port.kimchi={}\n", port)).unwrap();
    let mut t = cli(&h, &site(), &["tunnel", "--control"])
        .env("FASTRSC_CONTROL_TOKEN", "s3cret")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let r: Running = until("the tunnel", || running::find(&places(&h), TUNNEL));
    let state = until("the ports' failure", || {
        let (_, body) = running::call(r.port, &r.secret, "GET", "/control/state", running::ANSWER).ok()?;
        body.contains("portFailure\":\"").then_some(body)
    });
    let want =
        format!("Port {} is in use, perhaps by another FastRSC launcher. Stop it, or change it in Settings.", port);
    assert!(state.contains(&format!("\"portFailure\":\"{}\"", want)), "{}", state);
    assert!(state.contains(&format!("\"portFailures\":{{\"kimchi\":\"{}\"}}", want)), "{}", state);
    assert_eq!(stop(&mut t), 0);
    drop(held);
    let _ = std::fs::remove_dir_all(&h);
}
