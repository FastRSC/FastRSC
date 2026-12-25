//! The ports' connections, each read and written by one task on one of the IO shards ([`crate::shard`]), which every
//! transport in the process shares; one task accepts per port. A connection's reader decodes frames and hands them to
//! the sink before it counts their bytes handled, so a host that waits for the count knows the frames are queued. Only
//! a test host looks connections up by client port; without one, a connection is let go once it has ended.
//!
//! Each port has its wire: the game port's is TCP, the WebSocket port's [`WebSocketWire`]. Connections of every port
//! share one accept ordinal, and nothing above the wire tells them apart.
//!
//! A connection from a peer [`TrustedPeers`] trusts is taken on only once it has said who its client is: on the game
//! port its PROXY header read, on the WebSocket port its upgrade, each within [`PREAMBLE`]; until then the world has
//! not seen it. A connection to a TCP port with an [`Opener`] is taken on once the opener has read what comes before
//! its stream. Every other connection is taken on as it is accepted, its peer its client.
//!
//! Either way a connection's bytes go out in the order handed over, and the game thread never waits: what the peer has
//! not taken yet waits in the connection's queue. Past [`MAX_QUEUED`] bytes handed over and not yet taken by its
//! writer (the frame being written, and the kernel's buffer, left out) the connection goes (U7).
//!
//! [`MAX_QUEUED`]: crate::conn::MAX_QUEUED

use crate::conn::{self, Conn, Sent};
use crate::event::{Connection, NetEvent, Sink, Transport};
use crate::frame::{Frame, FrameDecoder};
use crate::proxy::{self, Header};
use crate::seats::{Seat, Seats};
use crate::shard::{self, Shard};
use crate::trusted::{self, ProxyProtocol, Resolved, TrustedPeers};
use crate::ws::handshake::{self, Answer, Head};
use crate::ws::{self, Handshake, HttpConn, HttpService, Link, Options, Upgraded};
use crate::{Locked, Log};
use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;
use rustls::ServerConfig;
use std::any::Any;
use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::AbortHandle;

/// SslHandler's handshake timeout ([`ws::HANDSHAKE_TIMEOUT`]): a trusted peer's PROXY header or upgrade.
pub const PREAMBLE: Duration = Duration::from_millis(10_000);

/// The connections every transport of the process holds at once, from their accept to their end: past them one is
/// closed as it is accepted, and the world never sees it. A deliberate deviation (design §2, D-connection-cap).
pub const MOST_CONNECTIONS: usize = 32_768;

/// How long a connection has from its accept to its first packet that may be a login's.
pub const LOGIN_WITHIN: Duration = Duration::from_millis(30_000);

static PROCESS_SEATS: std::sync::LazyLock<Arc<Seats>> =
    std::sync::LazyLock::new(|| Seats::new(MOST_CONNECTIONS, usize::MAX));

/// Whether `f`, before a login, may be one: a packet of more than 10 bytes, or a forgotten password's of any length.
fn may_log_in(f: &Frame) -> bool {
    f.length > 10 || f.opcode == 4
}

/// The TLS context for a connection that opens with a TLS record, read as each connection arrives; none where the
/// port serves no TLS, and such a connection closes.
pub type TlsSupplier = Arc<dyn Fn() -> Option<Arc<ServerConfig>> + Send + Sync>;

/// The WebSocket port's wire ([`crate::ws`]).
#[derive(Clone)]
pub struct WebSocketWire {
    pub tls: TlsSupplier,
    /// How long a TLS handshake has.
    pub handshake_timeout: Duration,
    pub options: Options,
}

impl WebSocketWire {
    pub fn new(tls: TlsSupplier, options: Options) -> WebSocketWire {
        WebSocketWire { tls, handshake_timeout: ws::HANDSHAKE_TIMEOUT, options }
    }
}

/// What a port's [`Opener`] read of a connection.
pub struct Opened {
    /// The stream's bytes the opener read, which the decoder takes first.
    pub first: Vec<u8>,
    /// What the host is told of the connection ([`Connection::opened`]).
    pub note: Option<Arc<dyn Any + Send + Sync>>,
}

/// What a TCP port reads, and answers, of each connection before the host is told of it: a port that serves another
/// protocol beside the game's tells them apart here. Its timeouts are its own. None when the connection is not the
/// game's, which then closes. A port with one takes its peer for every connection's client.
pub type Opener =
    Arc<dyn Fn(TcpStream) -> Pin<Box<dyn Future<Output = Option<(TcpStream, Opened)>> + Send>> + Send + Sync>;

/// Where a WebSocket upgraded with a link's subprotocol goes, its client named.
pub trait BotLinks: Send + Sync {
    /// On the link's shard; what it does not start is closed.
    fn take(&self, link: PendingLink, host: String);
}

/// A connection's socket: plain, or under TLS.
pub enum Stream {
    Plain(TcpStream),
    Tls(Box<tokio_rustls::server::TlsStream<Prefixed>>),
}

/// A socket whose first bytes were read already and come first again.
pub struct Prefixed {
    first: Vec<u8>,
    at: usize,
    inner: TcpStream,
}

impl Prefixed {
    /// `inner`, with `first`, what was read of it already, coming first again.
    pub fn new(first: Vec<u8>, inner: TcpStream) -> Prefixed {
        Prefixed { first, at: 0, inner }
    }
}

impl AsyncRead for Prefixed {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        if self.at < self.first.len() {
            let n = std::cmp::min(buf.remaining(), self.first.len() - self.at);
            buf.put_slice(&self.first[self.at..self.at + n]);
            self.at += n;
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for Prefixed {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

impl AsyncRead for Stream {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Stream::Tls(s) => Pin::new(s).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Stream::Tls(s) => Pin::new(s).poll_write(cx, buf),
        }
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_write_vectored(cx, bufs),
            Stream::Tls(s) => Pin::new(s).poll_write_vectored(cx, bufs),
        }
    }

