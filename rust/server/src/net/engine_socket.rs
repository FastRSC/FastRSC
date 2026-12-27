//! `fastrsc.server.net.EngineSocket`: the hosted engine's links on a Unix domain socket (`hosted_engine_socket`,
//! docs/hosted-engine.md §1), the trusted acceptor: each link speaks the launcher link's wire with the trusted
//! extension (`fastrsc_engine_link::wire`), a link a connection, taken only from a process of the server's own user
//! (`SO_PEERCRED`). Each link has a reader thread that feeds it and a writer thread that drains what it is sent, so the
//! game thread never waits on the engine; a link with more than [`MAX_QUEUED`] bytes waiting is closed.
//! A deliberate deviation (design §2, D-hosted-engine).

use super::engine_frames::FromServer;
use super::engine_link::{EngineLink, Peer};
use super::engine_links::{Closer, EngineLinks};
use fastrsc_engine_link::wire::{ServerEnd, Trusted};
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The most bytes a link may have waiting to be written.
pub const MAX_QUEUED: i64 = 256 << 20;

type Log = Arc<dyn Fn(&str) + Send + Sync>;

pub struct EngineSocket {
    path: PathBuf,
    closed: Arc<AtomicBool>,
    listener: UnixListener,
    /// The uid whose processes alone it takes links from.
    owner: u32,
}

/// The uid of the process at the far end of `s`.
fn peer_uid(s: &UnixStream) -> std::io::Result<u32> {
    Ok(rustix::net::sockopt::socket_peercred(s)?.uid.as_raw())
}

impl EngineSocket {
    /// Listens at `path`, a socket a stopped server left there taken over, for the server's own user's processes.
    pub fn listen(hub: &Arc<EngineLinks>, path: &Path, log: Log) -> std::io::Result<Box<dyn Closer>> {
        Self::listen_for(hub, path, log, rustix::process::geteuid().as_raw())
    }

    /// Listens at `path` for the processes of user `owner` alone.
    pub(crate) fn listen_for(
        hub: &Arc<EngineLinks>,
        path: &Path,
        log: Log,
        owner: u32,
    ) -> std::io::Result<Box<dyn Closer>> {
        if path.exists() && !path.is_dir() {
            if UnixStream::connect(path).is_ok() {
                return Err(std::io::Error::other(format!("something listens at {} already", path.display())));
            }
            std::fs::remove_file(path)?;
        }
        let listener = UnixListener::bind(path)?;
        let s = Arc::new(EngineSocket {
            path: path.to_path_buf(),
            closed: Arc::new(AtomicBool::new(false)),
            listener,
            owner,
        });
        let (accepting, hub) = (s.clone(), hub.clone());
        std::thread::Builder::new()
            .name("hosted engine accept".to_string())
            .spawn(move || accepting.accept(&hub, &log))?;
        Ok(Box::new(Listening(s)))
    }

    fn accept(&self, hub: &Arc<EngineLinks>, log: &Log) {
        let me = self.owner;
        for ch in self.listener.incoming() {
            if self.closed.load(Ordering::SeqCst) {
                return;
            }
            let ch = match ch {
                Ok(ch) => ch,
                Err(e) => {
                    log(&format!("the hosted engine's socket failed: {e}"));
                    return;
                }
            };
            match peer_uid(&ch) {
                Ok(uid) if uid == me => {}
                Ok(uid) => {
                    log(&format!("a hosted engine link from user {uid}, not {me}: refused"));
                    let _ = ch.shutdown(Shutdown::Both);
                    continue;
                }
                Err(e) => {
                    log(&format!("a hosted engine link whose peer could not be read: refused ({e})"));
                    let _ = ch.shutdown(Shutdown::Both);
                    continue;
                }
            }
            let (Ok(reading), Ok(writing)) = (ch.try_clone(), ch.try_clone()) else {
                log("a hosted engine link whose socket could not be shared: refused");
                continue;
            };
            let (tx, rx) = std::sync::mpsc::channel();
            let link_name = Arc::new(OnceLock::new());
            let writer = Writer {
                ch: Mutex::new(ch),
                queue: Mutex::new(tx),
                queued: Arc::new(AtomicI64::new(0)),
                link: link_name.clone(),
                log: log.clone(),
            };
            let queued = writer.queued.clone();
            let link = hub.open(Trusted::grant(), Box::new(writer), -1, -1);
            let _ = link_name.set(link.to_string());
            log(&format!("{link} opened"));
            let w_log = log.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("{link} writer"))
                .spawn(move || run(writing, &rx, &queued))
                .and_then(|_| {
                    let link = link.clone();
                    std::thread::Builder::new()
                        .name(format!("{link} reader"))
                        .spawn(move || read(reading, &link, &w_log))
                });
            if let Err(e) = spawned {
                log(&format!("{link} could not start: {e}"));
                link.close();
            }
        }
    }
}

