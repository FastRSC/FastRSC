//! The hosted engine's link (docs/hosted-engine.md §2): its messages as values ([`fastrsc_engine_link`], which both
//! sides share), each a frame on a byte stream, a u32 length counting its type and body, a u8 type, the body;
//! big-endian, a string a u16 length and its UTF-8 bytes. Nothing here knows what carries them: a Unix socket in a
//! deployment, the values themselves where the engine runs in the server's process, memory in a host that drives the
//! world. A deliberate deviation (design §2, D-hosted-engine).
//!
//! The engine sends [`HELLO`] once, then [`COMMANDS`]: a world's entries, each a kind, a seat the engine numbers and a
//! u16-sized body ([`OPEN`], [`CLOSE`], [`COMMAND`], [`DETACH`], [`MEMORY`]). The server answers [`WELCOME`], then
//! sends each world's [`TICK`] as the tick ends, and [`ERROR`] before it closes a link that broke the protocol.

use crate::persist::login_history::End;
pub use fastrsc_engine_link::{self as el, FromServer, Malformed, ToServer};

/// The protocol this server speaks.
pub const PROTOCOL: i32 = el::PROTOCOL as i32;
/// The longest frame, type and body.
pub const MAX_FRAME: i64 = 16 << 20;

/// Engine to server: `u16 protocol`.
pub const HELLO: i32 = el::HELLO as i32;
/// Engine to server: `u16 world, u32 join, u32 count`, then each entry `u8 kind, u32 seat, u16 length, body`: the
/// join the world's WELCOME entry or its JOINED gave. A frame of an earlier join, on its way when the world left the
/// link, is let go.
pub const COMMANDS: i32 = el::COMMANDS as i32;
/// Engine to server: `u32 ask, u8 outcome, u64 version, u32 kept, u32 cap, str why, u32 length` and the tree's JSON,
/// `u8 part, u32 length` and the bytes: the answer to MEMORY ask `ask` (docs/hosted-engine.md §10.1), its outcome
/// [`MEMORY_DONE`], [`MEMORY_REFUSED`], [`MEMORY_NOT_HELD`] or [`MEMORY_UNREADABLE`]; the bytes what an edit asked of
/// with no seat makes of what the JVM holds of the store, by `part`: [`PART_BASE`] its new base, [`PART_LOG`] its
/// log's next part, [`MEMORY_LIVE`] the user's memory as the engine holds it.
pub const MEMORY_ANSWER: i32 = el::MEMORY_ANSWER as i32;

/// A MEMORY answer's outcomes.
pub const MEMORY_DONE: i32 = el::MEMORY_DONE as i32;
pub const MEMORY_REFUSED: i32 = el::MEMORY_REFUSED as i32;
pub const MEMORY_NOT_HELD: i32 = el::MEMORY_NOT_HELD as i32;
pub const MEMORY_UNREADABLE: i32 = el::MEMORY_UNREADABLE as i32;
/// A MEMORY answer's part: the user's memory where the engine holds it, the edit made there, a u64 version and its
/// bytes; written where what the JVM holds is of an earlier version.
pub const MEMORY_LIVE: i32 = el::MEMORY_LIVE as i32;

