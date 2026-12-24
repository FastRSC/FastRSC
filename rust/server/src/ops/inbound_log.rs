//! `fastrsc.server.ops.InboundLog`: the world's inbound log: each packet a player sends, as its frame's bytes, with a
//! small header, kept in a ring of a fixed size in memory (for crash reports and quick looks) and, where configured,
//! appended to compressed segment files on disk by a writer thread of its own (`host::inbound_log_writer`). The game
//! thread copies into a preallocated ring; it never waits for the writer: when the writer falls behind, the disk loses
//! packets, which are counted, and the ring keeps them. What a player keeps secret (a password, recovery answers or
//! details, a bank PIN) is withheld at capture, as is the payload of a packet that would not parse. Nothing here
//! replays; [`super::inbound_records`] reads it, parsing only then.
//!
//! A record is its type byte, its body's length as a varint, and the body ([`super::inbound_records`] has the
//! layouts). Game thread, but for [`InboundLog::flush`] and [`InboundLog::close`], which the stop calls once the game
//! thread is done.

pub const TICK: u8 = 1;
pub const PACKET: u8 = 2;
pub const PLAYER: u8 = 3;
pub const LOST: u8 = 4;
pub const SEGMENT: u8 = 5;
pub const SESSION: u8 = 6;

/// The packet's payload is withheld: a secret, or a packet that would not parse.
pub const WITHHELD: i32 = 1;
/// The parser refused the packet.
pub const MALFORMED: i32 = 2;
/// The parser took the packet as nothing to process.
pub const IGNORED: i32 = 4;
/// A duel was open to decline as the packet came, which decides what its opcode means to the custom parser.
pub const DUEL_DECLINABLE: i32 = 8;
/// A map control sent it, a custom client's packet whatever the session's family: a deliberate deviation (design §2,
/// D-map-control).
pub const MAP: i32 = 16;
/// A hosted bot's engine sent it, a typed command read by the hosted decoder.
/// A deliberate deviation (design §2, D-hosted-engine).
pub const HOSTED: i32 = 32;

/// The longest payload a record keeps; a longer one is cut there, its length recorded whole.
pub const MAX_PAYLOAD: usize = 5_000;

/// The disk's writer (`InboundLogWriter`), the host's: it copies each record and writes on a thread of its own.
pub trait InboundWriter: Send + Sync {
    /// A record: its type, its body's length, its head and its payload's kept bytes.
    fn append(&self, kind: u8, body: usize, head: &[u8], payload: &[u8]);

    /// At a tick's end: what has waited long enough is handed to the disk.
    fn tick_end(&self, wall_ms: i64);

    /// Whatever the writer holds goes to disk now, and the file is synced.
    fn flush(&self);

    fn close(&self);

    /// Game thread: whether a new segment wants the players in the world named; asked once.
    fn roster_wanted(&self) -> bool;

    /// The segment being written, for a crash report to point at; none before the first.
    fn segment(&self) -> Option<String>;

    /// The directory the segments are in.
    fn dir(&self) -> String;
}

pub struct InboundLog {
    ring: Vec<u8>,
    start: usize,
    end: usize,
    used: usize,
    last_tick: i64,
    scratch: [u8; 64],
    writer: Option<std::sync::Arc<dyn InboundWriter>>,
    packets: i64,
    ring_bytes_written: i64,
}

impl InboundLog {
    /// A log of a ring of `ring_bytes`, and the disk's writer, or none (InboundLog.java:53-63).
    pub fn new(ring_bytes: usize, writer: Option<std::sync::Arc<dyn InboundWriter>>) -> InboundLog {
        assert!(ring_bytes >= 1024, "an inbound ring of {ring_bytes} bytes");
        InboundLog {
            ring: vec![0; ring_bytes],
            start: 0,
            end: 0,
            used: 0,
            last_tick: i64::MIN,
            scratch: [0; 64],
            writer,
            packets: 0,
            ring_bytes_written: 0,
        }
    }

    pub fn writer(&self) -> Option<&std::sync::Arc<dyn InboundWriter>> {
        self.writer.as_ref()
    }

    /// The ring's size.
    pub fn capacity(&self) -> usize {
        self.ring.len()
    }

    /// How many bytes the ring holds.
    pub fn used(&self) -> usize {
        self.used
    }

    /// Packets taken since boot.
    pub fn packets(&self) -> i64 {
        self.packets
    }

    /// Bytes written to the ring.
    pub fn ring_bytes_written(&self) -> i64 {
        self.ring_bytes_written
    }

    /// A player entered the world at `index`: its character, name and client family, which a reader names its packets
    /// by.
    pub fn player(&mut self, tick: i64, wall_ms: i64, index: i32, database_id: i64, name: &str, family: i32) {
        self.tick(tick, wall_ms);
        let mut s = self.scratch;
        let mut n = put_short(&mut s, 0, index);
        n = put_var_long(&mut s, n, database_id);
        s[n] = family as u8;
        n += 1;
        let name_at = n;
        let mut len = 0;
        for c in name.encode_utf16() {
            if len >= 12 + 20 {
                break;
            }
            s[name_at + 1 + len] = if c < 128 { c as u8 } else { b'?' };
            len += 1;
        }
        s[name_at] = len as u8;
        n = name_at + 1 + len;
        self.append(PLAYER, &s[..n], &[]);
    }

