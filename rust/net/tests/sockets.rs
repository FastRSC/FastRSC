//! The game port's connections over real sockets, as Java's `SocketTransportTest` holds `SocketTransport`: every
//! connection's bytes in order, the queue's bound, the closes, the shards' wakes and their end. Where a Java test
//! looked at a selector's keys or a writer's thread, these look at what the connection's task says of itself
//! ([`Conn::mid_write`], [`Conn::kept`], [`Conn::let_go`]) and at the process's threads.

mod common;

use common::{Events, describe, kept, packet, quiet, until};
use fastrsc_net::conn::{Conn, MAX_QUEUED};
use fastrsc_net::event::{Connection, NetEvent, Transport};
use fastrsc_net::frame::{Frame, FrameDecoder};
use fastrsc_net::memory::MemoryTransport;
use fastrsc_net::shard;
use fastrsc_net::socket::{Opened, Opener, SocketTransport, WebSocketWire};
use fastrsc_net::ws::Options;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const SOON: Duration = Duration::from_secs(10);

/// The shards are the process's: one test at a time holds them.
fn alone() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Host {
    t: SocketTransport,
    events: Arc<Events>,
    lines: Arc<Mutex<Vec<String>>>,
}

fn host() -> Host {
    let (log, lines) = kept();
    let t = SocketTransport::new(true, log);
    let events = Events::new();
    t.start(0, events.sink()).unwrap();
    Host { t, events, lines }
}

impl Host {
    fn connect(&self) -> (TcpStream, Arc<dyn Connection>, Arc<Conn>) {
        self.connect_to(self.t.port())
    }

    fn connect_to(&self, port: u16) -> (TcpStream, Arc<dyn Connection>, Arc<Conn>) {
        let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(SOON)).unwrap();
        s.set_nodelay(true).unwrap();
        let from = s.local_addr().unwrap().port();
        let c = self.t.await_accepted(port, from, SOON).expect("accepted");
        let conn = self.t.conn_from(port, from).expect("its queue");
        (s, c, conn)
    }
}

fn shard_of(conn: &Conn) -> usize {
    conn.shard().expect("a port's connection is a shard's").index
}

fn read_exactly(s: &mut TcpStream, n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    s.read_exact(&mut b).unwrap();
    b
}

/// What is left of the stream, to its end.
fn read_to_end(s: &mut TcpStream) -> Vec<u8> {
    let mut b = Vec::new();
    s.read_to_end(&mut b).unwrap();
    b
}

/// A custom login cut across two writes, then frames of 4, 0 and 2 bytes, cut anywhere.
const CHUNKS: [&str; 5] = [
    "003000aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa0005bb01",
    "0203040001",
    "f80003c0",
    "ffee",
];