/// An entry: log the seat in, `str username, str token, str address, u16 interests`, the address the user's own, the
/// interests what its bot cares about ([`INTEREST`]).
pub const OPEN: i32 = el::OPEN as i32;
/// An entry: the seat's connection closes, as a client's socket does; no body.
pub const CLOSE: i32 = el::CLOSE as i32;
/// An entry: a typed command, `u8 kind` and its fields (`HostedDecoder`).
pub const COMMAND: i32 = el::COMMAND as i32;
/// An entry: the engine's mirror of the world is lost, and the world's next frame brings a snapshot; no seat, no
/// body.
pub const SNAPSHOT: i32 = el::SNAPSHOT as i32;
/// An entry: the seat's views are checked, from the next tick its player is in the world on: the server makes its
/// view as a socket player's and writes what it holds in its records (`HostedGenerator::VIEW_CHECK`); no body. Its
/// player's view is kept whole only where it came before the player joined.
pub const CHECK_VIEWS: i32 = el::CHECK_VIEWS as i32;
/// An entry: what the seat's bot cares about from the next tick on, `u16` interests; OPEN carries the first.
pub const INTEREST: i32 = el::INTEREST as i32;
/// An entry: the engine lets the seat go with its player in the world, as a connection cut where the world sees
/// nothing: the player stands until the activity time-out or a logout, and an OPEN of the same character with the
/// same token takes it up again (a reattach); no body. A seat still logging in ends as a lost connection.
pub const DETACH: i32 = el::DETACH as i32;
/// An entry: part of a store of the seat's bot's memory changed (docs/hosted-engine.md §10), `u8 store, u8 part, u8
/// last`, its bytes: the world holds it and writes it with the character's saves. A store's base replaces what is held
/// of it and empties its log; a log's part is appended to it; either stands once its last chunk came.
pub const MEMORY: i32 = el::MEMORY as i32;
/// An entry: what became of a bot its world asked for ([`BOTS`]), `u64 bot, u8 state, u8 end, u8 code, str why, u16
/// length` and its last status ([`crate::net::bot_notes`]) for one faulted or stopped, none else; as it changes; the
/// seat the bot's, 0 for none opened.
pub const STATUS: i32 = el::STATUS as i32;
/// An entry: a watched seat's bot's turn of the tick ([`WATCH`]), `u8 turn, u32 taken, u32 bucket`: the units its run
/// took and its bucket holds after.
pub const CPU: i32 = el::CPU as i32;
/// An entry: the seat's bot's variables, asked for ([`ASK_VARS`]), `str` a JSON object of at most 60,000 bytes.
pub const VARS: i32 = el::VARS as i32;
/// An entry: the players' chat a watched seat's bot was shown this tick ([`WATCH`]), `u8 count` (1 to
/// `BotWatch::LINES_A_TICK`), then each line's `str from, str text`.
pub const HEARD: i32 = el::HEARD as i32;
/// An entry: a watched seat's bot's notes ([`crate::net::bot_notes`]) as they changed, `u8 flags` ([`NOTES_STATUS`]:
/// its status follows, `u16 length` and its bytes, none for no status; [`NOTES_WHOLE`]: the log's entries are its whole
/// ring, not those since the last)`, u8 count`, then each log entry's `u16 length` and bytes, oldest first. Its status
/// goes while either watch is on ([`WATCH`]), its log while its page's is.
pub const NOTES: i32 = el::NOTES as i32;

pub const NOTES_STATUS: i32 = el::NOTES_STATUS as i32;
pub const NOTES_WHOLE: i32 = el::NOTES_WHOLE as i32;

/// A STATUS's state: the bot runs, its player in the world.
pub const STATE_RUNNING: i32 = el::STATE_RUNNING as i32;
/// Its script faulted, or the engine failed it, the why its fault: it leaves by the normal rules.
pub const STATE_FAULTED: i32 = el::STATE_FAULTED as i32;
/// It stopped, the why its seat's end: its logout, a refusal, the world's close.
pub const STATE_STOPPED: i32 = el::STATE_STOPPED as i32;
/// A STATUS's end: its seat is not gone.
pub const END_NONE: i32 = el::END_NONE as i32;
/// Its login was refused.
pub const END_REFUSED: i32 = el::END_REFUSED as i32;
/// The world closed its seat.
pub const END_CLOSED: i32 = el::END_CLOSED as i32;
/// The engine let its seat go.
pub const END_DETACHED: i32 = el::END_DETACHED as i32;
/// A CPU's turn: its script ran.
pub const TURN_RAN: i32 = el::TURN_RAN as i32;
/// Its bucket held too little: it sat the tick out.
pub const TURN_SAT_OUT: i32 = el::TURN_SAT_OUT as i32;
/// Not started by the deadline: it skipped the tick.
pub const TURN_LATE: i32 = el::TURN_LATE as i32;

