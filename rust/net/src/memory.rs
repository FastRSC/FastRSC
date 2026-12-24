//! Connections with no socket and no thread of their own, for a host that is every client itself: it connects, writes
//! a client's bytes, closes the client's end and takes what the world wrote, each call handing its events to the world
//! on the caller's thread, in order. A connection's bytes are framed and counted as [`crate::socket::SocketTransport`]'s
//! reader frames and counts them, and what the world writes waits for the host to [`Memory::drain`] it, a connection
//! with more than [`crate::conn::MAX_QUEUED`] bytes waiting going as a socket's does (U7). It listens on no port:
//! its port is 0.

use crate::conn::MAX_QUEUED;
use crate::event::{Connection, NetEvent, Sink, Transport};
use crate::frame::FrameDecoder;
use crate::{Locked, Log};
use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

struct Shared {
    log: Log,
    made: Instant,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    sink: Option<Sink>,
    next_ordinal: u32,
    /// In the order they connected.
    by_client_port: Vec<(u16, Arc<Memory>)>,
}

pub struct MemoryTransport {
    shared: Arc<Shared>,
}

impl MemoryTransport {
    pub fn new(log: Log) -> MemoryTransport {
        MemoryTransport { shared: Arc::new(Shared { log, made: Instant::now(), state: Mutex::new(State::default()) }) }
    }

    /// A client's connection from `client_port` and `host`, accepted now: the next accept ordinal.
    pub fn connect(&self, client_port: u16, host: &str) -> Arc<Memory> {
        let (c, sink) = {
            let mut st = self.shared.state.locked();
            let sink = st.sink.clone().expect("not started");
            assert!(
                st.by_client_port.iter().all(|(p, _)| *p != client_port),
                "a connection from port {client_port} is open"
            );
            let c = Arc::new_cyclic(|me| Memory {
                me: me.clone(),
                shared: self.shared.clone(),
                sink: sink.clone(),
                ordinal: st.next_ordinal,
                client_port,
                host: host.to_string(),
                decoder: FrameDecoder::new(),
                st: Mutex::new(MemoryState::default()),
            });
            st.next_ordinal += 1;
            st.by_client_port.push((client_port, c.clone()));
            (c, sink)
        };
        sink(NetEvent::Accepted(c.clone()));
        c
    }

    /// [`Transport::connection_from`], as the connection it is.
    pub fn memory_from(&self, client_port: u16) -> Option<Arc<Memory>> {
        self.shared.state.locked().by_client_port.iter().find(|(p, _)| *p == client_port).map(|(_, c)| c.clone())
    }
}

impl Transport for MemoryTransport {
    fn start(&self, _port: u16, sink: Sink) -> std::io::Result<()> {
        let mut st = self.shared.state.locked();
        assert!(st.sink.is_none(), "started already");
        st.sink = Some(sink);
        Ok(())
    }

    fn port(&self) -> u16 {
        0
    }

    fn connection_from(&self, _listen_port: u16, client_port: u16) -> Option<Arc<dyn Connection>> {
        self.memory_from(client_port).map(|c| c as Arc<dyn Connection>)
    }

    fn host_connections(&self) -> Vec<Arc<dyn Connection>> {
        self.shared.state.locked().by_client_port.iter().map(|(_, c)| c.clone() as Arc<dyn Connection>).collect()
    }

    fn await_accepted(&self, listen_port: u16, client_port: u16, _timeout: Duration) -> Option<Arc<dyn Connection>> {
        self.connection_from(listen_port, client_port)
    }

    fn forget(&self, _listen_port: u16, client_port: u16) {
        self.shared.state.locked().by_client_port.retain(|(p, _)| *p != client_port);
    }

    fn close(&self) {
        let open: Vec<Arc<Memory>> = self.shared.state.locked().by_client_port.iter().map(|(_, c)| c.clone()).collect();
        for c in open {
            c.end();
        }
    }
}