/// A memory connection's frames and counts are a socket's.
#[test]
fn frames_and_counts_are_a_sockets() {
    let _alone = alone();
    let h = host();
    let (mut s, c, _) = h.connect();
    for chunk in CHUNKS {
        s.write_all(&common::bytes(chunk)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
    }
    // Each count is made after its frame is handed over: once all four are, the socket's count is theirs.
    until(SOON, "the frames' bytes counted", || c.bytes_handled() >= 65);
    let mut socket = h.events.described();
    socket.push(format!("handled {}", c.bytes_handled()));
    h.t.close();

    let events = Events::new();
    let t = MemoryTransport::new(quiet());
    t.start(0, events.sink()).unwrap();
    let m = t.connect(43594, "127.0.0.1");
    for chunk in CHUNKS {
        m.receive(&common::bytes(chunk));
    }
    let mut memory = events.described();
    memory.push(format!("handled {}", m.bytes_handled()));
    assert_eq!(socket.len(), 6, "{socket:?}");
    assert_eq!(socket, memory);
}

/// Under held wakes, more connections than wake a shard, on every shard, are each handed two writes and the last of
/// them a close after its writes; once the hold ends every peer reads its bytes in order, then the end of the stream.
#[test]
fn held_wakes_deliver_every_connection_its_bytes_in_order() {
    let _alone = alone();
    let h = host();
    let peers: Vec<_> = (0..80).map(|_| h.connect()).collect();
    let mut per_shard = [0u32; 4];
    for (_, _, conn) in &peers {
        per_shard[shard_of(conn)] += 1;
    }
    for (i, n) in per_shard.iter().enumerate() {
        assert!(*n == 0 || *n > shard::WAKE_EVERY, "shard {i} has {n}");
    }
    shard::hold_wakes();
    for (i, (_, c, _)) in peers.iter().enumerate() {
        c.write(vec![i as u8, 1]);
        c.write(vec![i as u8, 2, 3]);
    }
    peers[79].1.close_after_writes();
    shard::wake_held();
    let mut peers = peers;
    for (i, (s, _, _)) in peers.iter_mut().enumerate() {
        assert_eq!(read_exactly(s, 5), [i as u8, 1, i as u8, 2, 3], "peer {i}");
    }
    assert_eq!(read_to_end(&mut peers[79].0), [0u8; 0], "the close after its writes");
    h.t.close();
}

/// Under held wakes, fewer connections handed to each idle shard than wake it: the end of the hold is the only wake,
/// and every peer reads its bytes once it comes.
#[test]
fn the_end_of_a_hold_wakes_the_shards_it_owes() {
    let _alone = alone();
    let h = host();
    let mut peers: Vec<_> = (0..8).map(|_| h.connect()).collect();
    // The shards back asleep, nothing left to read.
    std::thread::sleep(Duration::from_millis(200));
    shard::hold_wakes();
    for (i, (_, c, _)) in peers.iter().enumerate() {
        c.write(vec![i as u8, 7]);
    }
    // Nothing wakes a shard before the hold ends.
    std::thread::sleep(Duration::from_millis(200));
    for (i, (s, _, conn)) in peers.iter().enumerate() {
        s.set_nonblocking(true).unwrap();
        let mut b = [0u8; 2];
        assert!((&*s).read(&mut b).is_err(), "peer {i} read before the hold ended");
        assert_eq!(conn.kept(), 1, "peer {i}'s write waits");
        s.set_nonblocking(false).unwrap();
    }
    shard::wake_held();
    for (i, (s, _, _)) in peers.iter_mut().enumerate() {
        assert_eq!(read_exactly(s, 2), [i as u8, 7], "peer {i}");
    }
    h.t.close();
}

#[test]
fn the_peer_closing_ends_the_connection_and_its_task() {
    let _alone = alone();
    let h = host();
    let (s, c, conn) = h.connect();
    assert!(!c.closed() && !c.closing());
    drop(s);
    h.events.closed(&c);
    until(SOON, "the task ended", || conn.let_go());
    assert!(c.closed() && c.closing());
    assert_eq!(h.t.open_by_wire(), [0, 0]);
    h.t.close();
}

#[test]
fn closing_the_transport_ends_every_connection() {
    let _alone = alone();
    let h = host();
    let mut peers: Vec<_> = (0..3).map(|_| h.connect()).collect();
    assert_eq!(h.t.open_by_wire(), [3, 0]);
    h.t.close();
    for (s, c, conn) in peers.iter_mut() {
        h.events.closed(c);
        until(SOON, "the task ended", || conn.let_go());
        assert_eq!(read_to_end(s), [0u8; 0]);
    }
    assert!(TcpStream::connect(("127.0.0.1", h.t.port())).is_err(), "the port is closed");
}

#[test]
fn a_close_after_writes_sends_what_was_queued_first() {
    let _alone = alone();
    let h = host();
    let (mut s, c, _) = h.connect();
    c.write(vec![1, 2]);
    c.write(vec![3]);
    c.close_after_writes();
    assert!(c.closing());
    assert_eq!(read_to_end(&mut s), [1, 2, 3]);
    h.events.closed(&c);
    h.t.close();
}

/// A close sends what the kernel takes at once first: what was written before it reaches a peer that reads.
#[test]
fn a_close_sends_what_the_kernel_takes_at_once_first() {
    let _alone = alone();
    let h = host();
    let (mut s, c, _) = h.connect();
    c.write(vec![1, 2]);
    c.write(vec![3]);
    c.close();
    assert_eq!(read_to_end(&mut s), [1, 2, 3]);
    h.events.closed(&c);
    h.t.close();
}

#[test]
fn an_opener_reads_first_and_a_connection_it_refuses_never_reaches_the_host() {
    let _alone = alone();
    let events = Events::new();
    let t = SocketTransport::new(true, quiet());
    // The first byte says whether the connection is the game's; the second read with it is the stream's first.
    let opener: Opener = Arc::new(|mut s| {
        Box::pin(async move {
            use tokio::io::AsyncReadExt;
            let mut b = [0u8; 2];
            s.read_exact(&mut b).await.ok()?;
            (b[0] == 0).then(|| (s, Opened { first: vec![b[1]], note: Some(Arc::new("opened".to_string())) }))
        })
    });
    t.start_with(0, events.sink(), Some(opener)).unwrap();
    let mut refused = TcpStream::connect(("127.0.0.1", t.port())).unwrap();
    refused.set_read_timeout(Some(SOON)).unwrap();
    refused.write_all(&[9, 9]).unwrap();
    assert_eq!(read_to_end(&mut refused), [0u8; 0], "a connection not the game's closes");
    let mut s = TcpStream::connect(("127.0.0.1", t.port())).unwrap();
    assert!(
        t.await_accepted(t.port(), s.local_addr().unwrap().port(), Duration::from_millis(200)).is_none(),
        "before it is opened"
    );
    // The opener's byte, then the stream: a frame whose length's first byte the opener read.
    s.write_all(&[0, 0]).unwrap();
    s.write_all(&[2, 77, 5]).unwrap();
    let c = t.await_accepted(t.port(), s.local_addr().unwrap().port(), SOON).expect("accepted once opened");
    until(SOON, "its frame", || c.bytes_handled() == 4);
    assert_eq!(events.described(), ["Accepted", "read 77 05 4 1"]);
    assert_eq!(c.ordinal(), 0, "the refused connection took no ordinal");
    let note = c.opened().expect("what the opener said");
    assert_eq!(note.downcast_ref::<String>().map(String::as_str), Some("opened"));
    t.close();
}

/// A peer that never reads: the game's writes never wait, and past the bound the connection goes, with a line saying
/// so, a deliberate deviation (design §2, U7).
fn dropped_past_the_bound(lent: bool) {
    let _alone = alone();
    let h = host();
    let (_s, c, conn) = h.connect();
    c.named("Bob");
    let returned = Arc::new(AtomicUsize::new(0));
    let tick = vec![7u8; 64 * 1024];
    let mut handed = 0u64;
    let started = Instant::now();
    while !c.closing() {
        assert!(handed < 64 << 20, "the connection is still open after {handed} bytes");
        if lent {
            let r = returned.clone();
            c.write_lent(
                tick.clone(),
                tick.len() - 1,
                Box::new(move |b| {
                    assert_eq!(b.len(), 64 * 1024);
                    r.fetch_add(1, Ordering::SeqCst);
                }),
            );
            handed += tick.len() as u64 - 1;
        } else {
            c.write(tick.clone());
            handed += tick.len() as u64;
        }
    }
    assert!(started.elapsed() < Duration::from_secs(5), "the writes waited: {:?}", started.elapsed());
    assert!(handed > MAX_QUEUED, "{handed} bytes handed over");
    assert_eq!(c.bytes_written(), handed);
    h.events.closed(&c);
    until(SOON, "the task ended", || conn.let_go());
    let lines = h.lines.lock().unwrap().clone();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let head = format!("closing connection 0 of 127.0.0.1:{} (Bob): ", c.client_port());
    assert!(lines[0].starts_with(&head) && lines[0].ends_with(" bytes queued, past 4194304"), "{}", lines[0]);
    let queued: u64 = lines[0][head.len()..].split(' ').next().unwrap().parse().unwrap();
    assert!(queued > MAX_QUEUED && queued <= MAX_QUEUED + tick.len() as u64, "{queued} bytes queued");
    // Nothing is kept once it has ended, and a buffer lent comes back at once.
    c.write(tick.clone());
    let r = returned.clone();
    let before = returned.load(Ordering::SeqCst);
    c.write_lent(
        tick.clone(),
        10,
        Box::new(move |_| {
            r.fetch_add(1, Ordering::SeqCst);
        }),
    );
    assert_eq!(returned.load(Ordering::SeqCst), before + 1);
    assert_eq!(conn.kept(), 0);
    assert_eq!(c.bytes_written(), handed + tick.len() as u64 + 10);
    h.t.close();
}

#[test]
fn a_peer_that_never_reads_is_dropped_past_the_queue_bound() {
    dropped_past_the_bound(false);
}

#[test]
fn a_peer_that_never_reads_is_dropped_past_the_queue_bound_when_lent() {
    dropped_past_the_bound(true);
}

fn upstream_wire() -> WebSocketWire {
    WebSocketWire::new(Arc::new(|| None), Options::upstream())
}

/// A client port names a connection only with the port it reached: one handed out again, to the transport's other
/// port, is the new connection there, and the first is still the first port's.
#[test]
fn a_client_port_handed_out_again_to_the_other_port_is_the_new_connection() {
    let _alone = alone();
    let h = host();
    let other = h.t.listen(0, upstream_wire()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_io().build().unwrap();
    let connect = |from: std::net::SocketAddr, to: u16| {
        rt.block_on(async {
            let socket = tokio::net::TcpSocket::new_v4().unwrap();
            socket.set_reuseaddr(true).unwrap();
            socket.bind(from).unwrap();
            socket.connect(([127, 0, 0, 1], to).into()).await.unwrap()
        })
    };
    let s = connect(([127, 0, 0, 1], 0).into(), h.t.port());
    let from = s.local_addr().unwrap();
    let first = h.t.await_accepted(h.t.port(), from.port(), SOON).expect("the first connection");
    drop(s);
    h.events.closed(&first);
    let again = connect(from, other);
    let second = h.t.await_accepted(other, from.port(), SOON).expect("the new connection");
    assert_eq!((first.ordinal(), second.ordinal()), (0, 1));
    assert!(second.web_socket() && !second.closed());
    assert_eq!(h.t.connection_from(h.t.port(), from.port()).map(|c| c.ordinal()), Some(0));
    assert_eq!(h.t.host_connections().len(), 2);
    drop(again);
    h.t.close();
}

#[test]
fn a_connection_forgotten_once_ended_is_not_found_again() {
    let _alone = alone();
    let h = host();
    let (s, c, _) = h.connect();
    let (listen, from) = (h.t.port(), c.client_port());
    h.t.forget(listen, from);
    assert!(h.t.connection_from(listen, from).is_some(), "one still open is not forgotten");
    drop(s);
    h.events.closed(&c);
    assert!(h.t.connection_from(listen, from).is_some(), "an ended one is the host's until it is done with it");
    h.t.forget(listen, from);
    assert!(h.t.connection_from(listen, from).is_none());
    assert!(h.t.await_accepted(listen, from, Duration::from_millis(100)).is_none());
    assert!(h.t.host_connections().is_empty());
    h.t.close();
}

/// A peer that reads only once a backlog has built: what the kernel would not take waits in order behind what the
/// task has in hand, so every byte arrives whole and in the order handed over, plain and lent alike, each lent buffer
/// given back once written, and the close after it: a logout's confirm reaches a client that was behind,
/// a deliberate deviation (design §2, U7).
#[test]
fn a_peer_that_reads_late_gets_every_byte_in_the_order_handed_over() {
    let _alone = alone();
    let h = host();
    let (mut s, c, _) = h.connect();
    let mut expected = Vec::new();
    let given_back = Arc::new(AtomicUsize::new(0));
    let mut lent = 0;
    let mut backlog = false;
    let mut extra = -1;
    let mut i = 0usize;
    // Lent frames until some wait behind one the kernel would not take whole, once both sockets' buffers are full;
    // then a mix of both kinds.
    while extra != 0 && expected.len() < 12 << 20 {
        let n = 1 + (i * 7919) % 6000;
        let mut b: Vec<u8> = (0..n).map(|k| (i * 31 + k) as u8).collect();
        expected.extend_from_slice(&b);
        if extra < 0 || i % 2 == 1 {
            lent += 1;
            b.extend([0u8; 16]);
            let g = given_back.clone();
            c.write_lent(
                b,
                n,
                Box::new(move |_| {
                    g.fetch_add(1, Ordering::SeqCst);
                }),
            );
        } else {
            c.write(b);
        }
        if extra < 0 && lent - given_back.load(Ordering::SeqCst) > 8 {
            std::thread::sleep(Duration::from_millis(50));
            if lent - given_back.load(Ordering::SeqCst) > 8 {
                backlog = true;
                extra = 100;
            }
        } else if extra > 0 {
            extra -= 1;
        }
        i += 1;
    }
    assert!(backlog, "frames waited behind one the kernel would not take");
    assert!(!c.closing(), "under the bound");
    c.close_after_writes();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let got = read_to_end(&mut s);
    assert!(got == expected, "{} bytes read of {}", got.len(), expected.len());
    assert_eq!(given_back.load(Ordering::SeqCst), lent, "every lent buffer given back once written");
    h.events.closed(&c);
    h.t.close();
}

/// A stalled peer on a shard holds up neither the shard's other connections nor the thread that hands the bytes over,
/// and goes once what waits for it passes the bound (U7).
#[test]
fn a_stalled_peer_holds_up_neither_the_others_nor_the_caller_and_goes_at_the_bound() {
    let _alone = alone();
    let h = host();
    let (_stalled, stalled, stalled_conn) = h.connect();
    let readers: Vec<_> = (0..8).map(|_| h.connect()).collect();
    assert!(
        readers.iter().any(|(_, _, conn)| shard_of(conn) == shard_of(&stalled_conn)),
        "a reader shares the stalled peer's shard"
    );
    let got: Vec<Arc<AtomicU64>> = readers
        .iter()
        .map(|(s, _, _)| {
            let n = Arc::new(AtomicU64::new(0));
            let (mut s, counted) = (s.try_clone().unwrap(), n.clone());
            std::thread::spawn(move || {
                let mut b = vec![0u8; 1 << 16];
                while let Ok(r @ 1..) = s.read(&mut b) {
                    counted.fetch_add(r as u64, Ordering::SeqCst);
                }
            });
            n
        })
        .collect();
    let tick = vec![3u8; 16 * 1024];
    let mut slowest = Duration::ZERO;
    let mut ticks = 0u64;
    let deadline = Instant::now() + Duration::from_secs(30);
    while !stalled.closing() {
        assert!(Instant::now() < deadline, "the stalled peer was not dropped");
        let before = Instant::now();
        stalled.write(tick.clone());
        for (_, c, _) in &readers {
            c.write(tick.clone());
        }
        slowest = slowest.max(before.elapsed());
        ticks += 1;
        // The readers keep up with every tick while the stalled peer's wait.
        let want = ticks * tick.len() as u64;
        until(SOON, "every reader reading its tick", || got.iter().all(|n| n.load(Ordering::SeqCst) == want));
    }
    assert!(slowest < Duration::from_millis(500), "handing a tick over took {slowest:?}");
    assert!(ticks * tick.len() as u64 > MAX_QUEUED);
    h.events.closed(&stalled);
    for (_, c, _) in &readers {
        assert!(!c.closing());
    }
    assert_eq!(h.lines.lock().unwrap().len(), 1);
    h.t.close();
}

/// A connection accepted while its transport closes is ended with it: every connection the world was told of is told
/// closed, and none is left open.
#[test]
fn a_connection_accepted_while_its_transport_closes_is_ended_with_it() {
    let _alone = alone();
    for _ in 0..20 {
        let h = host();
        let port = h.t.port();
        let connecting = std::thread::spawn(move || {
            let mut made = Vec::new();
            while let Ok(s) = TcpStream::connect(("127.0.0.1", port)) {
                made.push(s);
                if made.len() > 2000 {
                    break;
                }
            }
            made
        });
        std::thread::sleep(Duration::from_millis(5));
        h.t.close();
        let made = connecting.join().unwrap();
        until(SOON, "every accepted connection closed", || {
            let all = h.events.all();
            let accepted = all.iter().filter(|e| matches!(e, NetEvent::Accepted(_))).count();
            let closed = all.iter().filter(|e| matches!(e, NetEvent::Closed(_))).count();
            accepted == closed
        });
        assert_eq!(h.t.open_by_wire(), [0, 0]);
        drop(made);
    }
}

/// A peer whose kernel takes no more, the connection part way through a write.
fn mid_write(h: &Host) -> (TcpStream, Arc<dyn Connection>, Arc<Conn>, usize) {
    let (s, c, conn) = h.connect();
    // How much the kernel takes is its own business (a send buffer grows to megabytes): written a little at a time
    // until it takes no more, so the queue stays far under its bound.
    let deadline = std::time::Instant::now() + SOON;
    let mut written = 0;
    while !conn.mid_write() {
        assert!(std::time::Instant::now() < deadline, "the kernel taking no more: not within {:?}", SOON);
        c.write(vec![5u8; 64 * 1024]);
        written += 64 * 1024;
        std::thread::sleep(Duration::from_millis(2));
    }
    (s, c, conn, written)
}

/// A close on a peer that takes no more ends the connection: what the kernel took reaches the peer, the rest is
/// dropped.
#[test]
fn a_close_on_a_peer_that_takes_no_more_ends_the_connection() {
    let _alone = alone();
    let h = host();
    let (mut s, c, conn, written) = mid_write(&h);
    c.close();
    h.events.closed(&c);
    until(SOON, "the task ended", || conn.let_go());
    let got = read_to_end(&mut s);
    assert!(!got.is_empty() && got.len() < written, "{} bytes reached the peer", got.len());
    assert!(got.iter().all(|b| *b == 5));
    h.t.close();
}

#[test]
fn closing_the_transport_mid_write_ends_the_connection_and_its_shard_lets_it_go() {
    let _alone = alone();
    let h = host();
    let (_s, c, conn, _) = mid_write(&h);
    assert!(!conn.let_go());
    h.t.close();
    h.events.closed(&c);
    until(SOON, "the task ended", || conn.let_go());
    assert_eq!(conn.kept(), 0);
}

/// What a decoder of its own makes of `bytes`.
struct Decoded {
    frames: Vec<Frame>,
    handled: u64,
    stalled: bool,
    broken: bool,
}

fn expected(bytes: &[u8]) -> Decoded {
    let d = FrameDecoder::new();
    let mut frames = Vec::new();
    d.feed(bytes, false, &mut |f| frames.push(f));
    let handled = frames.iter().map(|f| f.wire_bytes as u64).sum();
    Decoded { frames, handled, stalled: d.stalled(), broken: d.broken() }
}

/// A connection on each shard of `beside`'s, each of which reads a frame at once whatever its neighbours do.
fn probes_answer(h: &Host, beside: &[&Arc<Conn>]) {
    let mut wanted: Vec<usize> = beside.iter().map(|c| shard_of(c)).collect();
    wanted.sort();
    wanted.dedup();
    let mut probes = Vec::new();
    while !wanted.is_empty() {
        assert!(probes.len() < 64, "no connection dealt to shards {wanted:?}");
        let p = h.connect();
        wanted.retain(|s| *s != shard_of(&p.2));
        probes.push(p);
    }
    for (s, c, _) in probes.iter_mut() {
        let before = Instant::now();
        s.write_all(&packet(60, &[1])).unwrap();
        until(Duration::from_secs(2), "a probe's frame read", || c.bytes_handled() == 4);
        assert!(before.elapsed() < Duration::from_millis(500), "a probe waited {:?}", before.elapsed());
    }
}

/// The reader puts no deadline on a plain TCP connection, and drops one only where the decoder breaks: a peer that
/// sends a byte at a time is read as any other, one that sends the largest length a frame can say is held until the
/// frame is whole and then read, one that never speaks is held, one whose head reads as a length of zero is held with
/// nothing more read (U5), and one whose bytes upstream's decoder throws on is closed. Each gets the frames, count
/// and end a decoder of its own gives the same bytes, and none holds up a probe on its shard.
#[test]
fn hostile_peers_are_read_as_a_decoder_reads_them_and_hold_up_no_one_on_their_shard() {
    let _alone = alone();
    let h = host();
    let opening = packet(50, &[1, 2, 3, 4]);
    let (mut dribbler, dribbler_c, dribbler_conn) = h.connect();
    let (mut prefix, prefix_c, prefix_conn) = h.connect();
    let (_silent, silent_c, silent_conn) = h.connect();
    let (mut stall, stall_c, stall_conn) = h.connect();
    let (mut broken, broken_c, broken_conn) = h.connect();

    let mut dribbled = opening.clone();
    for i in 0..40usize {
        dribbled.extend(packet(80 + (i % 7) as u8, &vec![i as u8; i % 13 + if i % 3 == 0 { 300 } else { 0 }]));
    }
    let prefix_head = [opening.clone(), vec![0xFF, 0xFF, 60]].concat();
    let prefix_rest = vec![9u8; 0xFFFF - 1];
    let stalled = [opening.clone(), vec![0, 0], vec![0u8; 70_000]].concat();
    let throws_on = [0xA0u8, 0, 1];
    let dribbled_wants = expected(&dribbled);
    let prefix_head_wants = expected(&prefix_head);
    let prefix_wants = expected(&[prefix_head.clone(), prefix_rest.clone()].concat());
    let stalled_wants = expected(&stalled);
    let broken_wants = expected(&throws_on);
    assert_eq!(dribbled_wants.frames.len(), 41);
    assert_eq!(prefix_head_wants.frames.len(), 1);
    assert_eq!(prefix_wants.frames.len(), 2);
    assert!(stalled_wants.stalled && stalled_wants.frames.len() == 1, "a zero length past the largest frame stalls");
    assert!(broken_wants.broken && broken_wants.frames.is_empty(), "upstream's decoder throws on it");

    let dribbling = std::thread::spawn(move || {
        for b in dribbled {
            dribbler.write_all(&[b]).unwrap();
            std::thread::sleep(Duration::from_micros(300));
        }
        dribbler
    });
    prefix.write_all(&prefix_head).unwrap();
    stall.write_all(&stalled).unwrap();
    broken.write_all(&throws_on).unwrap();
    probes_answer(&h, &[&dribbler_conn, &prefix_conn, &silent_conn, &stall_conn, &broken_conn]);
    let _dribbler = dribbling.join().unwrap();

    h.events.closed(&broken_c);
    assert!(h.events.frames(broken_c.ordinal()).is_empty());
    until(SOON, "the first frame of the largest", || prefix_c.bytes_handled() == prefix_head_wants.handled);
    assert_eq!(h.events.frames(prefix_c.ordinal()), prefix_head_wants.frames, "the largest length waits for its frame");
    assert!(!prefix_c.closed(), "and is held meanwhile");
    prefix.write_all(&prefix_rest).unwrap();
    until(SOON, "the largest frame", || prefix_c.bytes_handled() == prefix_wants.handled);
    until(SOON, "the dribbled frames", || dribbler_c.bytes_handled() == dribbled_wants.handled);
    assert_eq!(h.events.frames(dribbler_c.ordinal()), dribbled_wants.frames, "a byte at a time");
    assert_eq!(h.events.frames(prefix_c.ordinal()), prefix_wants.frames, "the largest frame, whole");
    until(SOON, "the stalled peer's frame", || stall_c.bytes_handled() == stalled_wants.handled);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(h.events.frames(stall_c.ordinal()), stalled_wants.frames, "a zero length past the largest frame");
    assert!(!stall_c.closed() && !silent_c.closed() && !dribbler_c.closed(), "none of them is dropped");
    assert!(h.events.frames(silent_c.ordinal()).is_empty());
    probes_answer(&h, &[&dribbler_conn, &prefix_conn, &silent_conn, &stall_conn, &broken_conn]);
    h.t.close();
}

/// A flood is read while nothing takes it, the game's inbox having no bound, and holds up no one on its shard.
#[test]
fn a_flood_is_read_while_nothing_takes_it_and_holds_up_no_one_on_its_shard() {
    let _alone = alone();
    let h = host();
    let (mut flood, flood_c, flood_conn) = h.connect();
    let frames = 200_000u64;
    let one = packet(90, &[1, 2, 3, 4, 5, 6]);
    let flooding = std::thread::spawn(move || {
        let block: Vec<u8> = one.iter().copied().cycle().take(one.len() * 1000).collect();
        for _ in 0..frames / 1000 {
            flood.write_all(&block).unwrap();
        }
        flood
    });
    probes_answer(&h, &[&flood_conn]);
    let _flood = flooding.join().unwrap();
    until(Duration::from_secs(30), "the flood read", || flood_c.bytes_handled() == frames * 9);
    assert_eq!(h.events.frames(flood_c.ordinal()).len() as u64, frames);
    assert!(!flood_c.closed());
    h.t.close();
}

#[cfg(target_os = "linux")]
fn shard_threads() -> usize {
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .filter_map(|t| std::fs::read_to_string(t.ok()?.path().join("comm")).ok())
        .filter(|name| name.starts_with("tcp shard"))
        .count()
}

/// The shards run while a transport holds them, and stop once the last lets go.
#[cfg(target_os = "linux")]
#[test]
fn the_shards_stop_once_the_last_transport_holding_them_closes() {
    let _alone = alone();
    until(SOON, "the shards of the tests before stopping", || shard_threads() == 0);
    assert_eq!(shard::holders(), 0);
    let a = host();
    let b = host();
    assert_eq!(shard::holders(), 2);
    let (mut s, c, _) = a.connect();
    let _others: Vec<_> = (0..8).map(|_| b.connect()).collect();
    assert_eq!(shard_threads(), shard::count());
    a.t.close();
    a.events.closed(&c);
    assert_eq!(shard::holders(), 1);
    assert_eq!(shard_threads(), shard::count(), "the other transport holds them yet");
    let (mut d, dc, _) = b.connect();
    dc.write(vec![7]);
    assert_eq!(read_exactly(&mut d, 1), [7]);
    b.t.close();
    assert_eq!(shard::holders(), 0);
    until(SOON, "the shards stopping", || shard_threads() == 0);
    b.events.closed(&dc);
    until(SOON, "every connection of theirs told closed", || {
        let all = b.events.all();
        all.iter().filter(|e| matches!(e, NetEvent::Closed(_))).count() == 9
    });
    assert_eq!(read_to_end(&mut s), [0u8; 0]);
    assert_eq!(read_to_end(&mut d), [0u8; 0]);
    assert!(shard::next().is_err(), "no shard is made with no transport holding them");
    // A transport after them starts shards anew.
    let again = host();
    let (mut e, ec, _) = again.connect();
    ec.write(vec![8]);
    assert_eq!(read_exactly(&mut e, 1), [8]);
    again.t.close();
    let _ = (describe, Shutdown::Both);
}

/// A WebSocket peer whose kernel takes no more, the connection part way through a frame.
fn ws_mid_write(h: &Host) -> (TcpStream, Arc<dyn Connection>, Arc<Conn>, u16) {
    let port = h.t.listen(0, upstream_wire()).unwrap();
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(SOON)).unwrap();
    s.write_all(b"GET / HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n").unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.extend(read_exactly(&mut s, 1));
    }
    assert!(head.starts_with(b"HTTP/1.1 101 "));
    let from = s.local_addr().unwrap().port();
    let c = h.t.await_accepted(port, from, SOON).expect("accepted");
    let conn = h.t.conn_from(port, from).expect("its queue");
    let tick = vec![0u8; 64 * 1024];
    // Past what the kernel takes on loopback, the task keeping up meanwhile, so that little is queued once it is held.
    for _ in 0..160 {
        if conn.mid_write() {
            break;
        }
        c.write(tick.clone());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(conn.mid_write(), "held in a frame");
    (s, c, conn, port)
}

/// A server's frame: its payload's length and whether it is the last of its message.
fn ws_frame(s: &mut TcpStream) -> (u8, Vec<u8>) {
    let head = read_exactly(s, 2);
    let length = match head[1] {
        126 => u16::from_be_bytes(read_exactly(s, 2).try_into().unwrap()) as usize,
        127 => u64::from_be_bytes(read_exactly(s, 8).try_into().unwrap()) as usize,
        n => n as usize,
    };
    (head[0], read_exactly(s, length))
}

/// A WebSocket peer that falls behind and catches up: the backlog goes as one frame, and the buffer that held it is
/// let go once it has gone, so a connection that once backed up keeps no more than a tick's worth for good.
#[test]
fn a_websocket_writer_lets_a_backlogs_buffer_go_once_it_has_gone() {
    let _alone = alone();
    let h = host();
    let (mut s, c, conn, _) = ws_mid_write(&h);
    let tick = vec![0u8; 64 * 1024];
    // A backlog behind it, gathered into one frame once the peer reads.
    for _ in 0..16 {
        c.write(tick.clone());
    }
    assert!(!c.closing(), "under the bound");
    let (mut read, mut largest) = (0u64, 0usize);
    while read < c.bytes_written() {
        let (first, payload) = ws_frame(&mut s);
        assert_eq!(first, 0x82);
        read += payload.len() as u64;
        largest = largest.max(payload.len());
    }
    assert!(largest >= 16 * tick.len(), "the backlog went as one frame: {largest}");
    until(Duration::from_secs(5), "the backlog's buffer let go", || conn.held_capacity() <= fastrsc_net::ws::HELD_KEPT);
    h.t.close();
}

/// A close on a WebSocket peer that takes no more ends the connection, its Close of 1000 never sent.
#[test]
fn a_close_on_a_peer_that_takes_no_more_ends_a_websocket_connection() {
    let _alone = alone();
    let h = host();
    let (_s, c, conn, _) = ws_mid_write(&h);
    c.named("Slowreader");
    c.write(vec![0u8; 64 * 1024]);
    assert!(!c.closing(), "under the bound");
    let before = Instant::now();
    c.close();
    h.events.closed(&c);
    until(SOON, "the task ended", || conn.let_go());
    assert!(before.elapsed() < Duration::from_secs(5), "{:?}", before.elapsed());
    h.t.close();
}

/// Loopback's word taken: a PROXY header where one must come.
struct Loopback(fastrsc_net::trusted::ProxyProtocol);

impl fastrsc_net::trusted::TrustedPeers for Loopback {
    fn trusts(&self, peer: std::net::IpAddr) -> bool {
        peer.is_loopback()
    }

    fn proxy_protocol(&self) -> fastrsc_net::trusted::ProxyProtocol {
        self.0
    }

    fn public_only(&self) -> bool {
        false
    }

    fn admits(&self, _client: std::net::IpAddr) -> bool {
        true
    }

    fn resolve(
        &self,
        peer: std::net::IpAddr,
        header: &dyn Fn(&str) -> Option<String>,
    ) -> fastrsc_net::trusted::Resolved {
        match header("x-forwarded-for") {
            Some(named) => match named.parse() {
                Ok(client) => fastrsc_net::trusted::Resolved::Client(client),
                Err(_) => fastrsc_net::trusted::Resolved::Refused(format!("X-Forwarded-For names no address: {named}")),
            },
            None => fastrsc_net::trusted::Resolved::Client(peer),
        }
    }
}

/// A trusted peer's PROXY header names the connection's client before the world is told of it, the stream after it
/// the client's; one that sends none where one must come is refused, with a line saying so, and takes no ordinal.
#[test]
fn a_trusted_peers_proxy_header_names_the_client() {
    use fastrsc_net::trusted::ProxyProtocol;
    let _alone = alone();
    let (log, lines) = kept();
    let t = SocketTransport::new(true, log);
    t.trust(Arc::new(Loopback(ProxyProtocol::Required)));
    t.preamble(Duration::from_millis(300));
    let events = Events::new();
    t.start(0, events.sink()).unwrap();

    let mut refused = TcpStream::connect(("127.0.0.1", t.port())).unwrap();
    refused.set_read_timeout(Some(SOON)).unwrap();
    refused.write_all(&packet(60, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14])).unwrap();
    assert_eq!(read_to_end(&mut refused), [0u8; 0]);
    let mut silent = TcpStream::connect(("127.0.0.1", t.port())).unwrap();
    silent.set_read_timeout(Some(SOON)).unwrap();
    let before = Instant::now();
    assert_eq!(read_to_end(&mut silent), [0u8; 0]);
    assert!(before.elapsed() >= Duration::from_millis(250), "not before its deadline: {:?}", before.elapsed());
    assert_eq!(
        *lines.lock().unwrap(),
        [
            "refusing a connection from 127.0.0.1: no PROXY header",
            "refusing a connection from 127.0.0.1: no PROXY header within 300 ms"
        ]
    );
    assert!(events.all().is_empty());

    let mut s = TcpStream::connect(("127.0.0.1", t.port())).unwrap();
    s.write_all(b"PROXY TCP4 203.0.113.7 192.0.2.1 51234 43594\r\n").unwrap();
    s.write_all(&packet(60, &[9])).unwrap();
    let c = events.accepted(0);
    assert_eq!((c.ordinal(), c.host_address().as_str()), (0, "203.0.113.7"));
    assert_eq!(c.client_port(), s.local_addr().unwrap().port(), "the port is the peer's");
    until(SOON, "its frame", || c.bytes_handled() == 4);
    assert_eq!(events.described(), ["Accepted", "read 60 09 4 1"]);
    t.close();
}