    fn is_write_vectored(&self) -> bool {
        matches!(self, Stream::Plain(_))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_flush(cx),
            Stream::Tls(s) => Pin::new(s).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Stream::Tls(s) => Pin::new(s).poll_shutdown(cx),
        }
    }
}

/// More of `stream` onto `buf`; whether it has ended.
async fn more<S: AsyncRead + Unpin>(stream: &mut S, buf: &mut Vec<u8>) -> io::Result<bool> {
    let mut b = [0u8; 4096];
    let n = stream.read(&mut b).await?;
    buf.extend_from_slice(&b[..n]);
    Ok(n == 0)
}

/// What a WebSocket port's first request opened.
pub enum Request {
    /// The upgraded link: its stream, what the upgrade settled, and what was read past its request.
    Link(Stream, Upgraded, Vec<u8>),
    /// A plain request on a routed port for `service`: the stream, and every byte read of it.
    Http(Stream, Vec<u8>, Arc<dyn HttpService>),
}

/// The connection's stream, once what a WebSocket needs first (a TLS handshake where it opens with a TLS record, the
/// HTTP upgrade) is done.
pub async fn open(mut tcp: TcpStream, wire: &WebSocketWire) -> io::Result<Request> {
    let mut buf = Vec::new();
    let mut ended = false;
    while buf.len() < 5 && !ended {
        ended = more(&mut tcp, &mut buf).await?;
    }
    let tls = ws::is_tls(&buf);
    let mut stream = if tls {
        let config = (wire.tls)().ok_or_else(|| io::Error::other("the port serves no TLS"))?;
        let socket = Prefixed { first: std::mem::take(&mut buf), at: 0, inner: tcp };
        // SslHandler's handshake timeout, from its handlerAdded, which OptionalSslHandler's swap at the first five
        // bytes calls (Netty 4.1.33 SslHandler.startHandshakeProcessing, applyHandshakeTimeout): past it the channel
        // closes.
        let accepted =
            tokio::time::timeout(wire.handshake_timeout, tokio_rustls::TlsAcceptor::from(config).accept(socket));
        Stream::Tls(Box::new(accepted.await.map_err(|_| io::Error::other("the TLS handshake took too long"))??))
    } else {
        Stream::Plain(tcp)
    };
    let mut reader = handshake::HeadReader::new();
    let (answer, rest) = loop {
        match reader.more(&buf, ended) {
            Head::Incomplete => ended = more(&mut stream, &mut buf).await?,
            Head::None => break (handshake::upgrade(&wire.options, None, tls), Vec::new()),
            Head::Lines { lines, used } => {
                break (handshake::upgrade(&wire.options, Some(&lines), tls), buf[used..].to_vec());
            }
        }
    };
    match answer {
        Answer::Upgraded { response, upgraded } => {
            stream.write_all(&response).await?;
            stream.flush().await?;
            Ok(Request::Link(stream, upgraded, rest))
        }
        Answer::Refused { response } => {
            stream.write_all(&response).await?;
            stream.flush().await?;
            Err(io::Error::other("no WebSocket upgrade"))
        }
        Answer::Dropped => Err(io::Error::other("no WebSocket upgrade")),
        Answer::Http { service } => Ok(Request::Http(stream, buf, service)),
    }
}

impl HttpConn for std::net::TcpStream {
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        std::net::TcpStream::set_read_timeout(self, timeout)
    }

    fn set_write_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        std::net::TcpStream::set_write_timeout(self, timeout)
    }

    fn shutdown_write(&mut self) -> io::Result<()> {
        self.shutdown(std::net::Shutdown::Write)
    }

    fn local_addr(&self) -> Option<SocketAddr> {
        std::net::TcpStream::local_addr(self).ok()
    }

    fn peer_addr(&self) -> Option<SocketAddr> {
        std::net::TcpStream::peer_addr(self).ok()
    }
}

/// A TLS connection read and written blocking, from a thread outside its shard, while the shard drives its socket.
struct BlockingTls {
    stream: Box<tokio_rustls::server::TlsStream<Prefixed>>,
    shard: tokio::runtime::Handle,
    timeout: Option<Duration>,
    write_timeout: Option<Duration>,
    local: Option<SocketAddr>,
    peer: Option<SocketAddr>,
}

/// `f` on `shard`, failing with `TimedOut` past `timeout`.
fn within<T>(
    shard: &tokio::runtime::Handle,
    timeout: Option<Duration>,
    f: impl Future<Output = io::Result<T>>,
) -> io::Result<T> {
    shard.block_on(async move {
        match timeout {
            Some(t) => tokio::time::timeout(t, f).await.unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into())),
            None => f.await,
        }
    })
}

impl io::Read for BlockingTls {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        within(&self.shard, self.timeout, self.stream.read(buf))
    }
}

impl io::Write for BlockingTls {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        within(&self.shard, self.write_timeout, self.stream.write(buf))
    }

    fn flush(&mut self) -> io::Result<()> {
        within(&self.shard, self.write_timeout, self.stream.flush())
    }
}

impl HttpConn for BlockingTls {
    fn set_read_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        self.timeout = timeout;
        Ok(())
    }

    fn set_write_timeout(&mut self, timeout: Option<Duration>) -> io::Result<()> {
        self.write_timeout = timeout;
        Ok(())
    }

    fn shutdown_write(&mut self) -> io::Result<()> {
        within(&self.shard, self.write_timeout, self.stream.shutdown())
    }

    fn local_addr(&self) -> Option<SocketAddr> {
        self.local
    }

    fn peer_addr(&self) -> Option<SocketAddr> {
        self.peer
    }
}