    /// A packet of `opcode` and `payload`, its frame's length `length` as the parser reads it (`Frame.length`), from
    /// the player at `index` with `database_id`, taken at `tick`; `flags` as [`WITHHELD`] and its siblings say.
    #[allow(clippy::too_many_arguments)]
    pub fn packet(
        &mut self,
        tick: i64,
        wall_ms: i64,
        index: i32,
        database_id: i64,
        opcode: i32,
        flags: i32,
        payload: &[u8],
        length: i64,
    ) {
        self.tick(tick, wall_ms);
        let kept = if flags & WITHHELD != 0 { 0 } else { payload.len().min(MAX_PAYLOAD) };
        let mut s = self.scratch;
        let mut n = put_short(&mut s, 0, index);
        n = put_var_long(&mut s, n, database_id);
        s[n] = opcode as u8;
        s[n + 1] = flags as u8;
        n = put_var_long(&mut s, n + 2, length);
        self.append(PACKET, &s[..n], &payload[..kept]);
        self.packets += 1;
    }

    /// A session attached to the player at `index` beside another, or one of its sessions let go of while another
    /// stays (`attached` false): the connection's accept ordinal. A deliberate deviation (design §2, D-attach).
    pub fn session(&mut self, tick: i64, wall_ms: i64, index: i32, database_id: i64, attached: bool, ordinal: i64) {
        self.tick(tick, wall_ms);
        let mut s = self.scratch;
        let mut n = put_short(&mut s, 0, index);
        n = put_var_long(&mut s, n, database_id);
        s[n] = u8::from(attached);
        n = put_var_long(&mut s, n + 1, ordinal);
        self.append(SESSION, &s[..n], &[]);
    }

    /// A tick's mark, once a tick, before its first record.
    fn tick(&mut self, tick: i64, wall_ms: i64) {
        if tick == self.last_tick {
            return;
        }
        self.last_tick = tick;
        let mut s = self.scratch;
        let mut n = put_var_long(&mut s, 0, tick);
        n = put_long(&mut s, n, wall_ms);
        self.append(TICK, &s[..n], &[]);
    }

    /// At a tick's end: the disk's writer is handed what it has waited for long enough.
    pub fn tick_end(&self, wall_ms: i64) {
        if let Some(w) = &self.writer {
            w.tick_end(wall_ms);
        }
    }

    fn append(&mut self, kind: u8, head: &[u8], payload: &[u8]) {
        let body = head.len() + payload.len();
        let n = 1 + var_long_size(body as i64) + body;
        let size = self.ring.len();
        if n <= size {
            while self.used + n > size {
                self.drop_oldest();
            }
            self.ring[self.end] = kind;
            let mut at = self.end + 1;
            let mut v = body as u64;
            while v & !0x7F != 0 {
                self.ring[at % size] = ((v & 0x7F) | 0x80) as u8;
                at += 1;
                v >>= 7;
            }
            self.ring[at % size] = v as u8;
            at += 1;
            self.copy_in(at, head);
            self.copy_in(at + head.len(), payload);
            self.end = (self.end + n) % size;
            self.used += n;
            self.ring_bytes_written += n as i64;
        }
        if let Some(w) = &self.writer {
            w.append(kind, body, head, payload);
        }
    }

    fn drop_oldest(&mut self) {
        let size = self.ring.len();
        let at = self.start + 1;
        let mut body: u64 = 0;
        let mut shift = 0;
        let mut read = 0;
        loop {
            let b = self.ring[(at + read) % size];
            read += 1;
            body |= u64::from(b & 0x7F) << shift;
            if b < 0x80 {
                break;
            }
            shift += 7;
        }
        let n = 1 + read + body as usize;
        self.start = (self.start + n) % size;
        self.used -= n;
    }

    /// The ring's records, oldest first, as one array: what [`super::inbound_records`] reads.
    pub fn ring_bytes(&self) -> Vec<u8> {
        let size = self.ring.len();
        let from = self.start % size;
        let first = self.used.min(size - from);
        let mut out = Vec::with_capacity(self.used);
        out.extend_from_slice(&self.ring[from..from + first]);
        out.extend_from_slice(&self.ring[..self.used - first]);
        out
    }

    /// Whatever the writer holds goes to disk now, and the disk's file is synced: a crash's, or a stop's.
    pub fn flush(&self) {
        if let Some(w) = &self.writer {
            w.flush();
        }
    }

    pub fn close(&self) {
        if let Some(w) = &self.writer {
            w.close();
        }
    }

    fn copy_in(&mut self, at: usize, src: &[u8]) {
        if src.is_empty() {
            return;
        }
        let size = self.ring.len();
        let to = at % size;
        let first = src.len().min(size - to);
        self.ring[to..to + first].copy_from_slice(&src[..first]);
        self.ring[..src.len() - first].copy_from_slice(&src[first..]);
    }
}

pub fn put_short(b: &mut [u8], n: usize, v: i32) -> usize {
    b[n] = (v >> 8) as u8;
    b[n + 1] = v as u8;
    n + 2
}

pub fn put_long(b: &mut [u8], n: usize, v: i64) -> usize {
    b[n..n + 8].copy_from_slice(&v.to_be_bytes());
    n + 8
}

pub fn put_var_long(b: &mut [u8], mut n: usize, v: i64) -> usize {
    let mut v = v as u64;
    while v & !0x7F != 0 {
        b[n] = ((v & 0x7F) | 0x80) as u8;
        n += 1;
        v >>= 7;
    }
    b[n] = v as u8;
    n + 1
}

pub fn var_long_size(v: i64) -> usize {
    let mut v = v as u64;
    let mut n = 1;
    while v & !0x7F != 0 {
        n += 1;
        v >>= 7;
    }
    n
}