/// A trusted peer's upgrade names the client in the header its deployment reads; one it refuses is closed after the
/// upgrade's answer and logged, the world told nothing.
#[test]
fn a_trusted_peers_upgrade_names_the_client() {
    use fastrsc_net::trusted::ProxyProtocol;
    let _alone = alone();
    let (log, lines) = kept();
    let t = SocketTransport::new(true, log);
    t.trust(Arc::new(Loopback(ProxyProtocol::Off)));
    let events = Events::new();
    t.start(0, events.sink()).unwrap();
    let port =
        t.listen(0, WebSocketWire::new(Arc::new(|| None), Options::new("/", &["X-Forwarded-For"], &[]))).unwrap();
    let upgrade = |named: &str| {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(SOON)).unwrap();
        let head = format!(
            "GET / HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\nX-Forwarded-For: {named}\r\n\r\n"
        );
        s.write_all(head.as_bytes()).unwrap();
        s
    };
    let mut refused = upgrade("nobody");
    let mut answer = Vec::new();
    let _ = refused.read_to_end(&mut answer);
    assert!(
        answer.starts_with(b"HTTP/1.1 101 ") && answer.ends_with(b"\r\n\r\n"),
        "{}",
        String::from_utf8_lossy(&answer)
    );
    until(SOON, "the refusal logged", || !lines.lock().unwrap().is_empty());
    assert_eq!(
        *lines.lock().unwrap(),
        ["refusing a WebSocket from 127.0.0.1: X-Forwarded-For names no address: nobody"]
    );
    assert!(events.all().is_empty());
    let mut s = upgrade("203.0.113.9");
    assert_eq!(read_exactly(&mut s, 12), b"HTTP/1.1 101");
    let c = events.accepted(0);
    assert_eq!((c.ordinal(), c.host_address().as_str(), c.web_socket()), (0, "203.0.113.9", true));
    t.close();
}