/// A MEMORY's store: `bot.memory`.
pub const STORE_BOT: i32 = el::STORE_BOT as i32;
/// `bot.worldMemory`, the user's on the world.
pub const STORE_WORLD: i32 = el::STORE_WORLD as i32;
/// `bot.userMemory`: a base alone, its version (u64) then its bytes.
pub const STORE_USER: i32 = el::STORE_USER as i32;
/// No more of the seat's memory comes (`HostedGenerator::MEMORY` alone).
pub const STORE_END: i32 = el::STORE_END as i32;
/// A MEMORY's part: the store whole.
pub const PART_BASE: i32 = el::PART_BASE as i32;
/// The changes since the base, one after another.
pub const PART_LOG: i32 = el::PART_LOG as i32;
/// The most bytes of a store one MEMORY record carries: a record is at most 65535 bytes.
pub const MEMORY_CHUNK: usize = 60_000;

/// Server to engine: `u16 protocol, u16 count`, then each world's `u16 number, u32 tick ms, u32 join`: the times the
/// link has been served the world, this one counted (1 here), which the world's COMMANDS carry.
pub const WELCOME: i32 = el::WELCOME as i32;
/// Server to engine, as a world's tick ends: `u16 world, u32 tick`; `u16 count` seats, each `u32 seat, u8 flags`
/// ([`IN_WORLD`], [`WALKING`]) `, u16 index, u16 x, u16 y, u32 length` and that many bytes of its records; then `u16
/// count` controls, each `u8 kind, u32 seat, u8 code`; then the world's WORLD section (`EngineWire`).
pub const TICK: i32 = el::TICK as i32;
/// Server to engine: `str` why, before the server closes the link.
pub const ERROR: i32 = el::ERROR as i32;
/// Server to engine: the bots a world wants run, as that changed (docs/hosted-engine.md §12), `u16 world, u16 count`,
/// each `u8 kind` and its fields: [`RUN`], [`STOP`], [`PROGRAM`].
pub const BOTS: i32 = el::BOTS as i32;
/// A BOTS entry: run the bot, `u64 bot, str user, str character, str token, u8[32] program`, the SHA-256 of its
/// program's IR, which a PROGRAM before it on the link brought; then `u16 count` and that many `u64`, the hashes of
/// the names of its user's characters.
pub const RUN: i32 = el::RUN as i32;
/// A BOTS entry: the bot runs no more, `u64 bot`: it leaves by the normal rules.
pub const STOP: i32 = el::STOP as i32;
/// A BOTS entry: a program, `u8[32] sha256, u32 length` and that many bytes of its IR, sent a link once.
pub const PROGRAM: i32 = el::PROGRAM as i32;
/// A BOTS entry: no bot the world wants runs program `u8[32] sha256` any more.
pub const FORGET: i32 = el::FORGET as i32;
/// Server to engine: `u16 number, u32 tick ms, u32 join`, a world attached after the link's WELCOME.
pub const JOINED: i32 = el::JOINED as i32;
/// Server to engine: `u16 number`, a world the link serves no more, which closed.
pub const LEFT: i32 = el::LEFT as i32;
/// Server to engine: a store shown or edited (docs/hosted-engine.md §10.1), `u32 ask, u8 op, u8 store, u16 world, u32
/// seat, str user, str character, u32 length` and the base, `u32 length` and the log, `u32 length` and the edits'
/// JSON: with a seat, the store its fleet holds, taken at its next tick; with seat 0, the store as the JVM holds it
/// (its row, or a let-go seat's copy), answered at once.
pub const MEMORY_ASK: i32 = el::MEMORY_ASK as i32;

/// A MEMORY ask's ops.
pub const SHOW: i32 = el::MEMORY_SHOW as i32;
pub const EDIT: i32 = el::MEMORY_EDIT as i32;
/// The most bytes of entries a BOTS frame is made with before the next one starts.
pub const BOTS_FRAME: usize = 4 << 20;

/// A seat's flag: its player is in the world, at the index and tile given.
pub const IN_WORLD: i32 = el::IN_WORLD as i32;
/// A seat's flag: its player has steps left to walk.
pub const WALKING: i32 = el::WALKING as i32;

