//! The hosted engine's link to a world process (docs/hosted-engine.md §2): what each side tells the other, as values,
//! and the bytes they take on a stream. A world process and its engine in one process hand each other the values; over
//! a socket each value is a frame, `u32 length` (the type and the body), `u8 type`, then the body, big-endian, a `str` a
//! u16 length and its UTF-8.
//!
//! What a seat is written (its records) and what it sends (a command's fields) stay bytes inside the values: they are
//! the seat's own protocol, which the world reads and logs as a connection's, whatever carries them. So is the WORLD
//! section, made once a tick and shared by every link it goes to.

#![forbid(unsafe_code)]

pub mod hold;

pub use hold::{Hold, IDLE_MOST_MS, banned, engine_fault, hold, idle_logouts, idle_wait_ms};
use std::fmt;
use std::sync::Arc;

pub mod hosted_family;
pub mod overheads;
pub mod view;
pub mod waits;
pub mod wire;

pub const PROTOCOL: u16 = 11;
/// The longest frame either side takes.
pub const MAX_FRAME: usize = 16 << 20;

/// Engine to server: the frames.
pub const HELLO: u8 = 1;
pub const COMMANDS: u8 = 2;
pub const MEMORY_ANSWER: u8 = 3;

/// A MEMORY answer's outcomes.
pub const MEMORY_DONE: u8 = 1;
pub const MEMORY_REFUSED: u8 = 3;
pub const MEMORY_NOT_HELD: u8 = 4;
pub const MEMORY_UNREADABLE: u8 = 5;
/// A MEMORY answer's part: the user's memory as the engine holds it, the edit made there. `PART_BASE` and `PART_LOG`
/// are a store's new base and its log's next part.
pub const MEMORY_LIVE: u8 = 2;

/// COMMANDS' entries.
pub const OPEN: u8 = 1;
pub const CLOSE: u8 = 2;
pub const COMMAND: u8 = 3;
pub const SNAPSHOT: u8 = 4;
pub const CHECK_VIEWS: u8 = 5;
pub const INTEREST: u8 = 6;
pub const DETACH: u8 = 7;
pub const MEMORY: u8 = 8;
pub const STATUS: u8 = 9;
pub const CPU: u8 = 10;
pub const VARS: u8 = 11;
pub const HEARD: u8 = 12;
pub const NOTES: u8 = 13;
/// NOTES's flags: its status follows; its log is the whole ring.
pub const NOTES_STATUS: u8 = 1;
pub const NOTES_WHOLE: u8 = 2;

/// STATUS's states.
pub const STATE_RUNNING: u8 = 1;
pub const STATE_FAULTED: u8 = 2;
pub const STATE_STOPPED: u8 = 3;
/// STATUS's ends.
pub const END_NONE: u8 = 0;
pub const END_REFUSED: u8 = 1;
pub const END_CLOSED: u8 = 2;
pub const END_DETACHED: u8 = 3;
/// CPU's turns.
pub const TURN_RAN: u8 = 1;
pub const TURN_SAT_OUT: u8 = 2;
pub const TURN_LATE: u8 = 3;

/// A store of kept memory, and its parts (§10).
pub const STORE_BOT: u8 = 0;
pub const STORE_WORLD: u8 = 1;
pub const STORE_USER: u8 = 2;
pub const STORE_END: u8 = 3;
pub const PART_BASE: u8 = 0;
pub const PART_LOG: u8 = 1;
/// The most of a part one MEMORY entry or record carries.
pub const MEMORY_CHUNK: usize = 60_000;

/// Server to engine: the frames.
pub const WELCOME: u8 = 1;
pub const TICK: u8 = 2;
pub const ERROR: u8 = 3;
pub const BOTS: u8 = 4;
pub const JOINED: u8 = 5;
pub const LEFT: u8 = 6;
pub const MEMORY_ASK: u8 = 7;

/// A MEMORY ask's ops.
pub const MEMORY_SHOW: u8 = 1;
pub const MEMORY_EDIT: u8 = 2;

/// BOTS' entries.
pub const RUN: u8 = 1;
pub const STOP: u8 = 2;
pub const PROGRAM: u8 = 3;
pub const FORGET: u8 = 4;
/// About the most of the entries one BOTS frame carries: more go in another.
pub const BOTS_FRAME: usize = 4 << 20;

