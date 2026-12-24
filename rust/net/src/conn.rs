//! One connection's outbound queue and the task that reads and writes it, as `:net`'s `SocketTransport` carries a
//! connection: what the peer sends handed on in order, what is handed over written in order as far as the kernel takes
//! it, a peer with more than 4 MiB waiting unread let go (U7), a close after the writes or at once. One task a
//! connection reads and writes it; every other thread only hands it items and wakes it.
//!
//! A WebSocket's task holds the wire's [`Link`] as well: the stream's bytes go out as one binary frame for all that
//! was handed over since the last, and what the link answers of itself (pongs, Closes) goes out in between.

use crate::shard::{Shard, Wake};
use crate::ws::{self, Asked, Flow, Link};
use crate::{Locked, Log};
use std::collections::VecDeque;
use std::future::Future;
use std::io::IoSlice;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Instant;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// The most a connection may have waiting to be written: minutes of a crowded view's updates.
pub const MAX_QUEUED: u64 = 4 << 20;

/// What is given a buffer back once its bytes are written.
pub type Sent = Box<dyn FnOnce(Vec<u8>) + Send>;

enum Item {
    /// The stream's bytes.
    Bytes(Vec<u8>),
    /// The stream's bytes, the first so many of a buffer lent, given back once they are written.
    Lent(Vec<u8>, usize, Sent),
    /// One message of a link's own: a WebSocket frame to itself.
    Message(Vec<u8>),
    /// One message of a link's own, the bytes `from..to` of a buffer lent, given back once they are written.
    MessageLent(Vec<u8>, usize, usize, Sent),
    /// A whole WebSocket frame made already, written as it is.
    Frame(Arc<[u8]>),
    /// The wire's compressor let go: what follows goes uncompressed.
    StopDeflating,
    /// Everything before it written, then the close: a WebSocket's Close of this status.
    Close(u16),
}

impl Item {
    fn counted(&self) -> u64 {
        match self {
            Item::Bytes(b) | Item::Message(b) => b.len() as u64,
            Item::Lent(_, n, _) => *n as u64,
            Item::MessageLent(_, from, to, _) => (to - from) as u64,
            Item::Frame(f) => f.len() as u64,
            Item::StopDeflating | Item::Close(_) => 0,
        }
    }
}

/// The connection as its owner and its task share it.
pub struct Conn {
    pub ordinal: u32,
    pub client_port: u16,
    pub host_address: String,
    queue: Mutex<VecDeque<Item>>,
    /// Bytes handed over and not yet taken by the task: the item being written is taken.
    queued: AtomicU64,
    written: AtomicU64,
    close_asked: AtomicBool,
    close_now: AtomicBool,
    aborted: AtomicBool,
    wake: Arc<Wake>,
    shard: Option<Arc<Shard>>,
    /// Something was handed over, not only held for its time ([`Conn::frame_within`]).
    seen: AtomicBool,
    /// [`Conn::drop_frames`] dropped what waited: the drained callback is due once what is under way is written, as
    /// after a write.
    dropped: AtomicBool,
    /// When what is held for its time is written at the latest.
    held_until: Mutex<Option<Instant>>,
    drained: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// The player it carries, once one has joined on it; for the log.
    player: Mutex<Option<String>>,
    log: Log,
    /// What its task keeps to write, and whether the kernel took no more of it: for a test.
    kept: AtomicUsize,
    mid_write: AtomicBool,
    held_capacity: AtomicUsize,
    let_go: AtomicBool,
}

impl Conn {
    /// A connection whose task runs wherever it is spawned, woken directly.
    pub fn new(ordinal: u32, client_port: u16, host_address: String, log: Log) -> Conn {
        Conn::made(ordinal, client_port, host_address, log, None)
    }

    /// A connection whose task runs on `shard`, woken through it.
    pub fn on_shard(ordinal: u32, client_port: u16, host_address: String, log: Log, shard: Arc<Shard>) -> Conn {
        Conn::made(ordinal, client_port, host_address, log, Some(shard))
    }

