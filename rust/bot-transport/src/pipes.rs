//! A link's pipe over a connection of `fastrsc-net`: the endpoint's WebSocket, or the TCP port's socket. The
//! connection's task runs on its shard and hands what it reads to the link's [`Feed`]; the link is read and written
//! on the I/O threads ([`crate::link_io`]), and waits for nothing here.

use crate::Locked;
use crate::bot_link::{Fed, Pipe};
use crate::link_io::MAX_UNREAD;
use fastrsc_net::conn::Conn;
use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex, Weak};

#[derive(Default)]
struct Held {
    to: Option<Weak<dyn Fed>>,
    /// What came before the link was started.
    early: VecDeque<Vec<u8>>,
    early_bytes: usize,
    ended: bool,
}

/// What the connection's task reads, handed to its link: held until the link is started, then handed at once.
#[derive(Default)]
pub struct Feed {
    held: Mutex<Held>,
}

impl Feed {
    /// More of the link's bytes; whether the connection reads on. The connection's task.
    pub fn push(&self, b: &[u8]) -> bool {
        let mut h = self.held.locked();
        if let Some(to) = h.to.clone() {
            drop(h);
            return to.upgrade().is_some_and(|l| l.input(b));
        }
        if h.ended || h.early_bytes + b.len() > MAX_UNREAD {
            return false;
        }
        h.early_bytes += b.len();
        h.early.push_back(b.to_vec());
        true
    }

    /// The connection has ended, or is closed.
    pub fn end(&self) {
        let mut h = self.held.locked();
        match h.to.clone() {
            Some(to) => {
                drop(h);
                if let Some(l) = to.upgrade() {
                    l.input_ended();
                }
            }
            None => h.ended = true,
        }
    }

    /// The connection has written all it was handed.
    pub fn drained(&self) {
        let to = self.held.locked().to.clone();
        if let Some(l) = to.and_then(|to| to.upgrade()) {
            l.drained();
        }
    }

    /// From now on what is read goes to `to`, what came before first.
    pub fn attach(&self, to: Weak<dyn Fed>) {
        let mut h = self.held.locked();
        if let Some(l) = to.upgrade() {
            for b in std::mem::take(&mut h.early) {
                l.input(&b);
            }
            if h.ended {
                l.input_ended();
            }
        }
        h.early_bytes = 0;
        h.to = Some(to);
    }
}

pub struct ConnPipe {
    pub(crate) conn: Arc<Conn>,
    pub(crate) feed: Arc<Feed>,
    pub(crate) web_socket: bool,
}

impl ConnPipe {
    pub fn new(conn: Arc<Conn>, feed: Arc<Feed>, web_socket: bool) -> ConnPipe {
        ConnPipe { conn, feed, web_socket }
    }

    fn gone() -> io::Error {
        io::Error::new(io::ErrorKind::BrokenPipe, "the link's connection has ended")
    }
}

impl Pipe for ConnPipe {
    fn start(&self, to: Weak<dyn Fed>) {
        let told = self.feed.clone();
        self.conn.on_drained(Arc::new(move || told.drained()));
        self.feed.attach(to);
    }

    fn write(&self, b: &[u8]) -> io::Result<()> {
        if self.conn.message(b.to_vec()) { Ok(()) } else { Err(ConnPipe::gone()) }
    }

    fn write_lent(
        &self,
        buf: Vec<u8>,
        from: usize,
        to: usize,
        sent: Box<dyn FnOnce(Vec<u8>) + Send>,
    ) -> io::Result<()> {
        if self.conn.message_lent(buf, from, to, sent) { Ok(()) } else { Err(ConnPipe::gone()) }
    }

    /// Whether the connection has written what it was handed, as a blocking socket's write would have: a client that
    /// does not keep up holds the link's next batch, and what its worlds write waits in the link's queue, to its bound.
    /// The connection tells its drain, and its end.
    fn written(&self) -> io::Result<bool> {
        if self.conn.aborted() {
            return Err(ConnPipe::gone());
        }
        Ok(self.conn.queued() == 0 && self.conn.kept() == 0 && !self.conn.mid_write())
    }

    fn close(&self) {
        self.conn.abort();
        self.feed.end();
    }

    fn close_with(&self, status: u16) {
        if self.web_socket {
            self.conn.close_with(status);
        } else {
            self.close();
        }
    }

    fn stop_deflating(&self) {
        self.conn.stop_deflating();
    }
}