/// A TICK's seat flags.
pub const IN_WORLD: u8 = 1;
pub const WALKING: u8 = 2;
/// A TICK's controls.
pub const OPENED: u8 = 1;
pub const REFUSED: u8 = 2;
pub const CLOSED: u8 = 3;
pub const WATCH: u8 = 4;
/// WATCH's code's bits: the bot's page watches it; its owner's list does.
pub const WATCH_PAGE: u8 = 1;
pub const WATCH_LIST: u8 = 2;
pub const ASK_VARS: u8 = 5;

/// A WORLD section's kind where a tick has none.
pub const SECTION_NONE: u8 = 0;

/// A frame or a body that breaks the protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed(pub String);

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Malformed {}

/// A tick's WORLD section, its kind byte first: the world's own bytes (`feed/EngineWire`), made once a tick and
/// shared by every link it goes to.
pub type Section = Arc<[u8]>;

/// A seat as a tick left it: its player (the flags `IN_WORLD`, `WALKING`; its index and tile) and what the world wrote
/// to it since the tick before (its records, `HostedGenerator`'s).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatTick {
    pub seat: u32,
    pub flags: u8,
    pub index: u16,
    pub x: u16,
    pub y: u16,
    pub records: Vec<u8>,
}

impl SeatTick {
    pub fn in_world(&self) -> bool {
        self.flags & IN_WORLD != 0
    }

    pub fn walking(&self) -> bool {
        self.flags & WALKING != 0
    }
}

/// A login's answer, a close, or the watch of a seat (OPENED, REFUSED, CLOSED, WATCH, ASK_VARS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub kind: u8,
    pub seat: u32,
    pub code: u8,
}

/// A world's tick as it ended: its seats, then the logins' answers and the closes, then its WORLD section, none in a
/// tick with none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    pub world: u16,
    pub tick: u32,
    pub seats: Vec<SeatTick>,
    pub controls: Vec<Control>,
    pub section: Option<Section>,
}

/// A bot a world wants run, or no more, by the world's number for it; or a program its bots run, by its IR's SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// `mine`: the hashes of the names of its user's characters, ascending.
    Run {
        bot: u64,
        user: String,
        character: String,
        token: String,
        program: [u8; 32],
        mine: Vec<u64>,
    },
    Stop {
        bot: u64,
    },
    Program {
        sha256: [u8; 32],
        ir: Arc<str>,
    },
    Forget {
        sha256: [u8; 32],
    },
}

impl Wanted {
    /// The bytes of its entry in a BOTS frame.
    pub fn size(&self) -> usize {
        1 + match self {
            Wanted::Run { user, character, token, mine, .. } => {
                8 + 2 + user.len() + 2 + character.len() + 2 + token.len() + 32 + 2 + 8 * mine.len()
            }
            Wanted::Stop { .. } => 8,
            Wanted::Program { ir, .. } => 32 + 4 + ir.len(),
            Wanted::Forget { .. } => 32,
        }
    }
}

/// A store shown or edited (§10.1). With a seat, the store its fleet holds; with seat 0, as the world holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryAsk {
    pub ask: u32,
    pub op: u8,
    pub store: u8,
    pub world: u16,
    pub seat: u32,
    pub user: String,
    pub character: String,
    pub base: Vec<u8>,
    pub log: Vec<u8>,
    pub edits: Vec<u8>,
}

/// What the server tells the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromServer {
    /// The worlds the link serves, each its number, its tick's milliseconds and its join.
    Welcome {
        protocol: u16,
        worlds: Vec<(u16, u32, u32)>,
    },
    Tick(Box<Tick>),
    /// The link broke the protocol, why; the server closes it.
    Error(String),
    Bots {
        world: u16,
        bots: Vec<Wanted>,
    },
    Joined {
        world: u16,
        tick_ms: u32,
        join: u32,
    },
    Left {
        world: u16,
    },
    Memory(Box<MemoryAsk>),
}