    fn made(ordinal: u32, client_port: u16, host_address: String, log: Log, shard: Option<Arc<Shard>>) -> Conn {
        Conn {
            ordinal,
            client_port,
            host_address,
            queue: Mutex::new(VecDeque::new()),
            queued: AtomicU64::new(0),
            written: AtomicU64::new(0),
            close_asked: AtomicBool::new(false),
            close_now: AtomicBool::new(false),
            aborted: AtomicBool::new(false),
            wake: Arc::new(Wake::default()),
            shard,
            seen: AtomicBool::new(false),
            dropped: AtomicBool::new(false),
            held_until: Mutex::new(None),
            drained: Mutex::new(None),
            player: Mutex::new(None),
            log,
            kept: AtomicUsize::new(0),
            mid_write: AtomicBool::new(false),
            held_capacity: AtomicUsize::new(0),
            let_go: AtomicBool::new(false),
        }
    }

    /// The shard its task runs on; none for one woken directly.
    pub fn shard(&self) -> Option<&Arc<Shard>> {
        self.shard.as_ref()
    }

    fn nudge(&self) {
        match &self.shard {
            Some(shard) => shard.see(&self.wake),
            None => self.wake.wake(),
        }
    }

    fn see(&self) {
        self.seen.store(true, Ordering::SeqCst);
        self.nudge();
    }

    fn hand(&self, item: Item) {
        self.queue.locked().push_back(item);
        self.see();
    }

    /// Whether `n` more bytes may wait: past [`MAX_QUEUED`] the connection goes, with a line saying so, which a close
    /// for any other reason has not.
    fn takes(&self, n: u64) -> bool {
        self.written.fetch_add(n, Ordering::SeqCst);
        // Nothing more is written once it has ended, so nothing is kept: Player.write drops a packet once the channel
        // is closed (Player.java:694-699).
        if self.aborted.load(Ordering::SeqCst) {
            return false;
        }
        // A peer that stops reading holds every tick's bytes here, each tick's going out as the kernel takes it; a
        // logout's last ticks and confirm follow the backlog until the close. Past MAX_QUEUED the connection goes, as
        // a dropped one does, a deliberate deviation (design §2, U7).
        if self.queued.fetch_add(n, Ordering::SeqCst) + n > MAX_QUEUED {
            if !self.aborted.load(Ordering::SeqCst) {
                let player = self.player.locked().clone();
                (self.log)(&format!(
                    "closing connection {} of {}:{} ({}): {} bytes queued, past {}",
                    self.ordinal,
                    self.host_address,
                    self.client_port,
                    player.as_deref().unwrap_or("no player"),
                    self.queued.load(Ordering::SeqCst),
                    MAX_QUEUED
                ));
            }
            self.abort();
            return false;
        }
        true
    }

    /// Hands bytes to the writer, in order.
    pub fn write(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() && self.takes(bytes.len() as u64) {
            self.hand(Item::Bytes(bytes));
        }
    }

    /// Hands the first `length` bytes of `buf` to the writer, in order with every other write, and gives `buf` to
    /// `sent` once they are written and it is no longer read, on any thread.
    pub fn write_lent(&self, buf: Vec<u8>, length: usize, sent: Sent) {
        if length > 0 && self.takes(length as u64) {
            self.hand(Item::Lent(buf, length, sent));
        } else {
            sent(buf);
        }
    }

    /// Hands one message of a link's own to the writer: on a WebSocket a binary frame to itself. False once the
    /// connection has ended.
    pub fn message(&self, bytes: Vec<u8>) -> bool {
        if self.aborted.load(Ordering::SeqCst) {
            return false;
        }
        self.queued.fetch_add(bytes.len() as u64, Ordering::SeqCst);
        self.hand(Item::Message(bytes));
        true
    }

