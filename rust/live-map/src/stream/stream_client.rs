//! `StreamClient`: one viewer's socket, with a sender thread of its own, so a slow viewer delays nobody else.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::Instant;

use crate::log::{self, Level, Logger};
use crate::stream::session::{CloseStatus, Message, Session};

static LOG: LazyLock<Logger> = LazyLock::new(|| log::logger("openrsc.livemap.stream.StreamClient"));

const QUEUE_CAP: usize = 1024;

/// The queue's cap in characters of text and bytes of binary frames.
const QUEUE_CHARS_CAP: i64 = 32 << 20;

/// Subscriptions a viewer may open in a burst, and how many more it earns each second.
const SUBSCRIBE_BURST: f64 = 32.0;

const SUBSCRIBES_PER_SECOND: f64 = 4.0;

/// How long a close frame of a status other than 1000 may take to go out, in ms. Tomcat gives it 50 by default and
/// then drops the connection without one, which the viewer sees as 1006 (WsSession.java:776, Tomcat 11.0.21).
const CLOSE_FRAME_MS: u64 = 5_000;

static SERIALS: AtomicU64 = AtomicU64::new(0);

/// A frame queued and its size as it was offered; no frame for the sender's cue to close the socket, queued behind any
/// frame it is sending.
struct Queued {
    msg: Option<Message>,
    size: i64,
}

/// `ArrayBlockingQueue` of [`QUEUE_CAP`], and the sender thread's interrupt.
struct Queue {
    items: VecDeque<Queued>,
    interrupted: bool,
}

/// What `synchronized (this)` guards.
struct Guarded {
    held: Option<Vec<Message>>,
    subscribe_tokens: f64,
    tokens_at: Instant,
}

pub struct StreamClient {
    serial: u64,
    session: Arc<dyn Session>,
    authed: bool,
    peer: String,
    queue: Mutex<Queue>,
    ready: Condvar,
    closed: AtomicBool,
    queued_chars: AtomicI64,
    close_with: Mutex<CloseStatus>,
    live_frames: AtomicBool,
    guarded: Mutex<Guarded>,
}

impl StreamClient {
    /// `peer` is the viewer's address: anonymous viewers at one address share their caps. Starts the sender thread,
    /// `map-stream-<id>`.
    pub fn new(session: Arc<dyn Session>, authed: bool, peer: &str) -> Arc<StreamClient> {
        give_close_frames_time(&*session);
        let client = Arc::new(StreamClient {
            serial: SERIALS.fetch_add(1, Ordering::Relaxed),
            session,
            authed,
            peer: peer.to_string(),
            queue: Mutex::new(Queue { items: VecDeque::new(), interrupted: false }),
            ready: Condvar::new(),
            closed: AtomicBool::new(false),
            queued_chars: AtomicI64::new(0),
            close_with: Mutex::new(CloseStatus::NORMAL),
            live_frames: AtomicBool::new(true),
            guarded: Mutex::new(Guarded { held: None, subscribe_tokens: SUBSCRIBE_BURST, tokens_at: Instant::now() }),
        });
        let sender = Arc::clone(&client);
        std::thread::Builder::new()
            .name(format!("map-stream-{}", client.session.id()))
            .spawn(move || sender.drain())
            .expect("a sender thread");
        client
    }