/// A control: the login answered with success, the code the answer.
pub const OPENED: i32 = el::OPENED as i32;
/// A control: the login refused, the code the answer; the seat is gone.
pub const REFUSED: i32 = el::REFUSED as i32;
/// A control: the server closed the seat's connection, the code why ([`closed_code`]); the seat is gone.
pub const CLOSED: i32 = el::CLOSED as i32;
/// A control: who watches the seat's bot, its code's bits: [`WATCH_PAGE`], a page of the bot (its CPU, HEARD and NOTES
/// entries with its log), [`WATCH_LIST`], its owner's list of bots (NOTES of its status alone); 0 for no one any more.
pub const WATCH: i32 = el::WATCH as i32;

pub const WATCH_PAGE: i32 = el::WATCH_PAGE as i32;
pub const WATCH_LIST: i32 = el::WATCH_LIST as i32;
/// A control: the seat's bot's variables are asked for, answered by a VARS entry.
pub const ASK_VARS: i32 = el::ASK_VARS as i32;

/// A CLOSED code: the world stopped.
pub const CLOSED_SERVER_STOP: i32 = 9;
/// A CLOSED code: the world restarts.
pub const CLOSED_SERVER_RESTART: i32 = 10;
/// A CLOSED code: a command of the seat's could not be read (a programming bug in the engine's writer).
pub const CLOSED_MALFORMED: i32 = 12;
/// A CLOSED code: the seat's commands came faster than the packet filter lets a connection's.
pub const CLOSED_FLOOD: i32 = 13;

/// The CLOSED code of a session that ended as `end` said, 0 for none known: 1 a logout, 2 idle, 3 the client
/// time-out, 4 the connection lost, 5 kicked, 6 banned, 7 the session lost to another world, 8 an error, 9 the world's
/// stop, 10 its restart, 11 any other.
pub fn closed_code(end: Option<End>) -> i32 {
    match end {
        None => 0,
        Some(End::Logout) => 1,
        Some(End::Idle) => 2,
        Some(End::ClientTimeout) => 3,
        Some(End::ConnectionLost) => 4,
        Some(End::Kicked) => 5,
        Some(End::Banned) => 6,
        Some(End::SessionLost) => 7,
        Some(End::Error) => 8,
        Some(End::ServerStop) => 9,
        Some(End::ServerRestart) => 10,
        Some(End::Unknown) => 11,
    }
}

/// The bot language's runaway fault (bot-lang-rs/src/api.rs `RUNAWAY`): a tick past the CPU it may take.
pub const RUNAWAY: &str = "More than 8 shares of work in one tick: a loop that never ends?";

/// A bot's state as its owner reads why it is so (`EngineLinks.Status.reason`): none while it runs; a refused login
/// as `Login refused:` and the world's answer in words; a close as the world's reason; a detach as its logout refused,
/// its character left in the world; a fault as the script's error, its runaway as out of CPU and the engine's own as an
/// engine error, without the engine's tick.
pub fn status_reason(state: i32, end: i32, code: i32, why: &str) -> String {
    if state == STATE_RUNNING {
        return String::new();
    }
    if let Some(h) = holds(state, end, code, why) {
        return waiting(h, state, end, code).to_string();
    }
    if el::banned(state as u8, end as u8, code as u8) {
        return "Banned".to_string();
    }
    if state == STATE_FAULTED {
        return fault(why);
    }
    match end {
        END_REFUSED => format!("Login refused: {}", refusal(code)),
        END_CLOSED => closed(code).to_string(),
        // Let go of where its leaving's logout was refused (a fight) or unanswered: the character stays a while.
        END_DETACHED => "Logout refused: stays until it can log out".to_string(),
        _ => why.to_string(),
    }
}

/// What holds back a bot of this STATUS, which waits to log in again (`el::hold`); none where it stops for good or
/// runs.
pub fn holds(state: i32, end: i32, code: i32, why: &str) -> Option<el::Hold> {
    let byte = |v: i32| u8::try_from(v).unwrap_or(u8::MAX);
    el::hold(byte(state), byte(end), byte(code), why)
}

