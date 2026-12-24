//! What a connection with no player has read, as its IO reads it, and the session id its timer sends; the world's
//! ports and the launcher's share it, so a client gets its session id at the same time from either.
//!
//! Which frames the game thread is handed: upstream's channel read sends a short packet with no player nowhere
//! (RSCConnectionHandler.java:94-107), so one that changes nothing in the pre-login read (`PreLogin.read`) is dropped
//! here and never queued for the game thread. What every frame read changes, the session id no longer to be sent
//! (RSCConnectionHandler.java:67), the connection's first frame changes; a session request of a 196 to 204 client
//! (RSCConnectionHandler.java:76-93) changes something the first time only.
//!
//! The session id: upstream starts a thread when the channel becomes active, at its accept, which sleeps
//! `session_id_sender_timer` ms of wall time, then makes the id the connection's and writes it: eight bytes once a
//! session request was read, four when nothing was read, else nothing (RSCConnectionHandler.java:37-46,
//! RSCSessionIdSender.java:26-44). [`Gate`] is that state with no clock of its own, its owner telling it when the
//! timer ran; [`PreLoginGate`] is a world's, timed from the accept on one thread for every gate, on no game thread.

use crate::Locked;
use crate::event::Connection;
use std::collections::BinaryHeap;
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

/// `session_id_sender_timer`'s default (ServerConfiguration.java:437).
pub const SESSION_ID_MS: u64 = 640;

/// The session id made the connection's: the id, and the bytes that tell the client, none when it is told nothing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Decided {
    pub id: i32,
    pub bytes: Vec<u8>,
}

/// One connection's pre-login state. Its owner serializes its calls.
#[derive(Default)]
pub struct Gate {
    read: bool,
    session_request: bool,
    due: bool,
    given: bool,
    id: i32,
    /// Sent or cancelled: nothing more of the session id.
    done: bool,
    session_id: Option<i32>,
}

fn session_request(opcode: i32, length: i32, payload: &[u8]) -> bool {
    length == 2 && opcode == 32 && !payload.is_empty() && payload[0] <= 31
}

impl Gate {
    pub fn new() -> Gate {
        Gate::default()
    }

    /// A gate that sends no session id: a lockstep world's, whose game thread sends it, or a bot channel's.
    pub fn silent() -> Gate {
        Gate { done: true, ..Gate::default() }
    }

    /// Whether the game thread is handed a frame of `opcode`, `length` (upstream's `Packet.getLength`) and `payload`,
    /// read with a player on the connection or not.
    pub fn passes(&mut self, joined: bool, opcode: i32, length: i32, payload: &[u8]) -> bool {
        if joined {
            return true;
        }
        if !self.read {
            self.read = true;
            self.session_request = session_request(opcode, length, payload);
            return true;
        }
        if opcode == 19 && length < 2 || length > 10 || opcode == 4 {
            return true;
        }
        if !self.session_request && session_request(opcode, length, payload) {
            self.session_request = true;
            return true;
        }
        false
    }

    /// The session id the timer sends: `Functions.random(0, Integer.MAX_VALUE - 1)`'s (RSCSessionIdSender.java:28).
    /// One given after the timer has run goes at once.
    pub fn id(&mut self, id: i32) -> Option<Decided> {
        assert!(!self.given, "a connection has one session id");
        self.given = true;
        self.id = id;
        if self.due { self.send() } else { None }
    }

    /// The timer ran: the id goes now when its owner has given it.
    pub fn timer_ran(&mut self) -> Option<Decided> {
        self.due = true;
        if self.given { self.send() } else { None }
    }

    fn send(&mut self) -> Option<Decided> {
        if self.done {
            return None;
        }
        self.done = true;
        self.session_id = Some(self.id);
        let b = self.id.to_be_bytes();
        let bytes = if self.session_request {
            vec![0, 0, 0, 0, b[0], b[1], b[2], b[3]]
        } else if !self.read {
            b.to_vec()
        } else {
            Vec::new()
        };
        Some(Decided { id: self.id, bytes })
    }

    /// The connection is gone: no session id from here.
    pub fn cancel(&mut self) {
        self.done = true;
    }

    /// The connection's session id once the timer has made it so.
    pub fn session_id(&self) -> Option<i32> {
        self.session_id
    }

    /// Whether the timer has yet to send the session id.
    pub fn pending(&self) -> bool {
        !self.done
    }
}

struct Due {
    at: Instant,
    gate: Weak<PreLoginGate>,
}

impl PartialEq for Due {
    fn eq(&self, other: &Due) -> bool {
        self.at == other.at
    }
}

impl Eq for Due {}

impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Due) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Due {
    /// The soonest first out of the heap.
    fn cmp(&self, other: &Due) -> std::cmp::Ordering {
        other.at.cmp(&self.at)
    }
}

struct Timers {
    due: Mutex<BinaryHeap<Due>>,
    moved: Condvar,
}

/// Every gate's timer, on one thread.
fn timers() -> &'static Timers {
    static T: OnceLock<&'static Timers> = OnceLock::new();
    T.get_or_init(|| {
        let t: &'static Timers =
            Box::leak(Box::new(Timers { due: Mutex::new(BinaryHeap::new()), moved: Condvar::new() }));
        std::thread::Builder::new()
            .name("session ids".to_string())
            .spawn(move || {
                let mut due = t.due.locked();
                loop {
                    let now = Instant::now();
                    match due.peek().map(|d| d.at) {
                        Some(at) if at <= now => {
                            let gate = due.pop().and_then(|d| d.gate.upgrade());
                            drop(due);
                            if let Some(g) = gate {
                                g.timer_ran();
                            }
                            due = t.due.locked();
                        }
                        Some(at) => {
                            due = t
                                .moved
                                .wait_timeout(due, at - now)
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .0;
                        }
                        None => due = t.moved.wait(due).unwrap_or_else(std::sync::PoisonError::into_inner),
                    }
                }
            })
            .expect("the session id timer's thread");
        t
    })
}

/// A world's gate of one connection. [`PreLoginGate::passes`] on its IO thread; the rest on any. Its methods hold the
/// gate's lock, under which the id's bytes are written and `decided` is told, so that what its owner hands on under
/// [`PreLoginGate::pass`] and from `decided` keeps one order; `decided` calls nothing of the gate's.
pub struct PreLoginGate {
    gate: Mutex<Gate>,
    /// The connection the session id goes to; none for a gate that sends none.
    connection: Option<Arc<dyn Connection>>,
    decided: Option<Box<dyn Fn(i32) + Send + Sync>>,
}

impl PreLoginGate {
    /// A gate that sends no session id: a lockstep world's, whose game thread sends it, or a bot channel's.
    pub fn silent() -> PreLoginGate {
        PreLoginGate { gate: Mutex::new(Gate::silent()), connection: None, decided: None }
    }

    /// A gate whose timer sends `connection` its session id `timer` after `accepted`, once its owner has given the id;
    /// `decided` is then told the id, once, under the gate's lock.
    pub fn sending_session_id(
        connection: Arc<dyn Connection>,
        accepted: Instant,
        timer: Duration,
        decided: Box<dyn Fn(i32) + Send + Sync>,
    ) -> Arc<PreLoginGate> {
        let g = Arc::new(PreLoginGate {
            gate: Mutex::new(Gate::new()),
            connection: Some(connection),
            decided: Some(decided),
        });
        let t = timers();
        t.due.locked().push(Due { at: accepted + timer, gate: Arc::downgrade(&g) });
        t.moved.notify_one();
        g
    }

    /// Whether the game thread is handed `f`.
    pub fn passes(&self, f: &crate::frame::Frame) -> bool {
        self.gate.locked().passes(f.joined, f.opcode, f.length, &f.payload)
    }

    /// Hands `f` on with `hand` when the game thread is to have it, under the gate's lock: the timer's `decided`
    /// comes before the frame or after it, wherever it is handed on to, as it came before or after the gate saw the
    /// frame. `hand` calls nothing of the gate's.
    pub fn pass(&self, f: &crate::frame::Frame, hand: impl FnOnce()) {
        let mut gate = self.gate.locked();
        if gate.passes(f.joined, f.opcode, f.length, &f.payload) {
            hand();
        }
    }

    /// The session id the timer sends; one given after the timer has run goes at once.
    pub fn id(&self, id: i32) {
        let mut gate = self.gate.locked();
        let sent = gate.id(id);
        self.sent(sent);
    }

    fn timer_ran(&self) {
        let mut gate = self.gate.locked();
        let sent = gate.timer_ran();
        self.sent(sent);
    }

    /// Under the gate's lock.
    fn sent(&self, sent: Option<Decided>) {
        let Some(d) = sent else { return };
        if let (false, Some(c)) = (d.bytes.is_empty(), &self.connection) {
            c.write(d.bytes);
        }
        if let Some(decided) = &self.decided {
            decided(d.id);
        }
    }

    /// The connection is gone: no session id from here.
    pub fn cancel(&self) {
        self.gate.locked().cancel();
    }

    /// The connection's session id once the timer has made it so.
    pub fn session_id(&self) -> Option<i32> {
        self.gate.locked().session_id()
    }

    /// Whether the timer has yet to send the session id.
    pub fn pending(&self) -> bool {
        self.gate.locked().pending()
    }
}