/// A WebSocket peer that has not finished its upgrade, TLS handshake and head both, by the preamble's deadline is
/// closed, the world seeing it accepted and closed, a deliberate deviation (design §2, D-ws-upgrade-deadline).
#[test]
fn an_upgrade_not_done_in_time_closes_the_connection() {
    let _alone = alone();
    let t = SocketTransport::new(true, quiet());
    t.preamble(Duration::from_millis(300));
    let events = Events::new();
    t.start(0, events.sink()).unwrap();
    let port = t.listen(0, WebSocketWire::new(Arc::new(|| None), Options::new("/", &[], &[]))).unwrap();
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n").unwrap();
    let c = events.accepted(0);
    events.closed(&c);
    s.set_read_timeout(Some(SOON)).unwrap();
    let mut b = [0u8; 16];
    assert!(ended(s.read(&mut b)), "the socket closed");
    t.close();
}

/// Past the most connections held at once, one is closed as it is accepted, the world never told of it; one that
/// ended gives its place back. A deliberate deviation (design §2, D-connection-cap).
#[test]
fn past_the_most_connections_held_one_is_closed_as_it_is_accepted() {
    let _alone = alone();
    let t = SocketTransport::new(true, quiet());
    t.most_connections(2);
    let events = Events::new();
    t.start(0, events.sink()).unwrap();
    let port = t.port();
    let a = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let _b = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let first = events.accepted(0);
    events.accepted(1);
    let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
    c.set_read_timeout(Some(SOON)).unwrap();
    let mut buf = [0u8; 16];
    assert!(ended(c.read(&mut buf)), "the third closed as it is accepted");
    let accepted = || events.all().iter().filter(|e| matches!(e, NetEvent::Accepted(_))).count();
    assert_eq!(2, accepted(), "the world told of the first two alone");
    drop(a);
    events.closed(&first);
    let _d = TcpStream::connect(("127.0.0.1", port)).unwrap();
    events.accepted(2);
    t.close();
}