/// A waiting bot's state as its owner reads it.
fn waiting(h: el::Hold, state: i32, end: i32, code: i32) -> &'static str {
    match h {
        el::Hold::Full => "Waiting: world full",
        el::Hold::Limit => "Waiting: online limit",
        el::Hold::Again if state == STATE_FAULTED => "Waiting: engine error",
        el::Hold::Again if end == END_REFUSED && code == 4 => "Waiting: character in use",
        el::Hold::Again if end == END_REFUSED && code == i32::from(el::hold::ANSWER_MEMBERS_ONLY) => {
            "Waiting: server fault"
        }
        el::Hold::Again
            if end == END_CLOSED && (code == CLOSED_SERVER_STOP || code == CLOSED_SERVER_RESTART)
                || end == END_REFUSED && code == 24 =>
        {
            "Waiting: world restarting"
        }
        el::Hold::Again => "Reconnecting",
        el::Hold::Idle => "Waiting: idle",
    }
}

/// The engine's fault, `tick N: why`: the engine's own error, a runaway, or the script's.
fn fault(why: &str) -> String {
    // `tick \d+: ` at the start, as `Matcher.lookingAt` takes it.
    let Some(rest) = why.strip_prefix("tick ") else {
        return why.to_string();
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let Some(s) = (if digits == 0 { None } else { rest[digits..].strip_prefix(": ") }) else {
        return why.to_string();
    };
    if s.starts_with("engine error") || s.starts_with("a record not read") {
        return "Engine error".to_string();
    }
    if s == RUNAWAY {
        return "Out of CPU: a loop that never ends?".to_string();
    }
    if s.starts_with("the route goes through") {
        return format!("T{}", &s[1..]);
    }
    format!("Script error: {s}")
}

/// A login's refusal code (the custom client's answer, `Logins`) in words.
pub fn refusal(code: i32) -> String {
    match code {
        3 => "sign-in not accepted".to_string(),
        4 => "character in use".to_string(),
        5 => "client out of date".to_string(),
        6 => "online limit reached".to_string(),
        7 => "too many attempts".to_string(),
        8 => "refused by the world".to_string(),
        11 | 12 => "banned".to_string(),
        14 => "world full".to_string(),
        15 => "members only".to_string(),
        24 => "world shutting down".to_string(),
        _ => format!("answer {code}"),
    }
}

/// A CLOSED code ([`closed_code`]) as why the bot stopped.
pub fn closed(code: i32) -> &'static str {
    match code {
        1 => "Logged out",
        2 => "Logged out: idle",
        3 => "Logged out: timed out",
        4 => "Logged out: connection lost",
        5 => "Kicked",
        6 => "Banned",
        7 => "Logged in elsewhere",
        8 => "Logged out: world error",
        CLOSED_SERVER_STOP => "World stopped",
        CLOSED_SERVER_RESTART => "World restarted",
        CLOSED_MALFORMED => "Engine error",
        CLOSED_FLOOD => "Logged out: commands too fast",
        _ => "Logged out by the world",
    }
}

/// A frame of `kind` with `body`, framed.
pub fn frame(kind: i32, body: &[u8]) -> Vec<u8> {
    let mut o = Out::with_capacity(body.len() + 5);
    o.u32(body.len() as i64 + 1).u8(kind).bytes(body);
    o.into_bytes()
}

/// A MEMORY ask ([`MEMORY_ASK`]).
#[allow(clippy::too_many_arguments)]
pub fn memory_ask(
    ask: i32,
    op: i32,
    store: i32,
    world: i32,
    seat: i32,
    user: &str,
    character: &str,
    base: &[u8],
    log: &[u8],
    edits: &[u8],
) -> FromServer {
    FromServer::Memory(Box::new(el::MemoryAsk {
        ask: ask as u32,
        op: op as u8,
        store: store as u8,
        world: world as u16,
        seat: seat as u32,
        user: user.to_string(),
        character: character.to_string(),
        base: base.to_vec(),
        log: log.to_vec(),
        edits: edits.to_vec(),
    }))
}