/// A COMMANDS entry, for its seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// `address` the user's own, empty for none.
    Open {
        username: String,
        token: String,
        address: String,
        interests: u16,
    },
    Close,
    /// A command: its kind and its fields, as `HostedDecoder` reads them.
    Command {
        command: u8,
        body: Vec<u8>,
    },
    Snapshot,
    CheckViews,
    Interest(u16),
    Detach,
    /// Part `part` of store `store` as the engine changed it, in chunks, `last` its last; `kept` what the store takes
    /// against its cap once the part stands (`bot_lang`'s `MemStore::kept`, `Kv::bytes`), in each chunk.
    Memory {
        store: u8,
        part: u8,
        last: bool,
        kept: u64,
        bytes: Vec<u8>,
    },
    Status {
        bot: u64,
        state: u8,
        end: u8,
        code: u8,
        why: String,
        /// Its last status (bot_lang's notes), empty for none.
        notes: Vec<u8>,
    },
    Cpu {
        turn: u8,
        taken: u32,
        bucket: u32,
    },
    Vars(String),
    /// Each line's sender and text.
    Heard(Vec<(String, String)>),
    /// A watched bot's notes as they changed: its status, if sent; whether the log is its whole ring; the log's entries,
    /// oldest first.
    Notes {
        status: Option<Vec<u8>>,
        whole: bool,
        log: Vec<Vec<u8>>,
    },
}

impl Entry {
    pub fn kind(&self) -> u8 {
        match self {
            Entry::Open { .. } => OPEN,
            Entry::Close => CLOSE,
            Entry::Command { .. } => COMMAND,
            Entry::Snapshot => SNAPSHOT,
            Entry::CheckViews => CHECK_VIEWS,
            Entry::Interest(_) => INTEREST,
            Entry::Detach => DETACH,
            Entry::Memory { .. } => MEMORY,
            Entry::Status { .. } => STATUS,
            Entry::Cpu { .. } => CPU,
            Entry::Vars(_) => VARS,
            Entry::Heard(_) => HEARD,
            Entry::Notes { .. } => NOTES,
        }
    }

    /// The bytes of its body.
    pub fn body_size(&self) -> usize {
        match self {
            Entry::Open { username, token, address, .. } => 6 + username.len() + token.len() + address.len() + 2,
            Entry::Close | Entry::Snapshot | Entry::CheckViews | Entry::Detach => 0,
            Entry::Command { body, .. } => 1 + body.len(),
            Entry::Interest(_) => 2,
            Entry::Memory { bytes, .. } => 11 + bytes.len(),
            Entry::Status { why, notes, .. } => 11 + 2 + why.len() + 2 + notes.len(),
            Entry::Cpu { .. } => 9,
            Entry::Vars(json) => 2 + json.len(),
            Entry::Heard(lines) => 1 + lines.iter().map(|(f, t)| 4 + f.len() + t.len()).sum::<usize>(),
            Entry::Notes { status, log, .. } => {
                1 + status.as_ref().map_or(0, |s| 2 + s.len()) + 1 + log.iter().map(|e| 2 + e.len()).sum::<usize>()
            }
        }
    }

    /// Its body's bytes onto `o`.
    pub fn write_body(&self, o: &mut Out) {
        match self {
            Entry::Open { username, token, address, interests } => {
                o.str(username).str(token).str(address).u16(*interests);
            }
            Entry::Close | Entry::Snapshot | Entry::CheckViews | Entry::Detach => {}
            Entry::Command { command, body } => {
                o.u8(*command).bytes(body);
            }
            Entry::Interest(i) => {
                o.u16(*i);
            }
            Entry::Memory { store, part, last, kept, bytes } => {
                o.u8(*store).u8(*part).u8(u8::from(*last)).u64(*kept).bytes(bytes);
            }
            Entry::Status { bot, state, end, code, why, notes } => {
                o.u64(*bot).u8(*state).u8(*end).u8(*code).str(why).u16(notes.len() as u16).bytes(notes);
            }
            Entry::Cpu { turn, taken, bucket } => {
                o.u8(*turn).u32(*taken).u32(*bucket);
            }
            Entry::Vars(json) => {
                o.str(json);
            }
            Entry::Heard(lines) => {
                o.u8(lines.len() as u8);
                for (from, text) in lines {
                    o.str(from).str(text);
                }
            }
            Entry::Notes { status, whole, log } => {
                o.u8(if status.is_some() { NOTES_STATUS } else { 0 } | if *whole { NOTES_WHOLE } else { 0 });
                if let Some(s) = status {
                    o.u16(s.len() as u16).bytes(s);
                }
                o.u8(log.len() as u8);
                for e in log {
                    o.u16(e.len() as u16).bytes(e);
                }
            }
        }
    }