/// A connection that sends no packet that may be a login's within the deadline of its accept is closed, the world
/// seeing it closed; one that sent a login's in time stays. A deliberate deviation (design §2, D-login-deadline).
#[test]
fn a_connection_with_no_login_packet_in_time_is_closed() {
    let _alone = alone();
    let t = SocketTransport::new(true, quiet());
    t.login_within(Duration::from_millis(300));
    let events = Events::new();
    t.start(0, events.sink()).unwrap();
    let mut idle = TcpStream::connect(("127.0.0.1", t.port())).unwrap();
    let i = events.accepted(0);
    let mut login = TcpStream::connect(("127.0.0.1", t.port())).unwrap();
    let l = events.accepted(1);
    idle.write_all(&packet(50, &[1, 2, 3, 4])).unwrap();
    let mut sent = packet(50, &[1, 2, 3, 4]);
    sent.extend(packet(0, &[0; 20]));
    login.write_all(&sent).unwrap();
    idle.set_read_timeout(Some(SOON)).unwrap();
    let mut buf = [0u8; 16];
    assert!(ended(idle.read(&mut buf)), "closed at the deadline");
    events.closed(&i);
    std::thread::sleep(Duration::from_millis(600));
    assert!(!l.closed(), "the connection that sent a login's packet stays");
    t.close();
}