    /// [`Conn::message`] of `buf[from..to]`, lent: `buf` given to `sent` once they are written and it is no longer read,
    /// on any thread, or at once when the connection has ended. False once it has.
    pub fn message_lent(&self, buf: Vec<u8>, from: usize, to: usize, sent: Sent) -> bool {
        if self.aborted.load(Ordering::SeqCst) {
            sent(buf);
            return false;
        }
        self.queued.fetch_add((to - from) as u64, Ordering::SeqCst);
        self.hand(Item::MessageLent(buf, from, to, sent));
        true
    }

    /// Queues `frame`, a whole WebSocket frame ([`ws::binary`]), to be written after what came before it; false once
    /// the connection has ended. One frame of an audience is one allocation for all its links.
    pub fn frame(&self, frame: Arc<[u8]>) -> bool {
        if self.aborted.load(Ordering::SeqCst) {
            return false;
        }
        self.queued.fetch_add(frame.len() as u64, Ordering::SeqCst);
        self.hand(Item::Frame(frame));
        true
    }

    /// Queues `frame` as [`Conn::frame`] does, written with what is handed over next or within `within`, whichever
    /// is first: frames that come a little before the link's next, so that both go in one write.
    pub fn frame_within(&self, frame: Arc<[u8]>, within: std::time::Duration) -> bool {
        if self.aborted.load(Ordering::SeqCst) {
            return false;
        }
        self.queued.fetch_add(frame.len() as u64, Ordering::SeqCst);
        self.queue.locked().push_back(Item::Frame(frame));
        let first = {
            let mut until = self.held_until.locked();
            until.is_none() && {
                *until = Some(Instant::now() + within);
                true
            }
        };
        if first {
            self.nudge();
        }
        true
    }

    /// The whole frames that wait are dropped, the write under way kept whole.
    pub fn drop_frames(&self) {
        let mut q = self.queue.locked();
        let dropped: u64 = q.iter().filter(|i| matches!(i, Item::Frame(_))).map(Item::counted).sum();
        q.retain(|i| !matches!(i, Item::Frame(_)));
        drop(q);
        self.queued.fetch_sub(dropped, Ordering::SeqCst);
        self.dropped.store(true, Ordering::SeqCst);
        self.see();
    }

    /// `r` is run on the connection's task each time it has written everything handed over, nothing left waiting.
    pub fn on_drained(&self, r: Arc<dyn Fn() + Send + Sync>) {
        *self.drained.locked() = Some(r);
    }

    /// What is written from now goes uncompressed by the wire, for a stream compressed already, and the wire's
    /// compressor is let go; nothing for a wire that compresses nothing.
    pub fn stop_deflating(&self) {
        self.hand(Item::StopDeflating);
    }

    /// Closes once everything written before is out: a WebSocket with its Close of `status` (RFC 6455 §7.4.1), then
    /// once the peer's is read or [`ws::CLOSE_WAIT`] has passed.
    pub fn close_with(&self, status: u16) {
        self.close_asked.store(true, Ordering::SeqCst);
        self.hand(Item::Close(status));
    }

    /// Closes once everything written before is out.
    pub fn close_after_writes(&self) {
        self.close_with(ws::NORMAL);
    }

    /// What was written goes as far as the kernel takes it at once, the rest dropped, and the connection ends.
    pub fn close(&self) {
        self.close_now.store(true, Ordering::SeqCst);
        self.close_after_writes();
    }

    /// Bytes handed over and not yet taken by the kernel, the item being written aside.
    pub fn queued(&self) -> u64 {
        self.queued.load(Ordering::SeqCst)
    }

    /// Bytes handed to the writer so far, kept or not.
    pub fn written(&self) -> u64 {
        self.written.load(Ordering::SeqCst)
    }

    /// Whether a close was asked for, or it has ended.
    pub fn closing(&self) -> bool {
        self.close_asked.load(Ordering::SeqCst) || self.aborted.load(Ordering::SeqCst)
    }

    /// Whether it has ended, or is to at once.
    pub fn aborted(&self) -> bool {
        self.aborted.load(Ordering::SeqCst)
    }