/// The plain HTTP connections a WebSocket port serves at once, each on a thread of its own: in all, and from one host
/// that is not a trusted peer.
pub const HTTP_MOST: usize = 1024;
pub const HTTP_PER_HOST: usize = 16;

/// Hands a plain request's connection to its service, on a thread of its own that holds `seat` while it serves: the
/// socket itself where it is in the clear, else its TLS read and written through the shard it was accepted on.
fn hand_http(stream: Stream, head: Vec<u8>, service: Arc<dyn HttpService>, seat: Seat, log: &Log) {
    let conn: Box<dyn HttpConn> = match stream {
        Stream::Plain(tcp) => {
            let Ok(tcp) = tcp.into_std() else { return };
            if tcp.set_nonblocking(false).is_err() {
                return;
            }
            Box::new(tcp)
        }
        Stream::Tls(tls) => {
            let socket = &tls.get_ref().0.inner;
            let (local, peer) = (socket.local_addr().ok(), socket.peer_addr().ok());
            Box::new(BlockingTls {
                stream: tls,
                shard: tokio::runtime::Handle::current(),
                timeout: None,
                write_timeout: None,
                local,
                peer,
            })
        }
    };
    let serve = move || {
        let _seat = seat;
        service.serve(conn, head);
    };
    if let Err(e) = std::thread::Builder::new().name("http".into()).spawn(serve) {
        log(&format!("no thread for an HTTP connection: {e}"));
    }
}

/// What a link's bytes are handed to; whether it reads on.
pub type Reader = Box<dyn FnMut(&[u8]) -> bool + Send>;

/// A WebSocket upgraded with a link's subprotocol, not yet read or written.
pub struct PendingLink {
    stream: Stream,
    link: Link,
    first: Vec<u8>,
    said: Arc<Handshake>,
    subprotocol: Option<String>,
    peer: SocketAddr,
    shard: Arc<Shard>,
    log: Log,
}

impl PendingLink {
    /// What the opening said of the client.
    pub fn handshake(&self) -> &Arc<Handshake> {
        &self.said
    }

    /// The subprotocol the upgrade settled on.
    pub fn subprotocol(&self) -> Option<&str> {
        self.subprotocol.as_deref()
    }

    pub fn peer(&self) -> SocketAddr {
        self.peer
    }

    /// Starts the link on its shard: the bytes of its binary frames to `read`, which says whether it reads on, and
    /// `ended` told once when it has ended. What is sent goes through the connection given back: its messages
    /// ([`Conn::message`]), a map link's frames ([`Conn::frame`]), its Close ([`Conn::close_with`]).
    pub fn start(self, read: Reader, ended: Box<dyn FnOnce() + Send>) -> Arc<Conn> {
        let host = trusted::host_address(trusted::of_peer(self.peer.ip()));
        let conn = Arc::new(Conn::on_shard(0, self.peer.port(), host, self.log, self.shard.clone()));
        let c = conn.clone();
        let PendingLink { stream, link, first, shard, .. } = self;
        // Made here, so that a task dropped unrun tells the link's end too.
        let ended = OnDrop(Some(ended));
        shard.spawn(async move {
            let _ended = ended;
            conn::drive(stream, &c, Some(link), &first, read).await;
            c.task_ended();
        });
        conn
    }
}

struct OnDrop(Option<Box<dyn FnOnce() + Send>>);

impl Drop for OnDrop {
    fn drop(&mut self) {
        if let Some(f) = self.0.take() {
            f();
        }
    }
}

/// `f`'s outcome, unless `conn` is to end at once first.
async fn unless_ended<F: Future>(f: F, conn: &Conn) -> Option<F::Output> {
    let mut f = pin!(f);
    let mut ended = pin!(conn.ended_early());
    std::future::poll_fn(|cx| {
        if let Poll::Ready(out) = f.as_mut().poll(cx) {
            return Poll::Ready(Some(out));
        }
        ended.as_mut().poll(cx).map(|()| None)
    })
    .await
}

struct Inner {
    host_gate: bool,
    log: Log,
    /// Whose word on a connection's client is taken; upstream's, none, unless set.
    addresses: Mutex<Arc<dyn TrustedPeers>>,
    preamble: Mutex<Duration>,
    /// The connections held at once, the process's unless a test set its own.
    seats: Mutex<Arc<Seats>>,
    /// [`LOGIN_WITHIN`]; none for a test host, whose world's time is not the wall's.
    login_within: Mutex<Option<Duration>>,
    /// The address every port binds from now on; none, the default, for every interface, as upstream binds.
    bind_address: Mutex<Option<IpAddr>>,
    bot_links: Mutex<Option<Arc<dyn BotLinks>>>,
    /// Every connection a test host may still ask about, by the port it reached and its client port, until
    /// forgotten; empty without a host gate.
    by_client_port: Mutex<HashMap<(u16, u16), Arc<Live>>>,
    moved: Condvar,
    /// The connections not yet ended, which closing the transport ends.
    open: Mutex<HashMap<u32, Arc<Live>>>,
    /// The trusted peers' connections still saying who their client is, and those an opener has yet, which closing
    /// the transport ends.
    preambles: Mutex<HashMap<u64, AbortHandle>>,
    next_preamble: AtomicU64,
    /// Each port's accepting task, and what tells its end.
    ports: Mutex<Vec<(AbortHandle, Arc<Stopped>)>>,
    port: OnceLock<u16>,
    sink: OnceLock<Sink>,
    next_ordinal: AtomicU32,
    closing: AtomicBool,
    /// Whether this transport holds the shards, from its first port to its close.
    holds_shards: Mutex<bool>,
    /// The plain HTTP connections its WebSocket ports hand to their services.
    http: Arc<Seats>,
}

