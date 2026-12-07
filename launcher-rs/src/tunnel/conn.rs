//! A client's connection on a realm's port, as `:net`'s `SocketTransport` carries one: its frames read in order, its
//! bytes written in order through a queue, a client with more than 4 MiB waiting unread let go (U7), a close after the
//! writes or at once. One task a connection reads and writes it.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::Interest;
use tokio::net::TcpStream;
use tokio::sync::Notify;

/// The most a connection may have waiting to be written.
pub const MAX_QUEUED: u64 = 4 << 20;

enum Item {
    Bytes(Vec<u8>),
    Close,
}

/// The connection as the session and the transport share it.
pub struct Conn {
    pub ordinal: u32,
    pub client_port: u16,
    pub host_address: String,
    queue: Mutex<VecDeque<Item>>,
    queued: AtomicU64,
    close_asked: AtomicBool,
    close_now: AtomicBool,
    aborted: AtomicBool,
    wake: Notify,
    player: Mutex<Option<String>>,
    log: crate::botlink::link::Log,
}

impl Conn {
    pub fn new(ordinal: u32, client_port: u16, host_address: String, log: crate::botlink::link::Log) -> Conn {
        Conn {
            ordinal,
            client_port,
            host_address,
            queue: Mutex::new(VecDeque::new()),
            queued: AtomicU64::new(0),
            close_asked: AtomicBool::new(false),
            close_now: AtomicBool::new(false),
            aborted: AtomicBool::new(false),
            wake: Notify::new(),
            player: Mutex::new(None),
            log,
        }
    }

    /// Hands bytes to the writer, in order; past `MAX_QUEUED` waiting the connection goes, with a line saying so.
    pub fn write(&self, bytes: Vec<u8>) {
        if bytes.is_empty() || self.aborted.load(Ordering::SeqCst) {
            return;
        }
        let n = bytes.len() as u64;
        if self.queued.fetch_add(n, Ordering::SeqCst) + n > MAX_QUEUED {
            if !self.aborted.load(Ordering::SeqCst) {
                let player = self.player.lock().expect("conn").clone();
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
            return;
        }
        self.queue.lock().expect("conn").push_back(Item::Bytes(bytes));
        self.wake.notify_one();
    }

    /// Closes once everything written before is out.
    pub fn close_after_writes(&self) {
        self.close_asked.store(true, Ordering::SeqCst);
        self.queue.lock().expect("conn").push_back(Item::Close);
        self.wake.notify_one();
    }

    /// What was written goes as far as the kernel takes it at once, the rest dropped, and the connection ends.
    pub fn close(&self) {
        self.close_now.store(true, Ordering::SeqCst);
        self.close_after_writes();
    }

    /// Closes once everything written before is out, and at once when that has not happened in `within`, whatever the
    /// client has still to read.
    pub fn close_after_writes_within(self: &Arc<Self>, within: std::time::Duration) -> tokio::task::JoinHandle<()> {
        self.close_after_writes();
        let conn = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(within).await;
            conn.close();
        })
    }

    /// The bytes handed over and not yet taken by the kernel, the one being written aside.
    pub fn queued(&self) -> u64 {
        self.queued.load(Ordering::SeqCst)
    }

    /// Whether a close was asked for, or it has ended.
    pub fn closing(&self) -> bool {
        self.close_asked.load(Ordering::SeqCst) || self.aborted.load(Ordering::SeqCst)
    }

    pub fn named(&self, player: &str) {
        *self.player.lock().expect("conn") = Some(player.to_string());
    }

    /// Ends the connection at once.
    pub fn abort(&self) {
        if !self.aborted.swap(true, Ordering::SeqCst) {
            self.wake.notify_one();
        }
    }
}

thread_local! {
    static READ: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0u8; 8192]);
}

/// Reads and writes `stream` until it ends, each read's bytes to `read`; then `closed` once.
pub async fn run(stream: TcpStream, conn: Arc<Conn>, read: impl Fn(&[u8]) -> bool, closed: impl FnOnce()) {
    // What is handed over, in order: the item being written first, `at` of its bytes already taken by the kernel.
    let mut pending: VecDeque<Vec<u8>> = VecDeque::new();
    let mut at = 0usize;
    let mut close_reached = false;
    // Whether the item being written is no longer counted as queued: only the ones behind it count toward the bound.
    let mut head_taken = false;
    let take_head = |pending: &VecDeque<Vec<u8>>, head_taken: &mut bool| {
        if !*head_taken {
            if let Some(h) = pending.front() {
                conn.queued.fetch_sub(h.len() as u64, Ordering::SeqCst);
                *head_taken = true;
            }
        }
    };
    'outer: loop {
        if conn.aborted.load(Ordering::SeqCst) {
            break;
        }
        if !close_reached {
            let mut q = conn.queue.lock().expect("conn");
            while let Some(item) = q.pop_front() {
                match item {
                    Item::Bytes(b) => pending.push_back(b),
                    Item::Close => {
                        close_reached = true;
                        break;
                    }
                }
            }
        }
        take_head(&pending, &mut head_taken);
        // Writes what is handed over as far as the kernel takes it, many items in one call.
        while !pending.is_empty() {
            let mut slices: Vec<std::io::IoSlice> = Vec::with_capacity(std::cmp::min(pending.len(), 64));
            for (i, b) in pending.iter().take(64).enumerate() {
                slices.push(std::io::IoSlice::new(if i == 0 { &b[at..] } else { b }));
            }
            let offered: usize = slices.iter().map(|x| x.len()).sum();
            match stream.try_write_vectored(&slices) {
                Ok(n) => {
                    let mut left = n;
                    while left > 0 {
                        let rest = pending[0].len() - at;
                        if left >= rest {
                            left -= rest;
                            pending.pop_front();
                            at = 0;
                            head_taken = false;
                            take_head(&pending, &mut head_taken);
                        } else {
                            at += left;
                            left = 0;
                        }
                    }
                    if n < offered {
                        // The kernel takes no more now: a close at once ends here, what is left dropped.
                        if conn.close_now.load(Ordering::SeqCst) {
                            break 'outer;
                        }
                        break;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if conn.close_now.load(Ordering::SeqCst) {
                        break 'outer;
                    }
                    break;
                }
                Err(_) => break 'outer,
            }
        }
        if close_reached && pending.is_empty() {
            // Everything handed over before the close is written.
            break;
        }
        let interest = if pending.is_empty() { Interest::READABLE } else { Interest::READABLE | Interest::WRITABLE };
        tokio::select! {
            biased;
            _ = conn.wake.notified() => continue,
            ready = stream.ready(interest) => {
                let Ok(ready) = ready else { break };
                if ready.is_readable() {
                    // Read whenever the peer sends, up to 8 buffers a turn.
                    for _ in 0..8 {
                        let r = READ.with(|buf| {
                            let mut buf = buf.borrow_mut();
                            match stream.try_read(&mut buf) {
                                Ok(0) => Err(()),
                                Ok(n) => Ok(Some((read(&buf[..n]), n == buf.len()))),
                                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
                                Err(_) => Err(()),
                            }
                        });
                        match r {
                            Err(()) => break 'outer,
                            Ok(None) => break,
                            Ok(Some((true, full))) => {
                                if !full {
                                    break;
                                }
                            }
                            Ok(Some((false, _))) => break 'outer,
                        }
                    }
                }
            }
        }
    }
    conn.aborted.store(true, Ordering::SeqCst);
    closed();
    drop(stream);
}