    /// The entry of `kind` whose body is `body`, as the server reads it: a string's bytes decoded as Java's `new
    /// String(bytes, UTF_8)` does, and nothing past the fields.
    pub fn read(kind: u8, body: &[u8]) -> Result<Entry, Malformed> {
        let mut b = In::new(body);
        let e = match kind {
            OPEN => {
                let username = b.str()?;
                let token = b.str()?;
                let address = b.str()?;
                Entry::Open { username, token, address, interests: b.u16()? }
            }
            CLOSE => Entry::Close,
            DETACH => Entry::Detach,
            COMMAND => {
                let command = b.u8()?;
                let n = b.left();
                return Ok(Entry::Command { command, body: b.bytes(n)?.to_vec() });
            }
            MEMORY => {
                let store = b.u8()?;
                let part = b.u8()?;
                let last = b.u8()? != 0;
                let kept = b.u64()?;
                let n = b.left();
                return Ok(Entry::Memory { store, part, last, kept, bytes: b.bytes(n)?.to_vec() });
            }
            SNAPSHOT => Entry::Snapshot,
            CHECK_VIEWS => Entry::CheckViews,
            INTEREST => Entry::Interest(b.u16()?),
            STATUS => {
                let bot = b.u64()?;
                let state = b.u8()?;
                let end = b.u8()?;
                let code = b.u8()?;
                let why = b.str()?;
                let n = usize::from(b.u16()?);
                Entry::Status { bot, state, end, code, why, notes: b.bytes(n)?.to_vec() }
            }
            CPU => {
                let turn = b.u8()?;
                let taken = b.u32()?;
                Entry::Cpu { turn, taken, bucket: b.u32()? }
            }
            VARS => Entry::Vars(b.str()?),
            HEARD => {
                let n = b.u8()?;
                let mut lines = Vec::with_capacity(usize::from(n));
                for _ in 0..n {
                    let from = b.str()?;
                    lines.push((from, b.str()?));
                }
                Entry::Heard(lines)
            }
            NOTES => {
                let flags = b.u8()?;
                let status = if flags & NOTES_STATUS != 0 {
                    let n = usize::from(b.u16()?);
                    Some(b.bytes(n)?.to_vec())
                } else {
                    None
                };
                let n = b.u8()?;
                let mut log = Vec::with_capacity(usize::from(n));
                for _ in 0..n {
                    let len = usize::from(b.u16()?);
                    log.push(b.bytes(len)?.to_vec());
                }
                Entry::Notes { status, whole: flags & NOTES_WHOLE != 0, log }
            }
            _ => return Err(Malformed(format!("no entry of kind {kind}"))),
        };
        b.done()?;
        Ok(e)
    }
}

/// The answer to a MEMORY ask: the outcome, the store's version, what it takes and its cap, why it was refused, its
/// tree as JSON, and the bytes of `part` (`PART_BASE`, `PART_LOG`, `MEMORY_LIVE`) for what the world holds of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryAnswer {
    pub ask: u32,
    pub outcome: u8,
    pub version: u64,
    pub kept: u32,
    pub cap: u32,
    pub why: String,
    pub tree: Vec<u8>,
    pub part: u8,
    pub bytes: Vec<u8>,
}

/// What the engine tells the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToServer {
    Hello(u16),
    /// Entries for the seats of one join of one world (its number and join as the WELCOME or its JOINED gave them),
    /// in order.
    Commands {
        world: u16,
        join: u32,
        entries: Vec<(u32, Entry)>,
    },
    MemoryAnswer(Box<MemoryAnswer>),
}