/// Told once a port's accepting task has ended and its socket is closed.
#[derive(Default)]
struct Stopped {
    done: Mutex<bool>,
    told: Condvar,
}

struct TellStopped(Arc<Stopped>);

impl Drop for TellStopped {
    fn drop(&mut self) {
        *self.0.done.locked() = true;
        self.0.told.notify_all();
    }
}

/// One connection of a port's.
struct Live {
    me: Weak<Live>,
    inner: Arc<Inner>,
    conn: Arc<Conn>,
    listen_port: u16,
    accepted: Instant,
    web_socket: bool,
    handshake: OnceLock<Arc<Handshake>>,
    /// What its port's opener said of it; none for none.
    opened: Option<Arc<dyn Any + Send + Sync>>,
    decoder: FrameDecoder,
    handled: AtomicU64,
    joined: AtomicBool,
    closed: AtomicBool,
    ended: AtomicBool,
    /// Its place in the connections held, given back as it is aborted.
    seat: Mutex<Option<Seat>>,
    login_seen: AtomicBool,
}

impl Live {
    fn me(&self) -> Arc<dyn Connection> {
        self.me.upgrade().expect("a connection in use is held")
    }

    fn sink(&self, e: NetEvent) {
        (self.inner.sink.get().expect("a port is opened after the sink is set"))(e)
    }

    /// What the peer sent: frames to the sink, then their bytes counted. False when they broke the decoder, and the
    /// connection is to end.
    fn read(&self, bytes: &[u8]) -> bool {
        let joined = self.joined.load(Ordering::SeqCst);
        self.decoder.feed(bytes, joined, &mut |f| {
            if may_log_in(&f) {
                self.login_seen.store(true, Ordering::SeqCst);
            }
            let wire = f.wire_bytes as u64;
            self.sink(NetEvent::Read(self.me(), f));
            self.handled.fetch_add(wire, Ordering::SeqCst);
        });
        // RSCConnectionHandler.exceptionCaught closes the channel (RSCConnectionHandler.java:217-220).
        !self.decoder.broken()
    }

    /// Ends it at once and wakes its task, which writes nothing more. Any thread.
    fn abort(&self) {
        self.conn.abort();
        self.inner.open.locked().remove(&self.conn.ordinal);
        drop(self.seat.locked().take());
    }

    /// The read side's end, once: the world told, then the connection closed.
    fn end(&self) {
        if self.ended.swap(true, Ordering::SeqCst) {
            return;
        }
        // The event goes out before the flag: a connection seen closed has its Closed in the sink already, which a
        // lockstep host's wait for input relies on (GameServer.awaitInput).
        self.sink(NetEvent::Closed(self.me()));
        self.closed.store(true, Ordering::SeqCst);
        drop(self.inner.by_client_port.locked());
        self.inner.moved.notify_all();
        self.abort();
    }
}

/// Ends its connection when its task ends, however it ends.
struct Ends(Arc<Live>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.conn.task_ended();
        self.0.end();
    }
}

impl Connection for Live {
    fn ordinal(&self) -> u32 {
        self.conn.ordinal
    }

    fn client_port(&self) -> u16 {
        self.conn.client_port
    }

    fn host_address(&self) -> String {
        self.conn.host_address.clone()
    }

    fn accepted(&self) -> Instant {
        self.accepted
    }

    fn bytes_handled(&self) -> u64 {
        self.handled.load(Ordering::SeqCst)
    }

    fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    fn write(&self, bytes: Vec<u8>) {
        self.conn.write(bytes);
        if self.conn.aborted() {
            self.inner.open.locked().remove(&self.conn.ordinal);
        }
    }

    fn write_lent(&self, buf: Vec<u8>, length: usize, sent: Sent) {
        self.conn.write_lent(buf, length, sent);
        if self.conn.aborted() {
            self.inner.open.locked().remove(&self.conn.ordinal);
        }
    }

    fn bytes_written(&self) -> u64 {
        self.conn.written()
    }

    fn closing(&self) -> bool {
        self.conn.closing()
    }

    /// A WebSocket's wire still opening (a TLS handshake, an HTTP upgrade) has sent nothing, so the socket goes now,
    /// as channelRegistered's refusal closes the channel at once (RSCConnectionHandler.java:129-133).
    fn close(&self) {
        self.conn.close();
    }

    fn close_after_writes(&self) {
        self.conn.close_after_writes();
    }

    fn joined(&self, joined: bool) {
        self.joined.store(joined, Ordering::SeqCst);
    }

    fn named(&self, player: &str) {
        self.conn.named(player);
    }

    fn authentic(&self, isaac: Isaac, check: Option<OpcodeCheck>) {
        self.decoder.authentic(isaac, check);
    }

    fn plain(&self, framing: Framing) {
        self.decoder.plain(framing);
    }

    fn client(&self) -> Client {
        self.decoder.client()
    }

    fn web_socket(&self) -> bool {
        self.web_socket
    }

    fn handshake(&self) -> Option<Arc<Handshake>> {
        self.handshake.get().cloned()
    }

    fn opened(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        self.opened.clone()
    }
}

/// What a connection is taken on with.
struct Taken {
    shard: Arc<Shard>,
    peer: SocketAddr,
    listen_port: u16,
    /// Its client's address; none for its peer's.
    host: Option<String>,
    web_socket: bool,
    note: Option<Arc<dyn Any + Send + Sync>>,
    at: Instant,
    /// Its place in the connections held, from its accept.
    seat: Seat,
}

