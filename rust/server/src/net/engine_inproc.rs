//! A hosted engine in the server's process, on a realm's hub (docs/hosted-engine.md §2): its link a pair of ends
//! that hand each other the messages as values, no frame made or read. The engine's end takes what the server tells
//! it ([`Incoming::read`]) and hands the link what it says ([`EngineLink::take`]), on threads of its own; it is held
//! to the socket's bound of what waits for it unread.
//! A deliberate deviation (design §2, D-hosted-engine).

use super::engine_frames::FromServer;
use super::engine_link::{EngineLink, Peer};
use super::engine_links::EngineLinks;
use super::engine_socket::MAX_QUEUED;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

/// The engine's end of a link in the process: what the server tells it, in order.
pub struct Incoming {
    from: Receiver<FromServer>,
    queued: Arc<AtomicI64>,
}

impl Incoming {
    /// The server's next message, waiting for it; an error once the server let go of the link.
    pub fn read(&mut self) -> Result<FromServer, String> {
        let m = self.from.recv().map_err(|_| "the server closed the link".to_string())?;
        self.queued.fetch_sub(m.size() as i64, Ordering::SeqCst);
        Ok(m)
    }
}

/// A new link of `hub` whose far end is in the process: the server's end, which the engine hands what it says, and
/// the engine's, which reads what the server tells it.
pub fn open(hub: &Arc<EngineLinks>, log: Arc<dyn Fn(&str) + Send + Sync>) -> (Arc<EngineLink>, Incoming) {
    let (to, from) = channel();
    let queued = Arc::new(AtomicI64::new(0));
    let peer = Ends { to: Mutex::new(Some(to)), queued: queued.clone(), log };
    let link = hub.open(fastrsc_engine_link::wire::Trusted::grant(), Box::new(peer), -1, -1);
    (link, Incoming { from, queued })
}

/// The server's end: each message handed to the engine's, unless more than [`MAX_QUEUED`] bytes of them wait unread,
/// where the link is let go of as a stuck socket's is.
struct Ends {
    to: Mutex<Option<Sender<FromServer>>>,
    queued: Arc<AtomicI64>,
    log: Arc<dyn Fn(&str) + Send + Sync>,
}

impl Peer for Ends {
    fn send(&self, m: FromServer) {
        let n = m.size() as i64;
        let mut to = self.to.lock().unwrap_or_else(PoisonError::into_inner);
        if self.queued.fetch_add(n, Ordering::SeqCst) + n > MAX_QUEUED {
            if to.take().is_some() {
                (self.log)(&format!("a hosted engine in the process has more than {MAX_QUEUED} B waiting: closing it"));
            }
            return;
        }
        if let Some(t) = to.as_ref()
            && t.send(m).is_err()
        {
            *to = None;
        }
    }

    fn close(&self) {
        self.to.lock().unwrap_or_else(PoisonError::into_inner).take();
    }
}