/// Fields read off a body in order; a read past its end is [`Malformed`].
pub struct In<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> In<'a> {
    pub fn new(b: &'a [u8]) -> In<'a> {
        In { b, at: 0 }
    }

    fn need(&self, n: usize) -> Result<(), Malformed> {
        if self.b.len() - self.at < n {
            return Err(Malformed(format!("a body of {} B read past its end at {}", self.b.len(), self.at)));
        }
        Ok(())
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], Malformed> {
        self.need(n)?;
        self.at += n;
        Ok(&self.b[self.at - n..self.at])
    }

    pub fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.bytes(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, Malformed> {
        Ok(u16::from_be_bytes(self.bytes(2)?.try_into().expect("two bytes")))
    }

    pub fn u32(&mut self) -> Result<u32, Malformed> {
        Ok(u32::from_be_bytes(self.bytes(4)?.try_into().expect("four bytes")))
    }

    pub fn u64(&mut self) -> Result<u64, Malformed> {
        Ok(u64::from_be_bytes(self.bytes(8)?.try_into().expect("eight bytes")))
    }

    /// A string, its bytes decoded as Java's `new String(bytes, UTF_8)` does for every string the engine writes: each
    /// malformed sequence a U+FFFD. Java reads a surrogate's three bytes as one U+FFFD where this reads three, which
    /// no engine's string holds: the engine writes Rust strings, valid UTF-8, and its message values are those strings.
    pub fn str(&mut self) -> Result<String, Malformed> {
        let n = usize::from(self.u16()?);
        Ok(String::from_utf8_lossy(self.bytes(n)?).into_owned())
    }

    pub fn left(&self) -> usize {
        self.b.len() - self.at
    }

    /// Nothing past the fields read.
    pub fn done(&self) -> Result<(), Malformed> {
        if self.left() != 0 {
            return Err(Malformed(format!("{} B past a body's fields", self.left())));
        }
        Ok(())
    }
}

/// Fields written in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn with_capacity(n: usize) -> Out {
        Out(Vec::with_capacity(n))
    }

    pub fn u8(&mut self, v: u8) -> &mut Out {
        self.0.push(v);
        self
    }

    pub fn u16(&mut self, v: u16) -> &mut Out {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn u32(&mut self, v: u32) -> &mut Out {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn u64(&mut self, v: u64) -> &mut Out {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn bytes(&mut self, b: &[u8]) -> &mut Out {
        self.0.extend_from_slice(b);
        self
    }

    /// A string of at most 65,535 bytes.
    pub fn str(&mut self, s: &str) -> &mut Out {
        assert!(s.len() <= usize::from(u16::MAX), "a string of {} bytes", s.len());
        self.u16(s.len() as u16).bytes(s.as_bytes())
    }
}

/// Starts a frame of `kind` whose body takes `body` bytes on `o`; its length is the body's and the type's.
fn head(o: &mut Out, kind: u8, body: usize) -> &mut Out {
    o.0.reserve(5 + body);
    o.u32(body as u32 + 1).u8(kind)
}

impl Tick {
    /// The bytes of its TICK frame's body.
    pub fn body_size(&self) -> usize {
        let seats: usize = self.seats.iter().map(|s| 15 + s.records.len()).sum();
        8 + seats + 2 + 6 * self.controls.len() + self.section.as_ref().map_or(1, |s| s.len())
    }
}

impl FromServer {
    /// The bytes of its frame.
    pub fn size(&self) -> usize {
        5 + match self {
            FromServer::Welcome { worlds, .. } => 4 + 10 * worlds.len(),
            FromServer::Tick(t) => t.body_size(),
            FromServer::Error(why) => 2 + why.len(),
            FromServer::Bots { bots, .. } => 4 + bots.iter().map(Wanted::size).sum::<usize>(),
            FromServer::Joined { .. } => 10,
            FromServer::Left { .. } => 2,
            FromServer::Memory(a) => {
                4 + 1
                    + 1
                    + 2
                    + 4
                    + 4
                    + a.user.len()
                    + a.character.len()
                    + 12
                    + a.base.len()
                    + a.log.len()
                    + a.edits.len()
            }
        }
    }

    /// Its frame's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        self.encode_into(&mut b);
        b
    }

    /// Its frame's bytes, after those of `out`.
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        let n = self.size() - 5;
        let start = out.len();
        let mut o = Out(std::mem::take(out));
        match self {
            FromServer::Welcome { protocol, worlds } => {
                head(&mut o, WELCOME, n);
                o.u16(*protocol).u16(worlds.len() as u16);
                for &(w, ms, join) in worlds {
                    o.u16(w).u32(ms).u32(join);
                }
            }
            FromServer::Tick(t) => {
                head(&mut o, TICK, n);
                assert!(t.seats.len() <= 0xFFFF, "{} seats in one frame", t.seats.len());
                o.u16(t.world).u32(t.tick).u16(t.seats.len() as u16);
                for s in &t.seats {
                    o.u32(s.seat).u8(s.flags).u16(s.index).u16(s.x).u16(s.y).u32(s.records.len() as u32);
                    o.bytes(&s.records);
                }
                o.u16(t.controls.len() as u16);
                for c in &t.controls {
                    o.u8(c.kind).u32(c.seat).u8(c.code);
                }
                match &t.section {
                    Some(s) => o.bytes(s),
                    None => o.u8(SECTION_NONE),
                };
            }
            FromServer::Error(why) => {
                head(&mut o, ERROR, n);
                o.str(why);
            }
            FromServer::Bots { world, bots } => {
                head(&mut o, BOTS, n);
                o.u16(*world).u16(bots.len() as u16);
                for b in bots {
                    match b {
                        Wanted::Run { bot, user, character, token, program, mine } => {
                            o.u8(RUN).u64(*bot).str(user).str(character).str(token).bytes(program);
                            o.u16(mine.len() as u16);
                            for &h in mine {
                                o.u64(h);
                            }
                        }
                        Wanted::Stop { bot } => {
                            o.u8(STOP).u64(*bot);
                        }
                        Wanted::Program { sha256, ir } => {
                            o.u8(PROGRAM).bytes(sha256).u32(ir.len() as u32).bytes(ir.as_bytes());
                        }
                        Wanted::Forget { sha256 } => {
                            o.u8(FORGET).bytes(sha256);
                        }
                    }
                }
            }
            FromServer::Joined { world, tick_ms, join } => {
                head(&mut o, JOINED, n);
                o.u16(*world).u32(*tick_ms).u32(*join);
            }
            FromServer::Left { world } => {
                head(&mut o, LEFT, n);
                o.u16(*world);
            }
            FromServer::Memory(a) => {
                head(&mut o, MEMORY_ASK, n);
                o.u32(a.ask).u8(a.op).u8(a.store).u16(a.world).u32(a.seat).str(&a.user).str(&a.character);
                o.u32(a.base.len() as u32).bytes(&a.base);
                o.u32(a.log.len() as u32).bytes(&a.log);
                o.u32(a.edits.len() as u32).bytes(&a.edits);
            }
        };
        debug_assert_eq!(o.0.len() - start, n + 5, "a frame's size as made");
        *out = o.0;
    }

    /// The server's frame of `kind` with `body`, as the engine reads it.
    pub fn decode(kind: u8, body: &[u8]) -> Result<FromServer, Malformed> {
        let mut i = In::new(body);
        let f = match kind {
            WELCOME => {
                let protocol = i.u16()?;
                let n = i.u16()?;
                let mut worlds = Vec::with_capacity(usize::from(n));
                for _ in 0..n {
                    worlds.push((i.u16()?, i.u32()?, i.u32()?));
                }
                FromServer::Welcome { protocol, worlds }
            }
            TICK => {
                let world = i.u16()?;
                let tick = i.u32()?;
                let n = i.u16()?;
                let mut seats = Vec::with_capacity(usize::from(n));
                for _ in 0..n {
                    let (seat, flags, index, x, y) = (i.u32()?, i.u8()?, i.u16()?, i.u16()?, i.u16()?);
                    let len = i.u32()? as usize;
                    seats.push(SeatTick { seat, flags, index, x, y, records: i.bytes(len)?.to_vec() });
                }
                let n = i.u16()?;
                let mut controls = Vec::with_capacity(usize::from(n));
                for _ in 0..n {
                    controls.push(Control { kind: i.u8()?, seat: i.u32()?, code: i.u8()? });
                }
                let rest = i.bytes(i.left())?;
                let section = match rest {
                    [] => return Err(Malformed("a TICK without its WORLD section".into())),
                    [SECTION_NONE] => None,
                    s => Some(Section::from(s)),
                };
                FromServer::Tick(Box::new(Tick { world, tick, seats, controls, section }))
            }
            ERROR => FromServer::Error(i.str()?),
            BOTS => {
                let world = i.u16()?;
                let n = i.u16()?;
                let mut bots = Vec::with_capacity(usize::from(n));
                for _ in 0..n {
                    bots.push(match i.u8()? {
                        RUN => {
                            let (bot, user, character, token) = (i.u64()?, i.str()?, i.str()?, i.str()?);
                            let program = i.bytes(32)?.try_into().expect("32 bytes");
                            let n = i.u16()?;
                            let mine = (0..n).map(|_| i.u64()).collect::<Result<_, _>>()?;
                            Wanted::Run { bot, user, character, token, program, mine }
                        }
                        STOP => Wanted::Stop { bot: i.u64()? },
                        PROGRAM => {
                            let sha256 = i.bytes(32)?.try_into().expect("32 bytes");
                            let len = i.u32()? as usize;
                            let ir = std::str::from_utf8(i.bytes(len)?)
                                .map_err(|_| Malformed("a program's IR, not UTF-8".into()))?;
                            Wanted::Program { sha256, ir: Arc::from(ir) }
                        }
                        FORGET => Wanted::Forget { sha256: i.bytes(32)?.try_into().expect("32 bytes") },
                        k => return Err(Malformed(format!("a BOTS entry of kind {k}"))),
                    });
                }
                FromServer::Bots { world, bots }
            }
            JOINED => FromServer::Joined { world: i.u16()?, tick_ms: i.u32()?, join: i.u32()? },
            LEFT => FromServer::Left { world: i.u16()? },
            MEMORY_ASK => {
                let (ask, op, store, world, seat) = (i.u32()?, i.u8()?, i.u8()?, i.u16()?, i.u32()?);
                let (user, character) = (i.str()?, i.str()?);
                let mut part = || -> Result<Vec<u8>, Malformed> {
                    let n = i.u32()? as usize;
                    Ok(i.bytes(n)?.to_vec())
                };
                let (base, log, edits) = (part()?, part()?, part()?);
                if op != MEMORY_SHOW && op != MEMORY_EDIT {
                    return Err(Malformed(format!("a MEMORY ask's op {op}")));
                }
                if store > STORE_USER {
                    return Err(Malformed(format!("a MEMORY ask's store {store}")));
                }
                FromServer::Memory(Box::new(MemoryAsk {
                    ask,
                    op,
                    store,
                    world,
                    seat,
                    user,
                    character,
                    base,
                    log,
                    edits,
                }))
            }
            k => return Err(Malformed(format!("a frame of type {k}"))),
        };
        if i.left() != 0 {
            return Err(Malformed(format!("{} bytes past the frame", i.left())));
        }
        Ok(f)
    }
}