impl Inner {
    fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    fn addresses(&self) -> Arc<dyn TrustedPeers> {
        self.addresses.locked().clone()
    }

    /// The connection, with the next accept ordinal, and the world told of it.
    fn accepted(self: &Arc<Inner>, t: Taken) -> Arc<Live> {
        let host = t.host.unwrap_or_else(|| trusted::host(trusted::of_peer(t.peer.ip())));
        let shard = t.shard.clone();
        let ordinal = self.next_ordinal.fetch_add(1, Ordering::SeqCst);
        let live = Arc::new_cyclic(|me| Live {
            me: me.clone(),
            inner: self.clone(),
            conn: Arc::new(Conn::on_shard(ordinal, t.peer.port(), host, self.log.clone(), t.shard)),
            listen_port: t.listen_port,
            accepted: t.at,
            web_socket: t.web_socket,
            handshake: OnceLock::new(),
            opened: t.note,
            decoder: FrameDecoder::new(),
            handled: AtomicU64::new(0),
            joined: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            seat: Mutex::new(Some(t.seat)),
            login_seen: AtomicBool::new(false),
        });
        self.open.locked().insert(ordinal, live.clone());
        self.login_deadline(&shard, &live, t.at);
        live.sink(NetEvent::Accepted(live.clone()));
        if self.host_gate {
            self.by_client_port.locked().insert((live.listen_port, live.conn.client_port), live.clone());
            self.moved.notify_all();
        }
        live
    }

    /// Ends `live` once the login deadline from its accept `at` has gone by with no packet that may be a login's,
    /// the world seeing it closed. A deliberate deviation (design §2, D-login-deadline).
    fn login_deadline(&self, shard: &Arc<Shard>, live: &Arc<Live>, at: Instant) {
        let Some(within) = *self.login_within.locked() else { return };
        let live = Arc::downgrade(live);
        shard.spawn(async move {
            tokio::time::sleep(within.saturating_sub(at.elapsed())).await;
            if let Some(l) = live.upgrade()
                && !l.login_seen.load(Ordering::SeqCst)
            {
                l.abort();
            }
        });
    }

    /// A seat for a connection just accepted; none past the connections held at once.
    fn seat(&self) -> Option<Seat> {
        self.seats.locked().clone().take(None)
    }

    /// Runs `task` on `shard` as a connection the world has not seen yet, which closing the transport ends.
    fn preamble<F>(self: &Arc<Inner>, shard: &Arc<Shard>, task: impl FnOnce(Preamble) -> F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let id = self.next_preamble.fetch_add(1, Ordering::SeqCst);
        let mut preambles = self.preambles.locked();
        let handle = shard.spawn(task(Preamble { inner: self.clone(), id }));
        preambles.insert(id, handle.abort_handle());
        drop(preambles);
        if self.closing() {
            handle.abort();
        }
    }

    /// After a failed accept on `port`: the failure is logged and the next accept comes a second on, as upstream's
    /// server channel stays open after an IOException and its acceptor stops reading for a second (Netty 4.1.33
    /// AbstractNioMessageChannel.closeOnReadError, ServerBootstrapAcceptor.exceptionCaught): a descriptor limit or a
    /// short memory fails an accept, not the port.
    async fn accept_again(&self, port: u16, e: io::Error) {
        (self.log)(&format!("accepting on port {} failed, accepting again in 1 s: {}", port, e));
        tokio::time::sleep(Duration::from_secs(1)).await;
    }

    async fn accept_tcp(self: Arc<Inner>, listener: std::net::TcpListener, opener: Option<Opener>) {
        let Ok(listener) = TcpListener::from_std(listener) else { return };
        let listen_port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        while !self.closing() {
            let (stream, peer) = match listener.accept().await {
                Ok(accepted) => accepted,
                Err(e) => {
                    self.accept_again(listen_port, e).await;
                    continue;
                }
            };
            let at = Instant::now();
            let Some(seat) = self.seat() else { continue };
            let (Ok(shard), Ok(stream)) = (shard::next(), stream.into_std()) else { continue };
            let taken =
                Taken { shard: shard.clone(), peer, listen_port, host: None, web_socket: false, note: None, at, seat };
            if let Some(opener) = opener.clone() {
                self.preamble(&shard, |p| p.opened(stream, opener, taken));
                continue;
            }
            let addresses = self.addresses();
            if addresses.proxy_protocol() != ProxyProtocol::Off && addresses.trusts(trusted::of_peer(peer.ip())) {
                self.preamble(&shard, |p| p.proxied(stream, taken));
                continue;
            }
            // The kernel sizes the socket buffers, where upstream sets 10,000 bytes each way (Server.java:510-511,
            // :537-538, :553-554): timing only, as the queue's hold-back is (U7).
            let _ = stream.set_nodelay(true);
            let live = self.accepted(taken);
            // Made here, so that a task dropped unrun ends its connection too.
            let ends = Ends(live.clone());
            shard.spawn(async move {
                let l = &ends.0;
                let Ok(stream) = TcpStream::from_std(stream) else { return };
                conn::drive(stream, &l.conn, None, &[], |b| l.read(b)).await;
            });
            if self.closing() {
                // A close of the transport while this one was taken on may have looked for it before it was open.
                live.abort();
            }
        }
    }

