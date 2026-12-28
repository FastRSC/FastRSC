//! What runs in a data folder, one of each at a time (docs/launcher-tunnel.md §10.3): the tunnel and the window. Each
//! holds `<name>.lock` locked while it runs and records itself in `<name>.properties` beside it, its owner's alone: its
//! pid, its loopback port and that port's secret. A second tunnel is refused, and a window attaches to the running one
//! through its control port; a second window asks the first to show itself (`POST /window/show`) and ends. The file is
//! removed on a clean exit; one left behind (its pid gone, or its port not answering) is nothing running.

use crate::places::Places;
use crate::props::Props;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What runs: its files' name, and the request its port answers 200 to while it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    pub name: &'static str,
    pub probe: &'static str,
}

pub const TUNNEL: Kind = Kind { name: "tunnel", probe: "/control/state" };
pub const WINDOW: Kind = Kind { name: "window", probe: "/window" };
/// The bot engine on this machine, `fastrsc-bots` (docs/self-hosted-bots.md §4.1).
pub const ENGINE: Kind = Kind { name: "engine", probe: "/bots" };
/// How long a port is given to answer before what holds it is taken for gone.
pub const ANSWER: Duration = Duration::from_secs(2);

/// What a running tunnel recorded of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub pid: u32,
    pub port: u16,
    pub secret: String,
}

pub fn file(places: &Places, kind: Kind) -> PathBuf {
    places.data.join(format!("{}.properties", kind.name))
}

/// What a second tunnel says before it ends 1.
pub fn already(pid: u32) -> String {
    format!("FastRSC is already running (pid {})", pid)
}

impl Running {
    /// The file's record; None when there is none, or it is not whole.
    pub fn read(file: &Path) -> Option<Running> {
        let p = Props::load(&crate::files::read_string(file).ok()?).ok()?;
        let secret = p.get("secret")?.to_string();
        if secret.is_empty() {
            return None;
        }
        Some(Running { pid: p.get("pid")?.parse().ok()?, port: p.get("port")?.parse().ok()?, secret })
    }

    /// Its process alive and its port answering to its secret.
    pub fn alive(&self, kind: Kind) -> bool {
        pid_alive(self.pid) && matches!(call(self.port, &self.secret, "GET", kind.probe, ANSWER), Ok((200, _)))
    }
}

/// What of `kind` runs in `places`' data folder; None for nothing, or a stale file.
pub fn find(places: &Places, kind: Kind) -> Option<Running> {
    Running::read(&file(places, kind)).filter(|r| r.alive(kind))
}