    /// The client's identity, which Java's maps key it by.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    pub fn session(&self) -> &Arc<dyn Session> {
        &self.session
    }

    pub fn authed(&self) -> bool {
        self.authed
    }

    pub fn peer(&self) -> &str {
        &self.peer
    }

    /// Whether the viewer may open another subscription now; each one spends a token of a slowly refilled burst.
    pub(crate) fn take_subscribe_token(&self) -> bool {
        let mut g = self.guarded.lock().unwrap();
        let now = Instant::now();
        let earned = now.duration_since(g.tokens_at).as_nanos() as f64 / 1e9 * SUBSCRIBES_PER_SECOND;
        g.subscribe_tokens = SUBSCRIBE_BURST.min(g.subscribe_tokens + earned);
        g.tokens_at = now;
        if g.subscribe_tokens < 1.0 {
            return false;
        }
        g.subscribe_tokens -= 1.0;
        true
    }

    /// Whether the viewer takes the live frames; off while it is sent something else, such as a replay.
    pub fn live_frames(&self) -> bool {
        self.live_frames.load(Ordering::SeqCst)
    }

    pub fn set_live_frames(&self, v: bool) {
        self.live_frames.store(v, Ordering::SeqCst);
    }

    pub fn is_open(&self) -> bool {
        !self.closed.load(Ordering::SeqCst) && self.session.is_open()
    }

    /// Queues a frame for this viewer's own sender thread and never waits: a viewer whose backlog passes the queue's
    /// frame or size cap is dropped, its socket closed on another thread, so a slow viewer costs nobody else time.
    pub fn offer(&self, msg: Message) -> bool {
        let mut g = self.guarded.lock().unwrap();
        let Some(held) = g.held.as_mut() else {
            return self.enqueue(msg);
        };
        if held.len() >= QUEUE_CAP {
            self.drop_slow();
            return false;
        }
        held.push(msg);
        !self.closed.load(Ordering::SeqCst)
    }

    /// Keeps every frame offered from now on back until [`StreamClient::release`], for a seed built after its base
    /// was taken.
    pub fn hold(&self) {
        let mut g = self.guarded.lock().unwrap();
        if g.held.is_none() {
            g.held = Some(Vec::new());
        }
    }

    /// Queues `first`, then the frames held back since [`StreamClient::hold`], and lets frames through again.
    pub fn release(&self, first: Vec<Message>) {
        let mut g = self.guarded.lock().unwrap();
        let later = g.held.take().unwrap_or_default();
        for m in first {
            self.enqueue(m);
        }
        for m in later {
            self.enqueue(m);
        }
    }

    fn enqueue(&self, msg: Message) -> bool {
        if self.closed.load(Ordering::SeqCst) {
            return false;
        }
        let chars = msg.payload_length() as i64;
        if self.queued_chars.fetch_add(chars, Ordering::SeqCst) + chars <= QUEUE_CHARS_CAP
            && self.queue_offer(Queued { msg: Some(msg), size: chars })
        {
            return true;
        }
        self.queued_chars.fetch_add(-chars, Ordering::SeqCst);
        self.drop_slow();
        false
    }

    fn queue_offer(&self, q: Queued) -> bool {
        let mut queue = self.queue.lock().unwrap();
        if queue.items.len() >= QUEUE_CAP {
            return false;
        }
        queue.items.push_back(q);
        self.ready.notify_all();
        true
    }

    fn drop_slow(&self) {
        let id = self.session.id();
        LOG(Level::Info, &format!("stream client {id}: outbound queue full — dropping slow viewer"), None);
        if self.shut() {
            let session = Arc::clone(&self.session);
            let _ = std::thread::Builder::new()
                .name(format!("map-stream-close-{id}"))
                .spawn(move || close_session(&*session, &CloseStatus::NORMAL));
        }
    }

    /// Closes the socket with [`CloseStatus::NORMAL`].
    pub fn close(&self) {
        self.close_with(CloseStatus::NORMAL);
    }

    /// Closes the socket with `status`, dropping what is queued; a socket closed already is left as it is. The close
    /// frame goes out from the sender thread, after the frame it is sending, so the caller never waits on the viewer
    /// and the frame is never cut short.
    pub fn close_with(&self, status: CloseStatus) {
        if self.closed.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return;
        }
        *self.close_with.lock().unwrap() = status.clone();
        self.queue.lock().unwrap().items.clear();
        self.queued_chars.store(0, Ordering::SeqCst);
        if !self.queue_offer(Queued { msg: None, size: 0 }) {
            self.interrupt();
            close_session(&*self.session, &status);
        }
    }

    fn shut(&self) -> bool {
        if self.closed.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return false;
        }
        self.queue.lock().unwrap().items.clear();
        self.queued_chars.store(0, Ordering::SeqCst);
        self.interrupt();
        true
    }

    /// `sender.interrupt()`: the sender stops at its next wait for a frame. A send under way is not cut short.
    fn interrupt(&self) {
        self.queue.lock().unwrap().interrupted = true;
        self.ready.notify_all();
    }

    /// `queue.take()`; none once interrupted.
    fn take(&self) -> Option<Queued> {
        let mut queue = self.queue.lock().unwrap();
        loop {
            if queue.interrupted {
                return None;
            }
            if let Some(q) = queue.items.pop_front() {
                return Some(q);
            }
            queue = self.ready.wait(queue).unwrap();
        }
    }

    fn drain(&self) {
        loop {
            // Dropped as a slow viewer: the socket is closed on another thread.
            let Some(q) = self.take() else { return };
            let Some(msg) = q.msg else { break };
            self.queued_chars.fetch_add(-q.size, Ordering::SeqCst);
            if !self.closed.load(Ordering::SeqCst) && self.session.send(&msg).is_err() {
                // Connection died mid-send (tab closed, network drop); the container's close callback tears down the
                // rest.
                self.closed.store(true, Ordering::SeqCst);
                break;
            }
        }
        let status = self.close_with.lock().unwrap().clone();
        close_session(&*self.session, &status);
    }
}

/// Gives a close frame of `session` the time to go out that a frame of the stream has, for a close of a socket that no
/// stream client sends on.
pub fn give_close_frames_time(session: &dyn Session) {
    session.give_close_frames_time(CLOSE_FRAME_MS);
}

fn close_session(session: &dyn Session, status: &CloseStatus) {
    // Already closed / transport gone: nothing to release.
    let _ = session.close(status);
}