    pub(crate) fn close_now(&self) -> bool {
        self.close_now.load(Ordering::SeqCst)
    }

    pub fn named(&self, player: &str) {
        *self.player.locked() = Some(player.to_string());
    }

    /// Ends the connection at once: its task writes nothing more and lets the socket go.
    pub fn abort(&self) {
        if !self.aborted.swap(true, Ordering::SeqCst) {
            self.nudge();
        }
    }

    /// Its task has ended, or was dropped before it ran: nothing is kept from here.
    pub(crate) fn task_ended(&self) {
        self.aborted.store(true, Ordering::SeqCst);
        self.queue.locked().clear();
        self.kept.store(0, Ordering::SeqCst);
        self.mid_write.store(false, Ordering::SeqCst);
        self.let_go.store(true, Ordering::SeqCst);
    }

    /// How many writes it keeps to write; for a test.
    pub fn kept(&self) -> usize {
        self.queue.locked().len() + self.kept.load(Ordering::SeqCst)
    }

    /// Whether its task is part way through writing it, the kernel having taken no more; for a test.
    pub fn mid_write(&self) -> bool {
        self.mid_write.load(Ordering::SeqCst)
    }

    /// The capacity of its WebSocket writer's buffer; for a test.
    pub fn held_capacity(&self) -> usize {
        self.held_capacity.load(Ordering::SeqCst)
    }

    /// Whether its task has ended and let its socket go; for a test.
    pub fn let_go(&self) -> bool {
        self.let_go.load(Ordering::SeqCst)
    }

    /// Waits until the connection is to end at once: aborted, or closed with [`Conn::close`]. Its task's, while it
    /// has yet to read or write.
    pub async fn ended_early(&self) {
        std::future::poll_fn(|cx| {
            self.wake.register(cx.waker());
            if self.aborted() || self.close_now() { Poll::Ready(()) } else { Poll::Pending }
        })
        .await
    }
}

/// What the task has to write, in order.
enum Out {
    Bytes(Vec<u8>),
    /// The bytes `from..to` of a buffer lent.
    Lent(Vec<u8>, usize, usize, Sent),
    Frame(Arc<[u8]>),
    /// A WebSocket's frames that answer what the peer sent: its pongs, its echoes, its Close.
    Answer(Vec<u8>),
}

impl Out {
    fn bytes(&self) -> &[u8] {
        match self {
            Out::Bytes(b) | Out::Answer(b) => b,
            Out::Lent(b, from, to, _) => &b[*from..*to],
            Out::Frame(f) => f,
        }
    }
}

thread_local! {
    static READ: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0u8; 8192]);
}

/// The most items one write offers the kernel, and reads one turn takes, so that a flood takes turns with the task's
/// neighbours.
const BATCH: usize = 64;
const READS: usize = 8;

struct Driver<'a, S, R> {
    stream: S,
    conn: &'a Conn,
    link: Option<Link>,
    read: R,
    /// The item being written first, `at` of its bytes already taken by the kernel; `counted` of each still in the
    /// connection's count of what waits.
    pending: VecDeque<(Out, u64)>,
    at: usize,
    close_reached: bool,
    /// A WebSocket's end the wire asked for: what is pending is written, then the connection ends.
    ending: bool,
    close_wait: Option<Pin<Box<tokio::time::Sleep>>>,
    hold: Option<Pin<Box<tokio::time::Sleep>>>,
    unflushed: bool,
    /// The runtime has heard of the socket being writable: from then a write that is pending is the kernel taking no
    /// more, not the runtime yet to ask it.
    primed: bool,
    /// Something was taken or dropped since [`Conn::on_drained`]'s callback last ran: it runs once all is written,
    /// whether or not the pass that took it wrote it all (ChannelLink.java's `serve` and `drop`).
    undrained: bool,
    /// The [`Out::Answer`]s pending: while any waits for the kernel, the peer is read no further.
    answers: usize,
}