/// A new control secret: 24 random bytes in hex.
pub fn secret() -> String {
    let mut b = [0u8; 24];
    crate::files::random_bytes(&mut b);
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

/// This process's claim on its data folder: the lock held and the file written; dropped, the file removed.
pub struct Claim {
    _lock: File,
    file: PathBuf,
}

impl Drop for Claim {
    fn drop(&mut self) {
        if Running::read(&self.file).is_some_and(|r| r.pid == std::process::id()) {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

/// The data folder claimed for `kind` by this process, its port `port` and secret `secret` recorded; Err with what to
/// say when another process holds it.
pub fn claim(places: &Places, kind: Kind, port: u16, secret: &str) -> Result<Claim, String> {
    std::fs::create_dir_all(&places.data).map_err(|e| crate::files::message(&e, &places.data))?;
    let lock_file = places.data.join(format!("{}.lock", kind.name));
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_file)
        .map_err(|e| crate::files::message(&e, &lock_file))?;
    let f = file(places, kind);
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            // The holder writes its file just after it takes the lock.
            for _ in 0..40 {
                if let Some(r) = Running::read(&f) {
                    return Err(already(r.pid));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            return Err("FastRSC is already running".into());
        }
        Err(std::fs::TryLockError::Error(e)) => return Err(crate::files::message(&e, &lock_file)),
    }
    let mut p = Props::new();
    p.set("pid", &std::process::id().to_string());
    p.set("port", &port.to_string());
    p.set("secret", secret);
    let text = p.store(&format!("fastrsc: the {} running", kind.name), &crate::props::java_date_now(), crate::EOL);
    crate::files::replace(&f, text.as_bytes(), &format!(".{}", kind.name), true)
        .map_err(|e| crate::files::message(&e, &f))?;
    Ok(Claim { _lock: lock, file: f })
}

/// A call to a control port on this machine: the answer's status and body. A plain HTTP/1.1 request on a socket of its
/// own, which the tunnel closes after its answer.
pub fn call(port: u16, secret: &str, method: &str, path: &str, timeout: Duration) -> io::Result<(u16, String)> {
    call_with(port, secret, method, path, None, timeout)
}

/// `call` with a JSON body, where there is one.
pub fn call_with(
    port: u16,
    secret: &str,
    method: &str,
    path: &str,
    json: Option<&str>,
    timeout: Duration,
) -> io::Result<(u16, String)> {
    let mut s = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), timeout)?;
    s.set_read_timeout(Some(timeout))?;
    s.set_write_timeout(Some(timeout))?;
    let body = json.unwrap_or("");
    let request = format!(
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
        method,
        path,
        port,
        secret,
        if json.is_some() { "Content-Type: application/json\r\n" } else { "" },
        body.len(),
        body
    );
    s.write_all(request.as_bytes())?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let answer = String::from_utf8_lossy(&answer);
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "fastrsc-cli gave no answer");
    let head = answer.find("\r\n\r\n").ok_or_else(bad)?;
    let status =
        answer.strip_prefix("HTTP/1.1 ").and_then(|r| r.get(..3)).and_then(|c| c.parse().ok()).ok_or_else(bad)?;
    Ok((status, answer[head + 4..].to_string()))
}

/// The window running in `places`' data folder asked to show itself: true when it did, and this start is to end.
pub fn show_window(places: &Places) -> bool {
    find(places, WINDOW)
        .is_some_and(|r| matches!(call(r.port, &r.secret, "POST", "/window/show", ANSWER), Ok((200, _))))
}

/// A window's port, on a thread of its own: `GET /window` answers 200 while it runs, `POST /window/show` calls `show`
/// (the window shown, raised and focused, from a tray too). The control port's rules: `Authorization: Bearer <secret>`,
/// a loopback `Host` with a port, no `Origin`.
pub fn serve_window(listener: std::net::TcpListener, secret: String, show: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            // A panic answering one request ends that request alone, the port served on.
            let _ = crate::sync::call(
                || window_request(s, &secret, &show),
                |m| crate::warn(&format!("the window's port: {}", m)),
            );
        }
    });
}

fn window_request(mut s: TcpStream, secret: &str, show: &dyn Fn()) -> io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 8192 || s.read(&mut b)? == 0 {
            return Ok(());
        }
        head.push(b[0]);
    }
    let head = String::from_utf8_lossy(&head);
    let mut lines = head.split("\r\n");
    let line = lines.next().unwrap_or("");
    let header = |n: &str| {
        head.split("\r\n")
            .skip(1)
            .find_map(|l| l.split_once(':').filter(|h| h.0.eq_ignore_ascii_case(n)).map(|h| h.1.trim().to_string()))
    };
    let (status, json) = if header("origin").is_some() {
        (403, crate::tunnel::http_api::error("origin", "a request from a web page is refused"))
    } else if !header("host").is_some_and(|h| crate::tunnel::http_api::loopback_host(&h)) {
        (421, crate::tunnel::http_api::error("host", "Host must be 127.0.0.1, [::1] or localhost, with a port"))
    } else if !crate::token::equal(
        header("authorization").as_deref().and_then(|a| a.strip_prefix("Bearer ")),
        Some(secret),
    ) {
        (401, crate::tunnel::http_api::error("token", "the window's secret is wanted"))
    } else {
        match line.split(' ').take(2).collect::<Vec<_>>()[..] {
            ["GET", "/window"] => (200, "{}".to_string()),
            ["POST", "/window/show"] => {
                show();
                (200, "{}".to_string())
            }
            [_, "/window"] | [_, "/window/show"] => {
                (405, crate::tunnel::http_api::error("method", "not a method of this route"))
            }
            _ => (404, crate::tunnel::http_api::error("not_found", "no such route")),
        }
    };
    let r = crate::tunnel::http_api::Response { status, json, world: None };
    s.write_all(&crate::tunnel::http_api::bytes(&r))
}