/// A COMMANDS frame's head after its type: the world, the join, the count.
pub const COMMANDS_HEAD: usize = 2 + 4 + 4;

impl ToServer {
    /// The bytes of its frame.
    pub fn size(&self) -> usize {
        5 + match self {
            ToServer::Hello(_) => 2,
            ToServer::Commands { entries, .. } => {
                COMMANDS_HEAD + entries.iter().map(|(_, e)| 7 + e.body_size()).sum::<usize>()
            }
            ToServer::MemoryAnswer(a) => 4 + 1 + 8 + 4 + 4 + 2 + a.why.len() + 4 + a.tree.len() + 1 + 4 + a.bytes.len(),
        }
    }

    /// Its frame's bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        self.encode_into(&mut b);
        b
    }

    /// Its frame's bytes, after those of `out`.
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        let n = self.size() - 5;
        let start = out.len();
        let mut o = Out(std::mem::take(out));
        match self {
            ToServer::Hello(p) => {
                head(&mut o, HELLO, n);
                o.u16(*p);
            }
            ToServer::Commands { world, join, entries } => {
                head(&mut o, COMMANDS, n);
                o.u16(*world).u32(*join).u32(entries.len() as u32);
                for (seat, e) in entries {
                    let size = e.body_size();
                    assert!(size <= usize::from(u16::MAX), "an entry of {size} bytes");
                    o.u8(e.kind()).u32(*seat).u16(size as u16);
                    e.write_body(&mut o);
                }
            }
            ToServer::MemoryAnswer(a) => {
                head(&mut o, MEMORY_ANSWER, n);
                o.u32(a.ask).u8(a.outcome).u64(a.version).u32(a.kept).u32(a.cap).str(&a.why);
                o.u32(a.tree.len() as u32).bytes(&a.tree);
                o.u8(a.part).u32(a.bytes.len() as u32).bytes(&a.bytes);
            }
        };
        debug_assert_eq!(o.0.len() - start, n + 5, "a frame's size as made");
        *out = o.0;
    }

    /// The engine's frame of `kind` with `body`, as the server reads it, its COMMANDS' entries all read: a host that
    /// acts on each as it reads it reads them with [`Commands`].
    pub fn decode(kind: u8, body: &[u8]) -> Result<ToServer, Malformed> {
        let mut i = In::new(body);
        let f = match kind {
            HELLO => ToServer::Hello(i.u16()?),
            COMMANDS => {
                let mut c = Commands::read(body)?;
                let (world, join) = (c.world, c.join);
                let mut entries = Vec::new();
                while let Some(e) = c.next_entry()? {
                    entries.push(e);
                }
                c.done()?;
                return Ok(ToServer::Commands { world, join, entries });
            }
            MEMORY_ANSWER => ToServer::MemoryAnswer(Box::new(memory_answer(&mut i)?)),
            k => return Err(Malformed(format!("no frame of type {k}"))),
        };
        i.done()?;
        Ok(f)
    }
}