/// A MEMORY answer as read ([`MEMORY_ANSWER`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryAnswer {
    pub ask: i32,
    pub outcome: i32,
    pub version: i64,
    pub kept: i64,
    pub cap: i64,
    pub why: String,
    pub tree: Vec<u8>,
    pub part: i32,
    pub bytes: Vec<u8>,
}

/// A MEMORY answer as the server takes it; [`Malformed`] for an outcome or a part of none.
pub fn memory_answer(a: el::MemoryAnswer) -> Result<MemoryAnswer, Malformed> {
    let outcome = i32::from(a.outcome);
    if outcome != MEMORY_DONE && outcome != MEMORY_REFUSED && outcome != MEMORY_NOT_HELD && outcome != MEMORY_UNREADABLE
    {
        return Err(Malformed(format!("a MEMORY answer's outcome {outcome}")));
    }
    let part = i32::from(a.part);
    if part > MEMORY_LIVE {
        return Err(Malformed(format!("a MEMORY answer's part {part}")));
    }
    Ok(MemoryAnswer {
        ask: a.ask as i32,
        outcome,
        version: a.version as i64,
        kept: i64::from(a.kept),
        cap: i64::from(a.cap),
        why: a.why,
        tree: a.tree,
        part,
        bytes: a.bytes,
    })
}

/// A frame's type and body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub kind: i32,
    pub body: Vec<u8>,
}

/// The frames of a byte stream as its pieces arrive; a frame past [`MAX_FRAME`] breaks it.
#[derive(Default)]
pub struct Reader {
    buf: Vec<u8>,
    broken: bool,
}

impl Reader {
    pub fn new() -> Reader {
        Reader::default()
    }

    /// Takes `b`, and hands each frame completed to `out`.
    pub fn feed(&mut self, b: &[u8], out: &mut dyn FnMut(Frame)) {
        if self.broken {
            return;
        }
        self.buf.extend_from_slice(b);
        let mut at = 0;
        let len = self.buf.len();
        while len - at >= 4 {
            let size =
                i64::from(u32::from_be_bytes([self.buf[at], self.buf[at + 1], self.buf[at + 2], self.buf[at + 3]]));
            if !(1..=MAX_FRAME).contains(&size) {
                self.broken = true;
                return;
            }
            if ((len - at - 4) as i64) < size {
                break;
            }
            let size = size as usize;
            out(Frame { kind: i32::from(self.buf[at + 4]), body: self.buf[at + 5..at + 4 + size].to_vec() });
            at += 4 + size;
            if self.broken {
                return;
            }
        }
        self.buf.drain(..at);
    }

    /// Whether a frame's length was out of bounds: the stream is no link's.
    pub fn broken(&self) -> bool {
        self.broken
    }
}

/// Fields read off a body; a read past its end is [`Malformed`].
pub struct In<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> In<'a> {
    pub fn new(b: &'a [u8]) -> In<'a> {
        In { b, at: 0 }
    }

    fn need(&self, n: usize) -> Result<(), Malformed> {
        if self.at + n > self.b.len() {
            return Err(Malformed(format!("a body of {} B read past its end at {}", self.b.len(), self.at)));
        }
        Ok(())
    }

    pub fn skip(&mut self, n: usize) -> Result<(), Malformed> {
        self.need(n)?;
        self.at += n;
        Ok(())
    }

    pub fn u8(&mut self) -> Result<i32, Malformed> {
        self.need(1)?;
        let v = i32::from(self.b[self.at]);
        self.at += 1;
        Ok(v)
    }

    pub fn u16(&mut self) -> Result<i32, Malformed> {
        self.need(2)?;
        let v = i32::from(self.b[self.at]) << 8 | i32::from(self.b[self.at + 1]);
        self.at += 2;
        Ok(v)
    }

    pub fn u32(&mut self) -> Result<i64, Malformed> {
        self.need(4)?;
        let v = i64::from(u32::from_be_bytes([
            self.b[self.at],
            self.b[self.at + 1],
            self.b[self.at + 2],
            self.b[self.at + 3],
        ]));
        self.at += 4;
        Ok(v)
    }

    pub fn u64(&mut self) -> Result<i64, Malformed> {
        Ok(self.u32()? << 32 | self.u32()?)
    }

    /// A var ([`Out::var`]) of at most ten bytes.
    pub fn var(&mut self) -> Result<i64, Malformed> {
        let mut v: i64 = 0;
        let mut shift = 0;
        while shift < 70 {
            let b = self.u8()?;
            v |= i64::from(b & 0x7F).wrapping_shl(shift);
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
        }
        Err(Malformed("a var of more than ten bytes".to_string()))
    }

    pub fn bytes(&mut self, n: usize) -> Result<Vec<u8>, Malformed> {
        self.need(n)?;
        let out = self.b[self.at..self.at + n].to_vec();
        self.at += n;
        Ok(out)
    }

    /// A string, its bytes decoded as Java's `new String(bytes, UTF_8)` does: each malformed sequence a U+FFFD.
    pub fn str(&mut self) -> Result<String, Malformed> {
        let n = self.u16()? as usize;
        Ok(String::from_utf8_lossy(&self.bytes(n)?).into_owned())
    }

    pub fn left(&self) -> usize {
        self.b.len() - self.at
    }
}