fn read(mut ch: UnixStream, link: &Arc<EngineLink>, log: &Log) {
    let mut buf = vec![0u8; 1 << 16];
    loop {
        match ch.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => link.feed(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                if !link.closing() {
                    log(&format!("{link} failed: {e}"));
                }
                break;
            }
        }
    }
    log(&format!("{link} closed"));
    link.lost();
    let _ = ch.shutdown(Shutdown::Both);
}

/// A link's messages, written in order on the wire on a thread of their own; none ends it.
struct Writer {
    ch: Mutex<UnixStream>,
    queue: Mutex<Sender<Option<FromServer>>>,
    queued: Arc<AtomicI64>,
    link: Arc<OnceLock<String>>,
    log: Log,
}

impl Peer for Writer {
    fn send(&self, m: FromServer) {
        let n = m.size() as i64;
        if self.queued.fetch_add(n, Ordering::SeqCst) + n > MAX_QUEUED {
            let name = self.link.get().map_or("a hosted engine link", String::as_str);
            (self.log)(&format!("{name} has more than {MAX_QUEUED} B waiting: closing it"));
            let _ = self.queue.lock().unwrap_or_else(PoisonError::into_inner).send(None);
            let _ = self.ch.lock().unwrap_or_else(PoisonError::into_inner).shutdown(Shutdown::Both);
            return;
        }
        let _ = self.queue.lock().unwrap_or_else(PoisonError::into_inner).send(Some(m));
    }

    fn close(&self) {
        let _ = self.queue.lock().unwrap_or_else(PoisonError::into_inner).send(None);
    }
}

/// About the most bytes of frames written at once: those waiting are joined up to it.
const WRITE_AT_ONCE: usize = 1 << 20;

fn run(mut ch: UnixStream, rx: &Receiver<Option<FromServer>>, queued: &AtomicI64) {
    let mut wire = ServerEnd::new(Trusted::grant());
    let mut out = Vec::new();
    // The messages' sizes, as `Peer::send` counted them waiting.
    let mut taken = 0i64;
    let mut end = false;
    while !end {
        let Ok(first) = rx.recv() else { break };
        let mut next = first;
        loop {
            let Some(m) = next else {
                end = true;
                break;
            };
            taken += m.size() as i64;
            wire.encode(&m, &mut out);
            if out.len() >= WRITE_AT_ONCE {
                break;
            }
            match rx.try_recv() {
                Ok(m) => next = m,
                Err(_) => break,
            }
        }
        if ch.write_all(&out).is_err() {
            // the reader sees the channel go
            break;
        }
        queued.fetch_sub(taken, Ordering::SeqCst);
        taken = 0;
        out.clear();
    }
    let _ = ch.shutdown(Shutdown::Both);
}

struct Listening(Arc<EngineSocket>);

impl Closer for Listening {
    fn close(&self) {
        self.0.closed.store(true, Ordering::SeqCst);
        // The accept thread wakes to a connection of its own and sees the socket closed.
        let _ = UnixStream::connect(&self.0.path);
        let _ = std::fs::remove_file(&self.0.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// A log whose lines the test reads.
    fn logger() -> (Arc<Mutex<Vec<String>>>, Log) {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let into = lines.clone();
        (lines, Arc::new(move |l: &str| into.lock().unwrap_or_else(PoisonError::into_inner).push(l.to_string())))
    }

    /// Whether a line holding `what` is logged within ten seconds.
    fn logged(lines: &Mutex<Vec<String>>, what: &str) -> bool {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if lines.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|l| l.contains(what)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    #[test]
    fn a_link_from_a_process_of_another_user_is_refused_and_one_of_its_own_user_taken() {
        let dir = std::env::temp_dir().join(format!("engine-socket-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let me = rustix::process::geteuid().as_raw();
        let other = me.wrapping_add(1);

        let (lines, log) = logger();
        let hub = EngineLinks::new(log.clone());
        let path = dir.join("other.sock");
        let listening = EngineSocket::listen_for(&hub, &path, log, other).expect("listens");
        let mut c = UnixStream::connect(&path).expect("connects");
        c.set_read_timeout(Some(Duration::from_secs(10))).expect("a timeout");
        let mut b = [0u8; 1];
        assert_eq!(c.read(&mut b).unwrap_or(0), 0, "the link closed at once");
        assert!(logged(&lines, &format!("from user {me}, not {other}: refused")), "{:?}", lines.lock().unwrap());
        assert!(
            !lines.lock().unwrap().iter().any(|l| l.ends_with(" opened")),
            "no link opened: {:?}",
            lines.lock().unwrap()
        );
        listening.close();

        let (lines, log) = logger();
        let hub = EngineLinks::new(log.clone());
        let path = dir.join("own.sock");
        let listening = EngineSocket::listen_for(&hub, &path, log, me).expect("listens");
        let _c = UnixStream::connect(&path).expect("connects");
        assert!(logged(&lines, " opened"), "its own user's link taken: {:?}", lines.lock().unwrap());
        assert!(!lines.lock().unwrap().iter().any(|l| l.contains("refused")), "{:?}", lines.lock().unwrap());
        listening.close();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