/// A MEMORY answer's body read; [`Malformed`] for one whose fields do not fit it.
pub fn memory_answer(r: &mut In<'_>) -> Result<MemoryAnswer, Malformed> {
    fn size(r: &mut In<'_>) -> Result<usize, Malformed> {
        let n = r.u32()? as usize;
        if n > r.left() {
            return Err(Malformed(format!("a MEMORY answer's part of {n} B, {} left", r.left())));
        }
        Ok(n)
    }
    let ask = r.u32()?;
    let outcome = r.u8()?;
    let version = r.u64()?;
    let kept = r.u32()?;
    let cap = r.u32()?;
    let why = r.str()?;
    let n = size(r)?;
    let tree = r.bytes(n)?.to_vec();
    let part = r.u8()?;
    let n = size(r)?;
    let bytes = r.bytes(n)?.to_vec();
    if r.left() != 0 {
        return Err(Malformed(format!("{} B past a MEMORY answer's fields", r.left())));
    }
    Ok(MemoryAnswer { ask, outcome, version, kept, cap, why, tree, part, bytes })
}

/// An entry's kind, seat and body, unread.
pub type Body<'a> = (u8, u32, &'a [u8]);

/// A COMMANDS frame's body read entry by entry, so a host acts on each as it reads it.
pub struct Commands<'a> {
    pub world: u16,
    pub join: u32,
    pub count: u32,
    i: In<'a>,
}