    async fn accept_ws(self: Arc<Inner>, listener: std::net::TcpListener, wire: WebSocketWire) {
        let Ok(listener) = TcpListener::from_std(listener) else { return };
        let listen_port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        let wire = Arc::new(wire);
        while !self.closing() {
            let (stream, peer) = match listener.accept().await {
                Ok(accepted) => accepted,
                Err(e) => {
                    self.accept_again(listen_port, e).await;
                    continue;
                }
            };
            let at = Instant::now();
            let Some(seat) = self.seat() else { continue };
            let (Ok(shard), Ok(stream)) = (shard::next(), stream.into_std()) else { continue };
            let _ = stream.set_nodelay(true);
            let taken =
                Taken { shard: shard.clone(), peer, listen_port, host: None, web_socket: true, note: None, at, seat };
            let wire = wire.clone();
            if self.addresses().trusts(trusted::of_peer(peer.ip()))
                || self.bot_links.locked().is_some()
                || wire.options.routes.is_some()
            {
                self.preamble(&shard, |p| p.upgraded(stream, wire, taken));
                continue;
            }
            let live = self.accepted(taken);
            let ends = Ends(live.clone());
            let preamble = *self.preamble.locked();
            shard.spawn(async move {
                let l = &ends.0;
                let Ok(stream) = TcpStream::from_std(stream) else { return };
                // A close before the wire has opened ends it at once: nothing has gone out. The upgrade, TLS
                // handshake and head both, is done within the preamble's deadline or the connection closes, a
                // deliberate deviation (design §2, D-ws-upgrade-deadline).
                let opened = tokio::time::timeout(preamble, open(stream, &wire));
                let Some(Ok(Ok(Request::Link(stream, up, first)))) = unless_ended(opened, &l.conn).await else {
                    return;
                };
                let _ = l.handshake.set(Arc::new(up.said));
                let link = Link::new(up.deflate, up.subprotocol.as_deref());
                conn::drive(stream, &l.conn, Some(link), &first, |b| l.read(b)).await;
            });
            if self.closing() {
                live.abort();
            }
        }
    }
}

/// A connection the world has not seen yet.
struct Preamble {
    inner: Arc<Inner>,
    id: u64,
}

impl Drop for Preamble {
    fn drop(&mut self) {
        self.inner.preambles.locked().remove(&self.id);
    }
}

impl Preamble {
    /// Takes the connection on: the world is told, and it is no longer the transport's to end as a preamble.
    fn take_on(self, t: Taken) -> Option<Arc<Live>> {
        if self.inner.closing() {
            return None;
        }
        let live = self.inner.accepted(t);
        let inner = self.inner.clone();
        drop(self);
        if inner.closing() {
            live.abort();
        }
        Some(live)
    }

    /// A connection to a port with an opener: taken on once `opener` has opened it, else closed.
    async fn opened(self, stream: std::net::TcpStream, opener: Opener, mut t: Taken) {
        let Ok(stream) = TcpStream::from_std(stream) else { return };
        let Some((stream, opened)) = opener(stream).await else { return };
        t.note = opened.note;
        self.take_on_tcp(stream, t, opened.first).await;
    }

    async fn take_on_tcp(self, stream: TcpStream, t: Taken, first: Vec<u8>) {
        let _ = stream.set_nodelay(true);
        let Some(live) = self.take_on(t) else { return };
        let _ends = Ends(live.clone());
        // The stream's first bytes, read before its task reads the socket, as the socket's are taken.
        if first.is_empty() || live.read(&first) {
            conn::drive(stream, &live.conn, None, &[], |b| live.read(b)).await;
        }
    }

    /// A trusted peer's connection to the game port: its PROXY header read before the world sees it, the client the
    /// one it names; with none, refused when `proxy_protocol` requires one, else its peer is its client and the bytes
    /// read looking for one are its stream's first. Refused for a header malformed or not sent in time.
    async fn proxied(self, stream: std::net::TcpStream, mut t: Taken) {
        let Ok(mut stream) = TcpStream::from_std(stream) else { return };
        let peer = trusted::of_peer(t.peer.ip());
        let addresses = self.inner.addresses();
        let preamble = *self.inner.preamble.locked();
        let read = async {
            let mut buf = Vec::new();
            let mut ended = false;
            loop {
                match proxy::read(&buf, ended) {
                    proxy::Read::Incomplete => match more(&mut stream, &mut buf).await {
                        Ok(e) => ended = e,
                        Err(e) => return Err(e.to_string()),
                    },
                    proxy::Read::Done { header, used } => return Ok((header, buf[used..].to_vec())),
                    proxy::Read::Refused { refusal, .. } => return Err(refusal.message().to_string()),
                }
            }
        };
        let read = match tokio::time::timeout(preamble, read).await {
            Ok(r) => r,
            Err(_) => Err(format!("no PROXY header within {} ms", preamble.as_millis())),
        };
        // Under public_clients_only a trusted peer names its client or is refused, under optional too, a
        // deliberate deviation (design §2, D-public-clients).
        let public = if addresses.public_only() { " (public_clients_only)" } else { "" };
        let required = addresses.proxy_protocol() == ProxyProtocol::Required || addresses.public_only();
        let taken: Result<(String, Vec<u8>), String> = match read {
            Err(why) => Err(why),
            Ok((Header::Proxied(client), _)) if !addresses.admits(client) => Err(format!(
                "a PROXY header naming {}, not a public address (public_clients_only)",
                trusted::host_address(client)
            )),
            Ok((Header::Proxied(client), rest)) => Ok((trusted::host(client), rest)),
            // A health check of the proxy's own, or a client it cannot name: no player's, under required.
            Ok((Header::Local, _)) if required => Err(format!("a PROXY header naming no client{}", public)),
            Ok((Header::Local, rest)) => Ok((trusted::host(peer), rest)),
            Ok((Header::Absent(mut first), rest)) if !required => {
                first.extend_from_slice(&rest);
                Ok((trusted::host(peer), first))
            }
            Ok((Header::Absent(_), _)) => Err(format!("no PROXY header{}", public)),
        };
        match taken {
            Ok((host, first)) => {
                t.host = Some(host);
                self.take_on_tcp(stream, t, first).await;
            }
            Err(why) => {
                if !self.inner.closing() {
                    (self.inner.log)(&format!("refusing a connection from {}: {}", trusted::host_address(peer), why));
                }
            }
        }
    }

