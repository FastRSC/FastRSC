//! A link's pipe over a connection of `fastrsc-net`: the endpoint's WebSocket, or the TCP port's socket. The
//! connection's task runs on its shard; the link's reader and writer are threads of their own, which wait here.

use crate::Locked;
use crate::bot_link::Pipe;
use fastrsc_net::conn::Conn;
use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// The most a link's client may have sent that its reader has not taken: past it the link ends, as a reader that
/// stopped reading would leave the client's bytes in its socket.
const MAX_UNREAD: usize = 8 << 20;

#[derive(Default)]
struct Unread {
    chunks: VecDeque<Vec<u8>>,
    /// How much of the first chunk was read.
    at: usize,
    bytes: usize,
    ended: bool,
    /// The link reads nothing more: what comes is let go as it comes.
    discarding: bool,
}

/// What the connection's task has read and the link's reader has not.
#[derive(Default)]
pub struct Inbox {
    unread: Mutex<Unread>,
    more: Condvar,
    /// Told each time the connection has written all it was handed.
    written: Mutex<u64>,
    drained: Condvar,
}

impl Inbox {
    /// More of the link's bytes; whether the connection reads on. The connection's task.
    pub fn push(&self, b: &[u8]) -> bool {
        let mut u = self.unread.locked();
        if u.discarding && !u.ended {
            return true;
        }
        if u.ended || u.bytes + b.len() > MAX_UNREAD {
            return false;
        }
        u.bytes += b.len();
        u.chunks.push_back(b.to_vec());
        self.more.notify_all();
        true
    }

    /// What the client sent and sends from now on let go unread, the connection reading on: a link with no reader.
    pub fn discard(&self) {
        let mut u = self.unread.locked();
        u.discarding = true;
        u.chunks.clear();
        u.at = 0;
        u.bytes = 0;
    }

    /// The connection has ended, or is closed.
    pub fn end(&self) {
        self.unread.locked().ended = true;
        self.more.notify_all();
        self.drained();
    }

    pub fn drained(&self) {
        *self.written.locked() += 1;
        self.drained.notify_all();
    }
}

pub struct ConnPipe {
    pub(crate) conn: Arc<Conn>,
    pub(crate) inbox: Arc<Inbox>,
    pub(crate) web_socket: bool,
}

impl ConnPipe {
    pub fn new(conn: Arc<Conn>, inbox: Arc<Inbox>, web_socket: bool) -> ConnPipe {
        let told = inbox.clone();
        conn.on_drained(Arc::new(move || told.drained()));
        ConnPipe { conn, inbox, web_socket }
    }

    /// What the connection has read and the link's reader has not.
    pub fn inbox(&self) -> &Inbox {
        &self.inbox
    }

    fn gone() -> io::Error {
        io::Error::new(io::ErrorKind::BrokenPipe, "the link's connection has ended")
    }
}

impl Pipe for ConnPipe {
    fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
        let mut guard = self.inbox.unread.locked();
        loop {
            let u = &mut *guard;
            if let Some(first) = u.chunks.front() {
                let n = buf.len().min(first.len() - u.at);
                buf[..n].copy_from_slice(&first[u.at..u.at + n]);
                u.at += n;
                u.bytes -= n;
                if u.at == first.len() {
                    u.chunks.pop_front();
                    u.at = 0;
                }
                return Ok(n);
            }
            if u.ended {
                return Ok(0);
            }
            guard = self.inbox.more.wait(guard).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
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

    /// Waits until the connection has written what it was handed, as a blocking socket's write would: a client that
    /// does not keep up holds the link's writer, and what its worlds write waits in the link's queue, to its bound.
    fn flush(&self) -> io::Result<()> {
        let mut told = self.inbox.written.locked();
        loop {
            if self.conn.aborted() {
                return Err(ConnPipe::gone());
            }
            if self.conn.queued() == 0 && self.conn.kept() == 0 && !self.conn.mid_write() {
                return Ok(());
            }
            // The connection tells a drain only when it took and wrote everything in one turn: looked at again soon.
            told = self
                .inbox
                .drained
                .wait_timeout(told, Duration::from_millis(2))
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
    }

    fn close(&self) {
        self.conn.abort();
        self.inbox.end();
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

#[cfg(test)]
mod tests {
    use super::{Inbox, MAX_UNREAD};

    /// An inbox let go of keeps nothing of what came or comes, however much, and reads on until the connection ends.
    #[test]
    fn a_discarded_inbox_keeps_nothing_and_reads_on() {
        let inbox = Inbox::default();
        assert!(inbox.push(b"held"));
        inbox.discard();
        assert_eq!(0, inbox.unread.lock().unwrap().bytes);
        let big = vec![0u8; 1 << 20];
        for _ in 0..2 * MAX_UNREAD / big.len() {
            assert!(inbox.push(&big), "read on past the bound of what is kept");
        }
        let u = inbox.unread.lock().unwrap();
        assert_eq!((0, 0), (u.bytes, u.chunks.len()));
        drop(u);
        inbox.end();
        assert!(!inbox.push(b"late"), "an ended connection reads no more");
    }
}
