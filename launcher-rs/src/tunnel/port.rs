//! A realm's port (the launcher's `LocalPort`): the game of every family and the HTTP API, told apart by the first bytes.
//! An HTTP request opens with a method of capitals and a space, which no game client's first frame does.

use super::Tunnel;
use super::conn::{self, Conn};
use super::http_api;
use super::session::Session;
use crate::sync::Locked;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};

/// How long the first byte is waited for before the connection is taken for a game client's that waits first.
pub const FIRST_BYTE: Duration = Duration::from_millis(300);

static ORDINALS: AtomicU32 = AtomicU32::new(0);

pub struct LocalPort {
    pub realm: String,
    pub port: u16,
    closing: Arc<AtomicBool>,
    stop: Arc<tokio::sync::Notify>,
    conns: Arc<Mutex<HashMap<u32, (Arc<Conn>, Option<Arc<Session>>)>>>,
}

impl LocalPort {
    /// `realm`'s port bound on `address` and taking connections.
    pub fn open(address: IpAddr, port: u16, realm: &str, tunnel: Arc<Tunnel>) -> std::io::Result<LocalPort> {
        let listener = bind(address, port)?;
        let bound = listener.local_addr().map(|a| a.port()).unwrap_or(port);
        let p = LocalPort {
            realm: realm.to_string(),
            port: bound,
            closing: Arc::new(AtomicBool::new(false)),
            stop: Arc::new(tokio::sync::Notify::new()),
            conns: Arc::new(Mutex::new(HashMap::new())),
        };
        tokio::spawn(accept_loop(
            listener,
            realm.to_string(),
            tunnel,
            p.closing.clone(),
            p.stop.clone(),
            p.conns.clone(),
        ));
        Ok(p)
    }

    /// The game connections open on the port now.
    pub fn games(&self) -> usize {
        self.conns.locked().values().filter(|c| c.1.is_some()).count()
    }

    /// The port closed, and every client on it let go.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        self.stop.notify_waiters();
        let all: Vec<_> = self.conns.locked().drain().map(|(_, v)| v).collect();
        for (c, _) in &all {
            c.abort();
        }
        for (_, s) in all {
            if let Some(s) = s {
                s.end();
            }
        }
    }
}

fn bind(address: IpAddr, port: u16) -> std::io::Result<TcpListener> {
    let s = if address.is_ipv4() { TcpSocket::new_v4()? } else { TcpSocket::new_v6()? };
    #[cfg(unix)]
    s.set_reuseaddr(true)?;
    s.bind(SocketAddr::new(address, port))?;
    s.listen(50)
}