/// Fields written into a body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Out {
    buf: Vec<u8>,
}

impl Out {
    pub fn new() -> Out {
        Out::default()
    }

    pub fn with_capacity(size: usize) -> Out {
        Out { buf: Vec::with_capacity(size.max(8)) }
    }

    pub fn u8(&mut self, v: i32) -> &mut Out {
        self.buf.push(v as u8);
        self
    }

    pub fn u16(&mut self, v: i32) -> &mut Out {
        self.buf.extend_from_slice(&[(v >> 8) as u8, v as u8]);
        self
    }

    pub fn u32(&mut self, v: i64) -> &mut Out {
        self.buf.extend_from_slice(&(v as u32).to_be_bytes());
        self
    }

    pub fn u64(&mut self, v: i64) -> &mut Out {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    /// A var: an unsigned value seven bits a byte, the low first, each byte but the last with its top bit set.
    pub fn var(&mut self, v: i64) -> &mut Out {
        let mut v = v as u64;
        while v & !0x7F != 0 {
            self.buf.push((v & 0x7F) as u8 | 0x80);
            v >>= 7;
        }
        self.buf.push(v as u8);
        self
    }

    pub fn bytes(&mut self, b: &[u8]) -> &mut Out {
        self.buf.extend_from_slice(b);
        self
    }

    /// A string as Java's `getBytes(UTF_8)` gives it: an unpaired surrogate cannot occur in a Rust string.
    pub fn str(&mut self, s: &str) -> &mut Out {
        self.u16(s.len() as i32).bytes(s.as_bytes())
    }

    pub fn size(&self) -> usize {
        self.buf.len()
    }

    /// Its bytes, moved out: it is left empty.
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.buf)
    }

    pub fn reset(&mut self) {
        self.buf.clear();
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.buf.clone()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    /// What it holds, read in place.
    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    /// Appends what this holds to `o`.
    pub fn append_to(&self, o: &mut Out) {
        o.bytes(&self.buf);
    }

    /// Writes a u32 at `at`, over what is there.
    pub fn put_u32(&mut self, at: usize, v: i64) {
        self.buf[at..at + 4].copy_from_slice(&(v as u32).to_be_bytes());
    }

    /// Writes a u16 at `at`, over what is there.
    pub fn put_u16(&mut self, at: usize, v: i32) {
        self.buf[at] = (v >> 8) as u8;
        self.buf[at + 1] = v as u8;
    }
}

/// The bytes of `hex`, two lower or upper case hex digits a byte.
pub fn unhex(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err(format!("an odd count of hex digits: {hex}"));
    }
    let digit = |c: u8| (c as char).to_digit(16);
    hex.as_bytes()
        .chunks(2)
        .map(|p| match (digit(p[0]), digit(p[1])) {
            (Some(hi), Some(lo)) => Ok((hi << 4 | lo) as u8),
            _ => Err(format!("not hex: {hex}")),
        })
        .collect()
}