enum Wrote {
    All,
    Blocked,
    Failed,
}

impl<S: AsyncRead + AsyncWrite + Unpin, R: FnMut(&[u8]) -> bool> Driver<'_, S, R> {
    /// The item at the head is the kernel's to take: no longer among what waits.
    fn take_head(&mut self) {
        if let Some((_, counted)) = self.pending.front_mut() {
            self.conn.queued.fetch_sub(std::mem::take(counted), Ordering::SeqCst);
        }
    }

    /// Whether what is handed over is taken now: not while all of it is held for its time.
    fn due(&mut self, cx: &mut Context<'_>) -> bool {
        let seen = self.conn.seen.swap(false, Ordering::SeqCst);
        let mut until = self.conn.held_until.locked();
        let Some(at) = *until else {
            return true;
        };
        if !seen && Instant::now() < at {
            let hold = self.hold.get_or_insert_with(|| Box::pin(tokio::time::sleep_until(at.into())));
            if hold.as_mut().poll(cx).is_pending() {
                return false;
            }
        }
        *until = None;
        self.hold = None;
        true
    }

    /// Takes what was handed over off the queue. A WebSocket's only once all before it has gone to the kernel, so
    /// that what waits is counted against the bound; all of the stream's bytes then go as one frame.
    fn take(&mut self) -> bool {
        let Some(link) = self.link.as_mut() else {
            let mut q = self.conn.queue.locked();
            let mut took = false;
            while let Some(item) = q.pop_front() {
                took = true;
                let counted = item.counted();
                match item {
                    Item::Bytes(b) | Item::Message(b) => self.pending.push_back((Out::Bytes(b), counted)),
                    Item::Lent(b, n, sent) => self.pending.push_back((Out::Lent(b, 0, n, sent), counted)),
                    Item::MessageLent(b, from, to, sent) => {
                        self.pending.push_back((Out::Lent(b, from, to, sent), counted))
                    }
                    Item::Frame(f) => self.pending.push_back((Out::Frame(f), counted)),
                    Item::StopDeflating => {}
                    Item::Close(_) => {
                        self.close_reached = true;
                        break;
                    }
                }
            }
            return took;
        };
        if !self.pending.is_empty() {
            return false;
        }
        let items: Vec<Item> = self.conn.queue.locked().drain(..).collect();
        let took = !items.is_empty();
        let mut wire = Vec::new();
        for item in items {
            self.conn.queued.fetch_sub(item.counted(), Ordering::SeqCst);
            if self.close_reached {
                continue;
            }
            match item {
                Item::Bytes(b) => link.write(&b),
                Item::Lent(b, n, sent) => {
                    link.write(&b[..n]);
                    sent(b);
                }
                Item::Message(b) => link.message(&b, &mut wire),
                // Uncompressed by the wire, the buffer goes as it is behind its frame's head: no copy.
                Item::MessageLent(b, from, to, sent) => {
                    if link.head(to - from, &mut wire) {
                        self.pending.push_back((Out::Bytes(std::mem::take(&mut wire)), 0));
                        self.pending.push_back((Out::Lent(b, from, to, sent), 0));
                    } else {
                        link.message(&b[from..to], &mut wire);
                        sent(b);
                    }
                }
                Item::Frame(f) => {
                    link.flush(&mut wire);
                    if !wire.is_empty() {
                        self.pending.push_back((Out::Bytes(std::mem::take(&mut wire)), 0));
                    }
                    self.pending.push_back((Out::Frame(f), 0));
                }
                Item::StopDeflating => {
                    link.flush(&mut wire);
                    link.stop_deflating();
                }
                Item::Close(status) => {
                    link.flush(&mut wire);
                    self.close_reached = true;
                    // A close after the writes ends a WebSocket with its Close, the reader reading on to the peer's:
                    // a deliberate deviation (design §2, D-ws-close).
                    match link.close(status, &mut wire) {
                        Asked::EndNow => self.ending = true,
                        Asked::Wait => self.close_wait = Some(Box::pin(tokio::time::sleep(ws::CLOSE_WAIT))),
                    }
                }
            }
        }
        link.flush(&mut wire);
        self.conn.held_capacity.store(link.held_capacity(), Ordering::SeqCst);
        if !wire.is_empty() {
            self.pending.push_back((Out::Bytes(wire), 0));
        }
        took
    }

    /// Writes what is pending as far as the kernel takes it, many items in one call.
    fn write(&mut self, cx: &mut Context<'_>) -> Wrote {
        while !self.pending.is_empty() {
            self.take_head();
            let mut slices: Vec<IoSlice> = Vec::with_capacity(std::cmp::min(self.pending.len(), BATCH));
            for (i, (out, _)) in self.pending.iter().take(BATCH).enumerate() {
                slices.push(IoSlice::new(if i == 0 { &out.bytes()[self.at..] } else { out.bytes() }));
            }
            let n = match Pin::new(&mut self.stream).poll_write_vectored(cx, &slices) {
                Poll::Ready(Ok(0)) | Poll::Ready(Err(_)) => return Wrote::Failed,
                Poll::Ready(Ok(n)) => n,
                Poll::Pending => return Wrote::Blocked,
            };
            self.unflushed = true;
            let mut left = n;
            while left > 0 {
                let rest = self.pending[0].0.bytes().len() - self.at;
                if left < rest {
                    self.at += left;
                    break;
                }
                left -= rest;
                self.at = 0;
                match self.pending.pop_front() {
                    Some((Out::Lent(buf, _, _, sent), _)) => sent(buf),
                    Some((Out::Answer(_), _)) => self.answers -= 1,
                    _ => {}
                }
                self.take_head();
            }
        }
        if self.unflushed {
            match Pin::new(&mut self.stream).poll_flush(cx) {
                Poll::Ready(Ok(())) => self.unflushed = false,
                Poll::Ready(Err(_)) => return Wrote::Failed,
                Poll::Pending => return Wrote::Blocked,
            }
        }
        Wrote::All
    }

    /// What the peer sent: the stream's bytes to `read`, a WebSocket's through its link. False once the connection is
    /// to end at once.
    fn took(&mut self, bytes: &[u8]) -> bool {
        let Some(link) = self.link.as_mut() else {
            return (self.read)(bytes);
        };
        let mut stream = Vec::new();
        let mut wire = Vec::new();
        let flow = link.feed(bytes, &mut stream, &mut wire);
        let reads_on = stream.is_empty() || (self.read)(&stream);
        if !wire.is_empty() {
            self.pending.push_back((Out::Answer(wire), 0));
            self.answers += 1;
        }
        if flow == Flow::End {
            self.ending = true;
        }
        reads_on
    }

    /// One turn: ready once the connection has ended.
    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        self.conn.wake.register(cx.waker());
        loop {
            if self.conn.aborted() {
                return Poll::Ready(());
            }
            if !self.primed {
                match Pin::new(&mut self.stream).poll_write(cx, &[]) {
                    Poll::Ready(Ok(_)) => self.primed = true,
                    Poll::Ready(Err(_)) => return Poll::Ready(()),
                    Poll::Pending => return Poll::Pending,
                }
            }
            // A WebSocket's queue waits behind what is pending: once that has gone, the queue's turn comes at once.
            let behind = self.link.is_some() && !self.pending.is_empty();
            let took = !self.close_reached && !self.ending && self.due(cx) && self.take();
            self.undrained |= took | self.conn.dropped.swap(false, Ordering::SeqCst);
            let wrote = self.write(cx);
            self.conn.kept.store(self.pending.len(), Ordering::SeqCst);
            self.conn.mid_write.store(matches!(wrote, Wrote::Blocked), Ordering::SeqCst);
            match wrote {
                Wrote::Failed => return Poll::Ready(()),
                // The kernel takes no more now: a close at once ends here, what is left dropped. A WebSocket whose
                // Close is all that is left waits for the peer's, or its time.
                Wrote::Blocked if self.conn.close_now() && !(self.link.is_some() && self.close_reached) => {
                    return Poll::Ready(());
                }
                Wrote::Blocked => {}
                Wrote::All => {
                    // Everything handed over before the close is written, or all the wire had to say at its end.
                    if self.ending || self.close_reached && self.link.is_none() {
                        return Poll::Ready(());
                    }
                    if behind && !self.close_reached {
                        continue;
                    }
                    if self.undrained {
                        let drained = self.conn.drained.locked().clone();
                        if let Some(r) = drained.filter(|_| self.conn.queue.locked().is_empty()) {
                            self.undrained = false;
                            r();
                        }
                    }
                }
            }
            if self.close_wait.as_mut().is_some_and(|t| t.as_mut().poll(cx).is_ready()) {
                return Poll::Ready(());
            }
            if self.ending {
                return Poll::Pending;
            }
            // What the peer sent is answered before more of it is read, so a peer that takes no answers stops being
            // read: what it sends waits in the sockets' buffers. The write left pending has the task woken.
            if self.answers > 0 {
                return Poll::Pending;
            }
            // Read whenever the peer sends, the game's inbox having no bound, as Netty reads on; so many buffers a
            // turn, so a flood takes turns with the shard's other connections.
            let mut answered = false;
            for reads in 0.. {
                if reads == READS {
                    cx.waker().wake_by_ref();
                    return Poll::Pending;
                }
                let before = self.pending.len();
                let reads_on = READ.with(|buf| {
                    let mut buf = buf.borrow_mut();
                    let mut b = ReadBuf::new(&mut buf);
                    match Pin::new(&mut self.stream).poll_read(cx, &mut b) {
                        Poll::Ready(Ok(())) if b.filled().is_empty() => Some(false),
                        Poll::Ready(Ok(())) => Some(self.took(b.filled())),
                        Poll::Ready(Err(_)) => Some(false),
                        Poll::Pending => None,
                    }
                });
                match reads_on {
                    // The peer's end of stream, or a stream that broke: Netty, without half-closure, closes the
                    // channel at the peer's end and fails what was still to be written (Server.java:508-511 sets no
                    // ALLOW_HALF_CLOSURE): so does this.
                    Some(false) => return Poll::Ready(()),
                    Some(true) => {
                        answered |= self.pending.len() > before;
                        if self.ending || self.answers > 0 {
                            break;
                        }
                    }
                    None => break,
                }
            }
            if !answered && !self.ending {
                return Poll::Pending;
            }
        }
    }
}