async fn accept_loop(
    listener: TcpListener,
    realm: String,
    tunnel: Arc<Tunnel>,
    closing: Arc<AtomicBool>,
    stop: Arc<tokio::sync::Notify>,
    conns: Arc<Mutex<HashMap<u32, (Arc<Conn>, Option<Arc<Session>>)>>>,
) {
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    loop {
        let accepted = tokio::select! {
            _ = stop.notified() => return,
            a = listener.accept() => a,
        };
        if closing.load(Ordering::SeqCst) {
            return;
        }
        match accepted {
            Ok((s, peer)) => {
                let at = Instant::now();
                let _ = s.set_nodelay(true);
                tokio::spawn(connection(s, peer, at, realm.clone(), tunnel.clone(), closing.clone(), conns.clone()));
            }
            Err(e) => {
                tunnel.log(&format!(
                    "accepting on port {} failed, accepting again in 1 s: java.io.IOException: {}",
                    port, e
                ));
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}

/// One connection: opened (HTTP answered here, a `/play` upgrade's world kept), then the game's.
async fn connection(
    mut s: TcpStream,
    peer: SocketAddr,
    accepted: Instant,
    realm: String,
    tunnel: Arc<Tunnel>,
    closing: Arc<AtomicBool>,
    conns: Arc<Mutex<HashMap<u32, (Arc<Conn>, Option<Arc<Session>>)>>>,
) {
    let opened = tokio::select! {
        o = open(&mut s, &realm, &tunnel) => o,
        _ = wait_closing(closing.clone()) => None,
    };
    let Some((first, chosen)) = opened else { return };
    if closing.load(Ordering::SeqCst) {
        return;
    }
    let ordinal = ORDINALS.fetch_add(1, Ordering::SeqCst);
    let log = tunnel.log_fn();
    let host = match peer.ip() {
        IpAddr::V6(v6) => v6.to_string(),
        ip => ip.to_string(),
    };
    let conn = Arc::new(Conn::new(ordinal, peer.port(), host, log));
    // The session id's timer from the socket's accept, as the world's own port times it.
    let session = Session::new(tunnel.clone(), &realm, conn.clone(), accepted, chosen);
    conns.locked().insert(ordinal, (conn.clone(), Some(session.clone())));
    let carried = async {
        session.start();
        if !first.is_empty() && !session.bytes(&first) {
            conn.abort();
        }
        let s2 = session.clone();
        conn::run(s, conn.clone(), move |b| s2.bytes(b), || session.end()).await;
    };
    // A panic in the session's reading ends it alone: its socket dropped, its channel closed, its entry gone.
    crate::sync::guarded(carried, |m| session.failed(&m)).await;
    conns.locked().remove(&ordinal);
}

async fn wait_closing(closing: Arc<AtomicBool>) {
    while !closing.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// What comes before the game's stream: None when the connection is not the game's, which then closes.
async fn open(s: &mut TcpStream, realm: &str, tunnel: &Arc<Tunnel>) -> Option<(Vec<u8>, Option<String>)> {
    let first = sniff(s).await.ok()?;
    if !http(&first) {
        return Some((first, None));
    }
    let mut src = Socket::new(first, s);
    let r = http_api::serve(&**tunnel, realm, &mut src).await;
    let r = r.ok()?;
    let _ = s.write_all(&http_api::bytes(&r)).await;
    let _ = s.flush().await;
    if r.status != 101 {
        return None;
    }
    // The request was read to its last byte: what follows on the connection is the game's, as from its start.
    Some((Vec::new(), r.world))
}

/// The opener's reads: the sniffed bytes, then the socket's, one at a time with its time-out, as a socket's stream reads.
pub struct Socket<'a> {
    first: Vec<u8>,
    at: usize,
    s: &'a mut TcpStream,
}

impl<'a> Socket<'a> {
    pub fn new(first: Vec<u8>, s: &'a mut TcpStream) -> Socket<'a> {
        Socket { first, at: 0, s }
    }
}

impl http_api::Source for Socket<'_> {
    async fn next(&mut self) -> Result<Option<u8>, ()> {
        if self.at < self.first.len() {
            self.at += 1;
            return Ok(Some(self.first[self.at - 1]));
        }
        let mut one = [0u8; 1];
        match tokio::time::timeout(Duration::from_secs(10), self.s.read(&mut one)).await {
            Ok(Ok(0)) => Ok(None),
            Ok(Ok(_)) => Ok(Some(one[0])),
            _ => Err(()),
        }
    }
}

/// The first bytes, as many as tell HTTP from the game; none when the client waits for us first.
async fn sniff(s: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut b = Vec::with_capacity(8);
    let mut one = [0u8; 1];
    match tokio::time::timeout(FIRST_BYTE, s.read(&mut one)).await {
        Err(_) => return Ok(b),
        Ok(Ok(0)) => return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "closed")),
        Ok(Err(e)) => return Err(e),
        Ok(Ok(_)) => b.push(one[0]),
    }
    let mut x = one[0];
    while b.len() < 8 && x.is_ascii_uppercase() {
        match tokio::time::timeout(Duration::from_secs(1), s.read(&mut one)).await {
            Err(_) => break,
            Ok(Ok(0)) => break,
            Ok(Err(e)) => return Err(e),
            Ok(Ok(_)) => {
                x = one[0];
                b.push(x);
            }
        }
    }
    Ok(b)
}

/// Whether `b` opens an HTTP request line: 3 to 7 capitals and a space.
pub fn http(b: &[u8]) -> bool {
    let i = b.iter().take_while(|c| c.is_ascii_uppercase()).count();
    (3..=7).contains(&i) && i < b.len() && b[i] == b' '
}