    /// A WebSocket opened before the world sees it, a trusted peer's so that its client is the one the upgrade's
    /// headers name ([`TrustedPeers::resolve`]): refused for a header it sends malformed, or an upgrade not done in
    /// time. One upgraded with a link's subprotocol goes to the transport's [`BotLinks`].
    async fn upgraded(self, stream: std::net::TcpStream, wire: Arc<WebSocketWire>, mut t: Taken) {
        let Ok(stream) = TcpStream::from_std(stream) else { return };
        let peer = trusted::of_peer(t.peer.ip());
        let preamble = *self.inner.preamble.locked();
        let Ok(Ok(opened)) = tokio::time::timeout(preamble, open(stream, &wire)).await else { return };
        if self.inner.closing() {
            return;
        }
        let (stream, up, first) = match opened {
            Request::Link(stream, up, first) => (stream, up, first),
            Request::Http(stream, head, service) => {
                // A trusted peer speaks for many clients: it is counted in all alone.
                let from = (!self.inner.addresses().trusts(peer)).then_some(peer);
                if let Some(seat) = self.inner.http.take(from) {
                    hand_http(stream, head, service, seat, &self.inner.log);
                }
                return;
            }
        };
        let said = Arc::new(up.said);
        match self.inner.addresses().resolve(peer, &|name| said.headers.get(name).cloned()) {
            Resolved::Client(client) => t.host = Some(trusted::host(client)),
            Resolved::Refused(why) => {
                (self.inner.log)(&format!("refusing a WebSocket from {}: {}", trusted::host_address(peer), why));
                return;
            }
        }
        let (link, bots) = match up.route {
            Some(route) => (Link::strict(up.deflate), Some(route.links.clone())),
            None => {
                let bots = self.inner.bot_links.locked().clone();
                let transport = ws::transport_link(up.subprotocol.as_deref());
                (Link::new(up.deflate, up.subprotocol.as_deref()), bots.filter(|_| transport))
            }
        };
        if let Some(bots) = bots {
            let host = t.host.take().unwrap_or_default();
            let log = self.inner.log.clone();
            drop(self);
            bots.take(
                PendingLink {
                    stream,
                    link,
                    first,
                    said,
                    subprotocol: up.subprotocol,
                    peer: t.peer,
                    shard: t.shard,
                    log,
                },
                host,
            );
            return;
        }
        let Some(live) = self.take_on(t) else { return };
        let _ends = Ends(live.clone());
        let _ = live.handshake.set(said);
        conn::drive(stream, &live.conn, Some(link), &first, |b| live.read(b)).await;
    }
}

pub struct SocketTransport {
    inner: Arc<Inner>,
}

impl SocketTransport {
    /// `host_gate`: whether a test host waits on connections by client port ([`Transport::connection_from`],
    /// [`Transport::await_accepted`]). `log`: where a port's failed accept, and a connection refused or dropped, is
    /// told.
    pub fn new(host_gate: bool, log: Log) -> SocketTransport {
        SocketTransport {
            inner: Arc::new(Inner {
                host_gate,
                log,
                addresses: Mutex::new(Arc::new(trusted::NoPeers)),
                preamble: Mutex::new(PREAMBLE),
                seats: Mutex::new(PROCESS_SEATS.clone()),
                login_within: Mutex::new((!host_gate).then_some(LOGIN_WITHIN)),
                bind_address: Mutex::new(None),
                bot_links: Mutex::new(None),
                by_client_port: Mutex::new(HashMap::new()),
                moved: Condvar::new(),
                open: Mutex::new(HashMap::new()),
                preambles: Mutex::new(HashMap::new()),
                next_preamble: AtomicU64::new(0),
                ports: Mutex::new(Vec::new()),
                port: OnceLock::new(),
                sink: OnceLock::new(),
                next_ordinal: AtomicU32::new(0),
                closing: AtomicBool::new(false),
                holds_shards: Mutex::new(false),
                http: Seats::new(HTTP_MOST, HTTP_PER_HOST),
            }),
        }
    }

    /// Whose word on a connection's client is taken, for connections accepted from now on.
    pub fn trust(&self, addresses: Arc<dyn TrustedPeers>) {
        *self.inner.addresses.locked() = addresses;
    }

    /// Binds the ports opened from now on to `address` alone (`bind_address`); none for every interface.
    pub fn bind_to(&self, address: Option<IpAddr>) {
        *self.inner.bind_address.locked() = address;
    }

    /// WebSockets upgraded with the bot transport's subprotocol go to `links` (docs/bot-transport.md §3.1): every
    /// WebSocket is then opened before the world sees it, as a trusted peer's is, so that one carrying links never
    /// reaches the world. A deliberate deviation (design §2, D-bot-transport).
    pub fn bot_links(&self, links: Arc<dyn BotLinks>) {
        *self.inner.bot_links.locked() = Some(links);
    }

    /// The next accept ordinal, which every port of the world shares: a bot channel's too.
    pub fn take_ordinal(&self) -> u32 {
        self.inner.next_ordinal.fetch_add(1, Ordering::SeqCst)
    }

    /// How long a trusted peer has to say who its client is; for a test.
    pub fn preamble(&self, within: Duration) {
        *self.inner.preamble.locked() = within;
    }