/// Whether a read found the connection ended by its peer, not timed out.
fn ended(read: std::io::Result<usize>) -> bool {
    match read {
        Ok(n) => n == 0,
        Err(e) => matches!(e.kind(), std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted),
    }
}

/// A service that holds each connection it is handed until its peer leaves, counting them.
struct Hold(Arc<AtomicUsize>);

impl fastrsc_net::ws::HttpService for Hold {
    fn serve(&self, mut conn: Box<dyn fastrsc_net::ws::HttpConn>, _head: Vec<u8>) {
        self.0.fetch_add(1, Ordering::SeqCst);
        let mut b = [0u8; 64];
        while matches!(conn.read(&mut b), Ok(n) if n > 0) {}
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The plain HTTP connections a WebSocket port hands to its services, a thread each, are held to so many from one
/// host: one past them is closed at once, and a place given back is taken again.
#[test]
fn handed_http_connections_from_one_host_are_bounded() {
    use fastrsc_net::socket::HTTP_PER_HOST;
    use fastrsc_net::ws::handshake::Routes;
    let _alone = alone();
    let t = SocketTransport::new(true, quiet());
    t.start(0, Events::new().sink()).unwrap();
    let held = Arc::new(AtomicUsize::new(0));
    let routes = Arc::new(Routes::default());
    routes.add_http("/api/", Arc::new(Hold(held.clone()))).unwrap();
    let mut options = Options::new("/", &[], &[]);
    options.routes = Some(routes);
    let port = t.listen(0, WebSocketWire::new(Arc::new(|| None), options)).unwrap();
    let ask = || {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(b"GET /api/x HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        s
    };
    let mut open: Vec<TcpStream> = (0..HTTP_PER_HOST).map(|_| ask()).collect();
    until(SOON, "every connection handed over", || held.load(Ordering::SeqCst) == HTTP_PER_HOST);
    let mut past = ask();
    past.set_read_timeout(Some(SOON)).unwrap();
    let mut b = [0u8; 16];
    assert!(ended(past.read(&mut b)), "one past the bound closed");
    assert_eq!(held.load(Ordering::SeqCst), HTTP_PER_HOST);
    drop(open.pop());
    until(SOON, "a place given back", || held.load(Ordering::SeqCst) == HTTP_PER_HOST - 1);
    open.push(ask());
    until(SOON, "the place taken again", || held.load(Ordering::SeqCst) == HTTP_PER_HOST);
    drop(open);
    t.close();
}