/// Whether a process of that pid runs.
#[cfg(unix)]
pub fn pid_alive(pid: u32) -> bool {
    let Ok(p) = i32::try_from(pid) else { return false };
    if p <= 0 {
        return false;
    }
    unsafe { libc::kill(p, 0) == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
}

#[cfg(windows)]
pub fn pid_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        ok && code == STILL_ACTIVE as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(dir: &Path) -> Places {
        Places::of(&|_| None, "linux", "x64", dir, Some(dir))
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fastrsc-running-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_claim_records_the_tunnel_owner_only_refuses_a_second_and_leaves_no_file() {
        let d = temp("claim");
        let p = places(&d);
        let c = claim(&p, TUNNEL, 4321, "s3cret").expect("the first claim");
        let r = Running::read(&file(&p, TUNNEL)).expect("recorded");
        assert_eq!(r, Running { pid: std::process::id(), port: 4321, secret: "s3cret".into() });
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(file(&p, TUNNEL)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert_eq!(claim(&p, TUNNEL, 4322, "other").err(), Some(already(std::process::id())));
        drop(c);
        assert!(!file(&p, TUNNEL).exists(), "removed on a clean exit");
        drop(claim(&p, TUNNEL, 4323, "again").expect("claimed again once let go"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_second_window_finds_the_first_and_asks_it_to_show_itself() {
        let d = temp("window");
        let p = places(&d);
        assert!(!show_window(&p), "no window yet");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let shown = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let s = shown.clone();
        serve_window(listener, "w1ndow".into(), move || {
            s.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        let c = claim(&p, WINDOW, port, "w1ndow").unwrap();
        assert!(find(&p, TUNNEL).is_none(), "a window is no tunnel");
        assert!(show_window(&p));
        assert_eq!(shown.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(call(port, "wrong", "POST", "/window/show", ANSWER).unwrap().0, 401);
        assert_eq!(call(port, "w1ndow", "GET", "/window/show", ANSWER).unwrap().0, 405);
        assert_eq!(shown.load(std::sync::atomic::Ordering::SeqCst), 1);
        drop(c);
        assert!(!show_window(&p), "its file gone with it");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_stale_file_is_no_tunnel_and_is_claimed_over() {
        let d = temp("stale");
        let p = places(&d);
        std::fs::create_dir_all(&p.data).unwrap();
        // A pid no process has, and a port nothing answers on.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        std::fs::write(file(&p, TUNNEL), format!("pid=999999999\nport={}\nsecret=x\n", port)).unwrap();
        assert!(Running::read(&file(&p, TUNNEL)).is_some());
        assert_eq!(find(&p, TUNNEL), None, "its pid gone");
        std::fs::write(file(&p, TUNNEL), format!("pid={}\nport={}\nsecret=x\n", std::process::id(), port)).unwrap();
        assert_eq!(find(&p, TUNNEL), None, "its control port not answering");
        let c = claim(&p, TUNNEL, 1, "mine").expect("a stale file claimed over");
        assert_eq!(Running::read(&file(&p, TUNNEL)).unwrap().secret, "mine");
        drop(c);
        let _ = std::fs::remove_dir_all(&d);
    }
}