    /// At most `most` connections of this transport's at once, apart from the process's; for a test.
    pub fn most_connections(&self, most: usize) {
        *self.inner.seats.locked() = Seats::new(most, usize::MAX);
    }

    /// How long a connection has to send a packet that may be a login's; for a test.
    pub fn login_within(&self, within: Duration) {
        *self.inner.login_within.locked() = Some(within);
    }

    /// [`Transport::start`], each connection to the port opened by `opener` before the host is told of it.
    pub fn start_with(&self, port: u16, sink: Sink, opener: Option<Opener>) -> io::Result<()> {
        let _ = self.inner.sink.set(sink);
        let listener = self.bind(port)?;
        let _ = self.inner.port.set(listener.local_addr()?.port());
        let inner = self.inner.clone();
        self.accepting(|| inner.accept_tcp(listener, opener))
    }

    /// Another port, its connections through `wire`; after the start. The port it took.
    pub fn listen(&self, port: u16, wire: WebSocketWire) -> io::Result<u16> {
        let listener = self.bind(port)?;
        let took = listener.local_addr()?.port();
        let inner = self.inner.clone();
        self.accepting(|| inner.accept_ws(listener, wire))?;
        Ok(took)
    }

    fn bind(&self, port: u16) -> io::Result<std::net::TcpListener> {
        let address = *self.inner.bind_address.locked();
        // Every interface, as upstream binds: IPv6's wildcard, which takes IPv4 too, where there is IPv6.
        let listener = match address {
            Some(a) => std::net::TcpListener::bind(SocketAddr::new(a, port))?,
            None => std::net::TcpListener::bind(SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port))
                .or_else(|_| std::net::TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port)))?,
        };
        listener.set_nonblocking(true)?;
        let mut holds = self.inner.holds_shards.locked();
        if !*holds {
            shard::hold();
            *holds = true;
        }
        Ok(listener)
    }

    fn accepting<F: Future<Output = ()> + Send + 'static>(&self, task: impl FnOnce() -> F) -> io::Result<()> {
        let stopped = Arc::new(Stopped::default());
        let tell = TellStopped(stopped.clone());
        let task = task();
        let handle = shard::next()?.spawn(async move {
            let _tell = tell;
            task.await;
        });
        self.inner.ports.locked().push((handle.abort_handle(), stopped));
        Ok(())
    }

    /// The connections not yet ended: those over TCP, then those over WebSocket. Any thread.
    pub fn open_by_wire(&self) -> [usize; 2] {
        let mut out = [0; 2];
        for c in self.inner.open.locked().values() {
            out[usize::from(c.web_socket)] += 1;
        }
        out
    }

    /// The queue and task of the connection from `client_port` to `listen_port`; for a test host.
    pub fn conn_from(&self, listen_port: u16, client_port: u16) -> Option<Arc<Conn>> {
        self.require_host_gate();
        self.inner.by_client_port.locked().get(&(listen_port, client_port)).map(|c| c.conn.clone())
    }

    fn require_host_gate(&self) {
        assert!(self.inner.host_gate, "connections are looked up by client port only for a test host");
    }
}

impl Transport for SocketTransport {
    fn start(&self, port: u16, sink: Sink) -> io::Result<()> {
        self.start_with(port, sink, None)
    }

    fn port(&self) -> u16 {
        *self.inner.port.get().expect("started")
    }

    fn connection_from(&self, listen_port: u16, client_port: u16) -> Option<Arc<dyn Connection>> {
        self.require_host_gate();
        self.inner.by_client_port.locked().get(&(listen_port, client_port)).map(|c| c.clone() as Arc<dyn Connection>)
    }

    fn host_connections(&self) -> Vec<Arc<dyn Connection>> {
        self.require_host_gate();
        self.inner.by_client_port.locked().values().map(|c| c.clone() as Arc<dyn Connection>).collect()
    }

    fn await_accepted(&self, listen_port: u16, client_port: u16, timeout: Duration) -> Option<Arc<dyn Connection>> {
        self.require_host_gate();
        let deadline = Instant::now() + timeout;
        let mut by = self.inner.by_client_port.locked();
        loop {
            if let Some(c) = by.get(&(listen_port, client_port)) {
                return Some(c.clone());
            }
            let left = deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
            by = self.inner.moved.wait_timeout(by, left).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
    }

    fn forget(&self, listen_port: u16, client_port: u16) {
        self.require_host_gate();
        let mut by = self.inner.by_client_port.locked();
        if by.get(&(listen_port, client_port)).is_some_and(|c| c.closed()) {
            by.remove(&(listen_port, client_port));
        }
    }

    fn close(&self) {
        self.inner.closing.store(true, Ordering::SeqCst);
        let ports = std::mem::take(&mut *self.inner.ports.locked());
        for (handle, _) in &ports {
            handle.abort();
        }
        // Each port is closed once its task has ended, on its shard: a moment, unless this is that shard's thread.
        for (_, stopped) in &ports {
            let done = stopped.done.locked();
            let _ = stopped.told.wait_timeout_while(done, Duration::from_secs(1), |done| !*done);
        }
        let preambles: Vec<AbortHandle> = self.inner.preambles.locked().values().cloned().collect();
        for p in preambles {
            p.abort();
        }
        let open: Vec<Arc<Live>> = self.inner.open.locked().values().cloned().collect();
        for c in open {
            c.abort();
        }
        let mut holds = self.inner.holds_shards.locked();
        if *holds {
            *holds = false;
            shard::release();
        }
    }
}

impl Drop for SocketTransport {
    fn drop(&mut self) {
        self.close();
    }
}