impl<'a> Commands<'a> {
    /// The body's head: its world and join; the entries' count is read by [`Commands::count_read`].
    pub fn head(body: &'a [u8]) -> Result<(u16, u32, In<'a>), Malformed> {
        let mut i = In::new(body);
        let world = i.u16()?;
        let join = i.u32()?;
        Ok((world, join, i))
    }

    /// The entries' count after the head.
    pub fn count_read(world: u16, join: u32, mut i: In<'a>) -> Result<Commands<'a>, Malformed> {
        let count = i.u32()?;
        Ok(Commands { world, join, count, i })
    }

    pub fn read(body: &'a [u8]) -> Result<Commands<'a>, Malformed> {
        let (world, join, i) = Commands::head(body)?;
        Commands::count_read(world, join, i)
    }

    /// The next entry, its seat and the entry; none past the count.
    pub fn next_entry(&mut self) -> Result<Option<(u32, Entry)>, Malformed> {
        match self.next_body()? {
            Some((kind, seat, body)) => Ok(Some((seat, Entry::read(kind, body)?))),
            None => Ok(None),
        }
    }

    /// The next entry's kind, seat and body, unread; none past the count.
    pub fn next_body(&mut self) -> Result<Option<Body<'a>>, Malformed> {
        if self.count == 0 {
            return Ok(None);
        }
        self.count -= 1;
        let kind = self.i.u8()?;
        let seat = self.i.u32()?;
        let n = usize::from(self.i.u16()?);
        Ok(Some((kind, seat, self.i.bytes(n)?)))
    }

    /// Nothing past the entries.
    pub fn done(&self) -> Result<(), Malformed> {
        self.i.done()
    }
}

#[cfg(test)]
mod tests;