#[derive(Default)]
struct MemoryState {
    out: Vec<u8>,
    handled: u64,
    written: u64,
    joined: bool,
    closing: bool,
    closed: bool,
    /// The world is being told of the end.
    ending: bool,
}

/// One client's connection.
pub struct Memory {
    me: Weak<Memory>,
    shared: Arc<Shared>,
    sink: Sink,
    ordinal: u32,
    client_port: u16,
    host: String,
    decoder: FrameDecoder,
    st: Mutex<MemoryState>,
}

impl Memory {
    fn me(&self) -> Arc<dyn Connection> {
        self.me.upgrade().expect("a connection in use is held")
    }

    /// The client's bytes: each whole frame to the world, then its bytes counted. Nothing once the connection has
    /// ended.
    pub fn receive(&self, bytes: &[u8]) {
        let joined = {
            let st = self.st.locked();
            if st.closed {
                return;
            }
            st.joined
        };
        self.decoder.feed(bytes, joined, &mut |f| {
            let wire = f.wire_bytes as u64;
            (self.sink)(NetEvent::Read(self.me(), f));
            self.st.locked().handled += wire;
        });
        if self.decoder.broken() {
            // RSCConnectionHandler.exceptionCaught closes the channel (RSCConnectionHandler.java:217-220).
            self.end();
        }
    }

    /// The client closes its end: the connection ends.
    pub fn client_close(&self) {
        self.end();
    }

    /// What the world wrote since the last drain.
    pub fn drain(&self) -> Vec<u8> {
        std::mem::take(&mut self.st.locked().out)
    }

    /// The world is told once, then the connection takes nothing more.
    fn end(&self) {
        {
            let mut st = self.st.locked();
            if st.closed || st.ending {
                return;
            }
            st.ending = true;
        }
        (self.sink)(NetEvent::Closed(self.me()));
        self.st.locked().closed = true;
    }
}

impl Connection for Memory {
    fn ordinal(&self) -> u32 {
        self.ordinal
    }

    fn client_port(&self) -> u16 {
        self.client_port
    }

    fn host_address(&self) -> String {
        self.host.clone()
    }

    fn accepted(&self) -> Instant {
        self.shared.made
    }

    fn bytes_handled(&self) -> u64 {
        self.st.locked().handled
    }

    fn closed(&self) -> bool {
        self.st.locked().closed
    }

    fn write(&self, bytes: Vec<u8>) {
        let length = bytes.len();
        self.write_lent(bytes, length, Box::new(|_| {}));
    }

    fn write_lent(&self, buf: Vec<u8>, length: usize, sent: Box<dyn FnOnce(Vec<u8>) + Send>) {
        let mut overflowed = None;
        if length > 0 {
            let mut st = self.st.locked();
            st.written += length as u64;
            if !st.closed {
                st.out.extend_from_slice(&buf[..length]);
                if st.out.len() as u64 > MAX_QUEUED {
                    overflowed = Some(st.written);
                }
            }
        }
        sent(buf);
        if let Some(written) = overflowed {
            (self.shared.log)(&format!(
                "closing connection {} of {}:{}: {} bytes written, past {} waiting",
                self.ordinal, self.host, self.client_port, written, MAX_QUEUED
            ));
            self.end();
        }
    }

    fn bytes_written(&self) -> u64 {
        self.st.locked().written
    }

    fn closing(&self) -> bool {
        let st = self.st.locked();
        st.closing || st.closed
    }

    fn close(&self) {
        self.close_after_writes();
    }

    /// What was written is the host's already: the connection ends now.
    fn close_after_writes(&self) {
        self.st.locked().closing = true;
        self.end();
    }

    fn joined(&self, joined: bool) {
        self.st.locked().joined = joined;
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
}

impl std::fmt::Display for Memory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "memory connection {} from {}:{}", self.ordinal, self.host, self.client_port)
    }
}