/// Reads and writes `stream` until the connection ends, each read's bytes to `read`, which says whether it reads on;
/// `link` a WebSocket's wire after its upgrade, fed `first`, what was read past the upgrade's request.
pub async fn drive<S>(stream: S, conn: &Conn, link: Option<Link>, first: &[u8], read: impl FnMut(&[u8]) -> bool)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut d = Driver {
        stream,
        conn,
        link,
        read,
        pending: VecDeque::new(),
        at: 0,
        close_reached: false,
        ending: false,
        close_wait: None,
        hold: None,
        unflushed: false,
        primed: false,
        undrained: false,
        answers: 0,
    };
    // Declared after the driver, so told once the socket has gone, however the task ends.
    let _let_go = LetGo(conn);
    if first.is_empty() || d.took(first) {
        std::future::poll_fn(|cx| d.poll(cx)).await;
    }
}

struct LetGo<'a>(&'a Conn);

impl Drop for LetGo<'_> {
    fn drop(&mut self) {
        self.0.task_ended();
    }
}

/// Reads and writes `stream` until it ends, each read's bytes to `read`; then `closed` once.
pub async fn run<S>(stream: S, conn: Arc<Conn>, read: impl FnMut(&[u8]) -> bool, closed: impl FnOnce())
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    drive(stream, &conn, None, &[], read).await;
    closed();
}
