//! live-map's test fixture `Viewer` (testFixtures' `openrsc.livemap.stream.Viewer`): a viewer on a fake socket that
//! keeps every frame sent to it; and `CountDownLatch`.

#![allow(dead_code)]

use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use fastrsc_live_map::stream::{CloseStatus, Message, Session, StreamClient};
use fastrsc_map::json::Node;

/// `CountDownLatch` of one count.
#[derive(Default)]
pub struct Latch {
    open: Mutex<bool>,
    cond: Condvar,
}

impl Latch {
    pub fn new() -> Arc<Latch> {
        Arc::new(Latch::default())
    }

    pub fn count_down(&self) {
        *self.open.lock().unwrap() = true;
        self.cond.notify_all();
    }

    pub fn is_open(&self) -> bool {
        *self.open.lock().unwrap()
    }

    pub fn wait(&self) {
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.cond.wait(open).unwrap();
        }
    }

    /// Whether it opened within `ms`.
    pub fn wait_ms(&self, ms: u64) -> bool {
        let open = self.open.lock().unwrap();
        *self.cond.wait_timeout_while(open, Duration::from_millis(ms), |o| !*o).unwrap().0
    }
}

/// A viewer on a fake socket. Every text frame sent, in `sent`; every binary frame, in `binary` (Java's also decodes a
/// world tick to its JSON, which no test of this crate sends).
pub struct Viewer {
    pub sent: Receiver<String>,
    pub binary: Receiver<Vec<u8>>,
    pub closed: Arc<Latch>,
    pub client: Arc<StreamClient>,
}

struct Socket {
    readable: Option<Arc<Latch>>,
    sent: Mutex<Sender<String>>,
    binary: Mutex<Sender<Vec<u8>>>,
    closed: Arc<Latch>,
}

impl Session for Socket {
    fn id(&self) -> String {
        "viewer".into()
    }

    fn is_open(&self) -> bool {
        !self.closed.is_open()
    }

    fn send(&self, message: &Message) -> io::Result<()> {
        if let Some(r) = &self.readable {
            r.wait();
        }
        match message {
            Message::Text(t) => {
                let _ = self.sent.lock().unwrap().send(t.to_string());
            }
            Message::Binary(b) => {
                let _ = self.binary.lock().unwrap().send(b.to_vec());
            }
        }
        Ok(())
    }

    fn close(&self, _status: &CloseStatus) -> io::Result<()> {
        self.closed.count_down();
        Ok(())
    }
}

impl Viewer {
    pub fn new(authed: bool) -> Viewer {
        Viewer::at(authed, None, "peer")
    }

    /// A viewer at `peer` whose every send waits on `readable` first, when it is given.
    pub fn at(authed: bool, readable: Option<Arc<Latch>>, peer: &str) -> Viewer {
        let (tx, sent) = channel();
        let (btx, binary) = channel();
        let closed = Latch::new();
        let socket = Socket { readable, sent: Mutex::new(tx), binary: Mutex::new(btx), closed: Arc::clone(&closed) };
        let client = StreamClient::new(Arc::new(socket), authed, peer);
        Viewer { sent, binary, closed, client }
    }

    /// The next topic frame's `d`, waiting up to 5 seconds; fails on a frame of another event.
    pub fn next(&self) -> Node {
        let frame = self.sent.recv_timeout(Duration::from_secs(5)).expect("expected a frame");
        let node = Node::parse(&frame).unwrap();
        assert_eq!("t", node.path("e").as_string().unwrap(), "{frame}");
        node.path("d").clone()
    }

    /// The `d` of the next topic frame `wanted` accepts, skipping the others.
    pub fn next_where(&self, wanted: impl Fn(&Node) -> bool) -> Node {
        loop {
            let d = self.next();
            if wanted(&d) {
                return d;
            }
        }
    }

    /// The next frame as sent, or none when none comes within 400 ms.
    pub fn poll(&self) -> Option<String> {
        self.sent.recv_timeout(Duration::from_millis(400)).ok()
    }

    /// The next frame within `ms`.
    pub fn poll_ms(&self, ms: u64) -> Option<String> {
        self.sent.recv_timeout(Duration::from_millis(ms)).ok()
    }

    /// The next frame of `event`, skipping frames of other events.
    pub fn next_event(&self, event: &str) -> Node {
        loop {
            let frame =
                self.sent.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| panic!("expected a {event} frame"));
            let node = Node::parse(&frame).unwrap();
            if node.path("e").as_string().unwrap() == event {
                return node.path("d").clone();
            }
        }
    }
}

pub fn json(s: &str) -> Node {
    Node::parse(s).unwrap()
}
