//! The link's messages (`fastrsc_engine_link`, which the server shares) and their frames: `u32 length` (the type and
//! the body), `u8 type`, the body; big-endian, a `str` a u16 length and its UTF-8. The server's side is
//! `fastrsc.server.net.EngineFrames`, its records `HostedGenerator`, its commands `HostedDecoder` (the commands are
//! `command.rs`'s); both sides are held to the same bytes
//! (`server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt`).

use super::command::Command;
use bot_lang::interest::Interests;
pub use fastrsc_engine_link::{
    ASK_VARS, BOTS, CHECK_VIEWS, CLOSE, CLOSED, COMMAND, COMMANDS, CPU, DETACH, END_CLOSED, END_DETACHED, END_NONE,
    END_REFUSED, ERROR, FORGET, HEARD, HELLO, IN_WORLD, INTEREST, JOINED, LEFT, MAX_FRAME, MEMORY, MEMORY_ANSWER,
    MEMORY_ASK, MEMORY_DONE, MEMORY_EDIT, MEMORY_LIVE, MEMORY_NOT_HELD, MEMORY_REFUSED, MEMORY_SHOW, MEMORY_UNREADABLE,
    NOTES, NOTES_STATUS, NOTES_WHOLE, OPEN, OPENED, PROGRAM, PROTOCOL, REFUSED, RUN, SNAPSHOT, STATE_FAULTED,
    STATE_RUNNING, STATE_STOPPED, STATUS, STOP, TICK, TURN_LATE, TURN_RAN, TURN_SAT_OUT, VARS, WALKING, WATCH,
    WATCH_LIST, WATCH_PAGE, WELCOME,
};
pub use fastrsc_engine_link::{
    Control, Entry, FromServer, Hold, Malformed, MemoryAnswer, MemoryAsk, SeatTick, Tick, ToServer, Wanted, banned,
    hold,
};

pub const HEARD_MOST: usize = 32;
pub const HEARD_LINE_MOST: usize = 240;
/// The most of a VARS entry's JSON.
pub const VARS_MOST: usize = 60_000;

/// A login answer's success bit.
pub const LOGIN_OK: u8 = 0x40;
/// A CLOSED control's code: why the world closed the seat (docs/hosted-engine.md §2). 0 for no reason known.
pub const CLOSED_LOGOUT: u8 = 1;
pub const CLOSED_IDLE: u8 = 2;
pub const CLOSED_CLIENT_TIMEOUT: u8 = 3;
pub const CLOSED_CONNECTION_LOST: u8 = 4;
pub const CLOSED_KICKED: u8 = 5;
pub const CLOSED_BANNED: u8 = 6;
pub const CLOSED_SESSION_LOST: u8 = 7;
pub const CLOSED_ERROR: u8 = 8;
pub const CLOSED_SERVER_STOP: u8 = 9;
pub const CLOSED_SERVER_RESTART: u8 = 10;
pub const CLOSED_UNKNOWN: u8 = 11;
/// One of the seat's commands could not be read: the engine wrote a command no client could.
pub const CLOSED_MALFORMED: u8 = 12;
/// Its commands came faster than the world's packet filter lets a connection's.
pub const CLOSED_FLOOD: u8 = 13;

/// A CLOSED code in words.
pub fn closed_reason(code: u8) -> &'static str {
    match code {
        CLOSED_LOGOUT => "logged out",
        CLOSED_IDLE => "idle",
        CLOSED_CLIENT_TIMEOUT => "client time-out",
        CLOSED_CONNECTION_LOST => "connection lost",
        CLOSED_KICKED => "kicked",
        CLOSED_BANNED => "banned",
        CLOSED_SESSION_LOST => "session lost",
        CLOSED_ERROR => "the world's error",
        CLOSED_SERVER_STOP => "the world stopped",
        CLOSED_SERVER_RESTART => "the world restarted",
        CLOSED_UNKNOWN => "logged out by the world",
        CLOSED_MALFORMED => "a command not read",
        CLOSED_FLOOD => "commands too fast",
        _ => "no reason given",
    }
}

fn malformed<T>(why: impl Into<String>) -> Result<T, Malformed> {
    Err(Malformed(why.into()))
}

/// A body read in order.
pub struct In<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> In<'a> {
    pub fn new(b: &'a [u8]) -> In<'a> {
        In { b, at: 0 }
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], Malformed> {
        if self.b.len() - self.at < n {
            return malformed(format!("{n} bytes wanted, {} left", self.b.len() - self.at));
        }
        self.at += n;
        Ok(&self.b[self.at - n..self.at])
    }

    pub fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.bytes(1)?[0])
    }

    pub fn i8(&mut self) -> Result<i8, Malformed> {
        Ok(self.u8()? as i8)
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

    /// A var: an unsigned value seven bits a byte, the low first, each byte but the last with its top bit set; at most
    /// ten bytes.
    pub fn var(&mut self) -> Result<u64, Malformed> {
        let mut v = 0u64;
        for shift in (0..70).step_by(7) {
            let b = self.u8()?;
            v |= ((b & 0x7f) as u64) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        malformed("a var of more than ten bytes")
    }

    pub fn str(&mut self) -> Result<String, Malformed> {
        let n = self.u16()? as usize;
        match std::str::from_utf8(self.bytes(n)?) {
            Ok(s) => Ok(s.to_owned()),
            Err(_) => malformed("a string not UTF-8"),
        }
    }

    pub fn left(&self) -> usize {
        self.b.len() - self.at
    }

    /// Nothing past the fields read.
    pub fn end(&self, what: &str) -> Result<(), Malformed> {
        if self.left() != 0 {
            return malformed(format!("{} bytes past {what}", self.left()));
        }
        Ok(())
    }
}

/// A body written in order.
#[derive(Default)]
pub struct Out(pub Vec<u8>);

impl Out {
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

    pub fn var(&mut self, mut v: u64) -> &mut Out {
        while v >= 0x80 {
            self.u8((v & 0x7f) as u8 | 0x80);
            v >>= 7;
        }
        self.u8(v as u8)
    }

    pub fn bytes(&mut self, b: &[u8]) -> &mut Out {
        self.0.extend_from_slice(b);
        self
    }

    /// A string of at most 65535 bytes.
    pub fn str(&mut self, s: &str) -> &mut Out {
        assert!(s.len() <= u16::MAX as usize, "a string of {} bytes", s.len());
        self.u16(s.len() as u16).bytes(s.as_bytes())
    }
}

/// The frame of `kind` with `body`.
pub fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    assert!(body.len() < MAX_FRAME, "a frame of {} bytes", body.len());
    let mut f = Vec::with_capacity(5 + body.len());
    f.extend_from_slice(&(body.len() as u32 + 1).to_be_bytes());
    f.push(kind);
    f.extend_from_slice(body);
    f
}

/// The server's frames out of the link's wire (`fastrsc_engine_link::wire`), fed in whatever pieces it comes in.
#[derive(Default)]
pub struct Reader {
    end: fastrsc_engine_link::wire::EngineEnd,
    frames: std::collections::VecDeque<(u8, Vec<u8>)>,
    broken: Option<Malformed>,
}

impl Reader {
    pub fn feed(&mut self, b: &[u8]) {
        if self.broken.is_some() {
            return;
        }
        let frames = &mut self.frames;
        if let Err(e) = self.end.feed(b, &mut |kind, body| frames.push_back((kind, body))) {
            self.broken = Some(e);
        }
    }

    /// The next whole frame, its type and body; none until one has come whole; after the last before a break in the
    /// protocol, the break.
    pub fn frame(&mut self) -> Result<Option<(u8, Vec<u8>)>, Malformed> {
        match self.frames.pop_front() {
            Some(f) => Ok(Some(f)),
            None => match &self.broken {
                Some(e) => Err(e.clone()),
                None => Ok(None),
            },
        }
    }
}

/// The engine's frames on the link's wire: the first written after the preamble.
#[derive(Default)]
pub struct Writer {
    end: fastrsc_engine_link::wire::EngineEnd,
}

impl Writer {
    /// `m`'s bytes on the wire, after those of `out`.
    pub fn write(&mut self, m: &ToServer, out: &mut Vec<u8>) {
        self.end.encode(m, out).unwrap_or_else(|e| panic!("the engine's own frame does not go on the wire: {e}"));
    }

    /// `m`'s bytes on the wire.
    pub fn bytes(&mut self, m: &ToServer) -> Vec<u8> {
        let mut out = Vec::new();
        self.write(m, &mut out);
        out
    }
}

/// The HELLO.
pub fn hello() -> ToServer {
    ToServer::Hello(PROTOCOL)
}

/// The entries for the seats of one join of one world (its number and its join, as the WELCOME or its JOINED gave
/// them), in the order they are put, for a COMMANDS. The server lets go of the entries of an earlier join: ones on
/// their way when the world left the link and joined it again.
pub struct Commands {
    world: u16,
    join: u32,
    entries: Vec<(u32, Entry)>,
    /// The bytes their frame would take.
    len: usize,
}

impl Commands {
    pub fn new(world: u16, join: u32) -> Commands {
        Commands { world, join, entries: Vec::new(), len: 5 + fastrsc_engine_link::COMMANDS_HEAD }
    }

    pub fn world(&self) -> u16 {
        self.world
    }

    pub fn join(&self) -> u32 {
        self.join
    }

    fn entry(&mut self, seat: u32, e: Entry) {
        let n = e.body_size();
        assert!(n <= u16::MAX as usize, "an entry of {n} bytes");
        self.len += 7 + n;
        self.entries.push((seat, e));
    }

    /// Opens `seat` as `username`, its password a hosted token; `address` the user's own, empty for none; `interests`
    /// what its bot cares about.
    pub fn open(&mut self, seat: u32, username: &str, token: &str, address: &str, interests: Interests) {
        let e = Entry::Open { username: username.into(), token: token.into(), address: address.into(), interests };
        self.entry(seat, e);
    }

    /// The seat's bot cares about `interests` from now on: its script changed.
    pub fn interests(&mut self, seat: u32, interests: Interests) {
        self.entry(seat, Entry::Interest(interests));
    }

    pub fn close(&mut self, seat: u32) {
        self.entry(seat, Entry::Close);
    }

    pub fn detach(&mut self, seat: u32) {
        self.entry(seat, Entry::Detach);
    }

    /// The world's next frame is to bring a snapshot of it: the engine's mirror is lost.
    pub fn snapshot(&mut self) {
        self.entry(0, Entry::Snapshot);
    }

    /// The world is to tell the seat what its player's view holds, each tick, for the engine to check its own against.
    pub fn check_views(&mut self, seat: u32) {
        self.entry(seat, Entry::CheckViews);
    }

    /// Part `part` of store `store` of the seat's bot's memory (records' `STORE_*`, `PART_*`), in chunks, with what the
    /// store takes against its cap once the part stands, `kept`.
    pub fn memory(&mut self, seat: u32, store: u8, part: u8, kept: u64, bytes: &[u8]) {
        let mut chunks = bytes.chunks(super::records::MEMORY_CHUNK).peekable();
        if chunks.peek().is_none() {
            self.entry(seat, Entry::Memory { store, part, last: true, kept, bytes: Vec::new() });
        }
        while let Some(c) = chunks.next() {
            let last = chunks.peek().is_none();
            self.entry(seat, Entry::Memory { store, part, last, kept, bytes: c.to_vec() });
        }
    }

    /// What became of bot `bot` on `seat` (0 for none opened): `state` (`STATE_*`), how its seat ended (`END_*`) and
    /// that end's code, with why; `notes` its last status, empty for none.
    #[allow(clippy::too_many_arguments)]
    pub fn status(&mut self, seat: u32, bot: u64, state: u8, end: u8, code: u8, why: &str, notes: &[u8]) {
        let why = cut(why, 4_000).into();
        self.entry(seat, Entry::Status { bot, state, end, code, why, notes: notes.to_vec() });
    }

    /// The watched seat's bot's notes: its status where `status` holds it (empty for none), and its log's entries,
    /// `whole` for the ring entire; nothing is no entry.
    pub fn notes<'a>(&mut self, seat: u32, status: Option<&[u8]>, whole: bool, log: impl Iterator<Item = &'a [u8]>) {
        let log: Vec<Vec<u8>> = log.map(<[u8]>::to_vec).collect();
        if status.is_some() || whole || !log.is_empty() {
            self.entry(seat, Entry::Notes { status: status.map(<[u8]>::to_vec), whole, log });
        }
    }

    /// The watched seat's bot's turn this tick.
    pub fn cpu(&mut self, seat: u32, turn: u8, taken: u32, bucket: u32) {
        self.entry(seat, Entry::Cpu { turn, taken, bucket });
    }

    /// The players' chat the watched seat's bot was shown this tick, each its sender and its text: the first
    /// `HEARD_MOST`, each cut to `HEARD_LINE_MOST` bytes; none is no entry.
    pub fn heard<'a>(&mut self, seat: u32, lines: impl Iterator<Item = (&'a str, &'a str)>) {
        let lines: Vec<(String, String)> = lines
            .take(HEARD_MOST)
            .map(|(from, text)| (cut(from, HEARD_LINE_MOST).into(), cut(text, HEARD_LINE_MOST).into()))
            .collect();
        if !lines.is_empty() {
            self.entry(seat, Entry::Heard(lines));
        }
    }

    /// The seat's bot's variables, a JSON object of at most `VARS_MOST` bytes.
    pub fn vars(&mut self, seat: u32, json: &str) {
        self.entry(seat, Entry::Vars(cut(json, VARS_MOST).into()));
    }

    /// The bytes its frame would take.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn command(&mut self, seat: u32, c: &Command) {
        let mut b = Out::default();
        c.write(&mut b);
        let (&command, body) = b.0.split_first().expect("a command's kind");
        self.entry(seat, Entry::Command { command, body: body.to_vec() });
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The COMMANDS, of no entries as well: a host that steps the world waits for one a tick.
    pub fn take_any(&mut self) -> ToServer {
        self.len = 5 + fastrsc_engine_link::COMMANDS_HEAD;
        ToServer::Commands { world: self.world, join: self.join, entries: std::mem::take(&mut self.entries) }
    }

    /// The COMMANDS, and the builder empty again; none for no entries.
    pub fn take(&mut self) -> Option<ToServer> {
        if self.entries.is_empty() {
            return None;
        }
        Some(self.take_any())
    }
}

/// `s` cut to at most `most` bytes, at a character's start.
fn cut(s: &str, most: usize) -> &str {
    if s.len() <= most {
        return s;
    }
    let mut end = most;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// COMMANDS of world `world`'s join `join` as one, their entries in the order given: for a host that steps the world
/// and waits for one frame a tick. Entries past what one frame holds (`MAX_FRAME`) go on in another, in order.
pub fn merge_commands(world: u16, join: u32, all: Vec<ToServer>) -> Vec<ToServer> {
    let mut out = Vec::new();
    let mut c = Commands::new(world, join);
    for m in all {
        let ToServer::Commands { world: w, join: j, entries } = m else { panic!("not a COMMANDS") };
        assert_eq!(w, world, "a COMMANDS of another world");
        assert_eq!(j, join, "a COMMANDS of another join");
        for (seat, e) in entries {
            if !c.is_empty() && c.len() + 7 + e.body_size() >= MAX_FRAME {
                out.push(c.take_any());
            }
            c.entry(seat, e);
        }
    }
    if !c.is_empty() || out.is_empty() {
        out.push(c.take_any());
    }
    out
}

/// The server's frame of `kind`.
pub fn from_server(kind: u8, body: &[u8]) -> Result<FromServer, Malformed> {
    FromServer::decode(kind, body)
}

/// A tick's WORLD section read: none where the tick has none.
pub fn section(t: &Tick) -> Result<Option<super::world::Section>, Malformed> {
    match &t.section {
        None => Ok(None),
        Some(b) => super::world::Section::read(&mut In::new(b)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::records::{PART_BASE, PART_LOG, STORE_BOT, STORE_WORLD};
    use bot_lang::interest;

    /// The vectors both sides are held to; the server's EngineLinkTest makes or reads each with its own code.
    const VECTORS: &str =
        include_str!("../../../../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt");

    fn vector(name: &str) -> Vec<u8> {
        let line = VECTORS
            .lines()
            .find_map(|l| l.strip_prefix(name).and_then(|r| r.strip_prefix('\t')))
            .unwrap_or_else(|| panic!("no vector {name}"));
        (0..line.len()).step_by(2).map(|k| u8::from_str_radix(&line[k..k + 2], 16).expect("hex")).collect()
    }

    /// A vector's one frame: its type and body.
    fn one(bytes: &[u8]) -> (u8, Vec<u8>) {
        let n = u32::from_be_bytes(bytes[..4].try_into().expect("four bytes")) as usize;
        assert_eq!(bytes.len(), 4 + n, "one whole frame");
        (bytes[4], bytes[5..].to_vec())
    }

    #[test]
    fn hello_and_commands_are_the_vectors() {
        assert_eq!(hello().encode(), vector("hello"));
        let mut c = Commands::new(3, 1);
        c.open(7, "alice", "HostedTokenForAlice1", "", interest::NPCS | interest::GROUND);
        assert_eq!(c.take().expect("a frame").encode(), vector("open"));
        c.interests(7, interest::NPCS);
        assert_eq!(c.take().expect("a frame").encode(), vector("interests"));
        c.command(7, &Command::Walk { x: 122, y: 647, steps: vec![(3, 0), (5, -2)] });
        c.command(7, &Command::Heartbeat);
        c.command(7, &Command::Logout);
        assert_eq!(c.take().expect("a frame").encode(), vector("commands"));
        c.command(7, &Command::Take { x: 130, y: 650, item: 10 });
        assert_eq!(c.take().expect("a frame").encode(), vector("take"));
        c.close(7);
        assert_eq!(c.take().expect("a frame").encode(), vector("close"));
        assert_eq!(c.take(), None);
        c.memory(7, STORE_BOT, PART_LOG, 0x40, &[1, 2, 3]);
        c.memory(7, STORE_WORLD, PART_BASE, 0, &[]);
        assert_eq!(c.take().expect("a frame").encode(), vector("memory"));
    }

    /// A store's part past what an entry holds goes in chunks, its last marked; an empty one in one chunk.
    #[test]
    fn memory_goes_in_chunks_its_last_marked() {
        let bytes: Vec<u8> = (0..130_000u32).map(|k| k as u8).collect();
        let mut c = Commands::new(3, 1);
        c.memory(9, STORE_WORLD, PART_BASE, 77, &bytes);
        let f = c.take().expect("a frame").encode();
        let mut i = In::new(&f[5..]);
        assert_eq!((i.u16(), i.u32()), (Ok(3), Ok(1)));
        let (mut lasts, mut got) = (Vec::new(), Vec::new());
        for _ in 0..i.u32().expect("a count") {
            assert_eq!((i.u8(), i.u32()), (Ok(MEMORY), Ok(9)));
            let n = i.u16().expect("a length") as usize;
            let b = i.bytes(n).expect("a body");
            assert_eq!(b[..2], [STORE_WORLD, PART_BASE]);
            lasts.push(b[2]);
            assert_eq!(b[3..11], 77u64.to_be_bytes(), "each chunk's kept");
            got.extend_from_slice(&b[11..]);
        }
        assert_eq!(lasts, [0, 0, 1]);
        assert_eq!(got, bytes);
    }

    #[test]
    fn memory_ask_and_answer_are_the_vectors() {
        let (k, b) = one(&vector("memory-ask"));
        assert_eq!(
            from_server(k, &b),
            Ok(FromServer::Memory(Box::new(MemoryAsk {
                ask: 7,
                op: MEMORY_EDIT,
                store: STORE_WORLD,
                world: 3,
                seat: 9,
                user: "u42".into(),
                character: String::new(),
                base: vec![1, 2],
                log: vec![],
                edits: br#"[{"clear":true}]"#.to_vec(),
            })))
        );
        let a = MemoryAnswer {
            ask: 7,
            outcome: MEMORY_DONE,
            version: 0x1122_3344_5566_7788,
            kept: 100,
            cap: 65_536,
            why: String::new(),
            tree: br#"{"t":"obj","id":1,"items":[]}"#.to_vec(),
            part: MEMORY_LIVE,
            bytes: vec![0],
        };
        assert_eq!(ToServer::MemoryAnswer(Box::new(a)).encode(), vector("memory-answer"));
        let mut bad = b.clone();
        bad[4] = 3;
        assert!(from_server(k, &bad).is_err(), "an op neither show nor edit");
        bad = b.clone();
        bad[5] = 3;
        assert!(from_server(k, &bad).is_err(), "a store of none");
        assert!(from_server(k, &b[..b.len() - 1]).is_err(), "the edits cut short");
    }

    #[test]
    fn frames_merged_are_their_entries_in_one() {
        let mut a = Commands::new(3, 1);
        a.command(7, &Command::Heartbeat);
        a.command(7, &Command::Logout);
        let mut b = Commands::new(3, 1);
        b.command(8, &Command::Take { x: 130, y: 650, item: 10 });
        let mut both = Commands::new(3, 1);
        both.command(7, &Command::Heartbeat);
        both.command(7, &Command::Logout);
        both.command(8, &Command::Take { x: 130, y: 650, item: 10 });
        let (fa, fb) = (a.take().expect("a"), b.take().expect("b"));
        assert_eq!(merge_commands(3, 1, vec![fa.clone(), fb]), [both.take().expect("both")]);
        assert_eq!(merge_commands(3, 1, vec![]), [Commands::new(3, 1).take_any()], "none: a frame of no entries");
        let mut later = Commands::new(3, 2);
        later.command(8, &Command::Heartbeat);
        let later = later.take().expect("a frame");
        assert_eq!(&later.encode()[7..11], &2u32.to_be_bytes(), "each frame carries its join");
        assert!(
            std::panic::catch_unwind(|| merge_commands(3, 1, vec![later.clone()])).is_err(),
            "a frame of another join of the world is never merged into this one's"
        );
        assert_eq!(merge_commands(3, 1, vec![fa.clone()]), [fa]);
    }

    /// More than 65,535 entries in one tick go in one frame; past what a frame holds, in more, every entry in order.
    #[test]
    fn many_entries_merge_into_frames_that_never_pass_the_limit() {
        let mut frames = Vec::new();
        let mut c = Commands::new(3, 1);
        for seat in 0..70_000u32 {
            c.command(seat, &Command::Heartbeat);
            if seat % 1000 == 999 {
                frames.push(c.take().expect("a frame"));
            }
        }
        frames.extend(c.take());
        let one = merge_commands(3, 1, frames);
        assert_eq!(one.len(), 1);
        assert_eq!(u32::from_be_bytes(one[0].encode()[11..15].try_into().expect("four")), 70_000);
        let chat = Command::Chat { text: "x".repeat(60_000) };
        let mut big = Vec::new();
        for seat in 0..600u32 {
            let mut c = Commands::new(3, 1);
            c.command(seat, &chat);
            big.push(c.take().expect("a frame"));
        }
        let split = merge_commands(3, 1, big);
        assert!(split.len() > 1);
        let mut seats = Vec::new();
        for f in &split {
            let f = f.encode();
            assert!(f.len() - 4 <= MAX_FRAME);
            let mut i = In::new(&f[5..]);
            assert_eq!((i.u16(), i.u32()), (Ok(3), Ok(1)));
            for _ in 0..i.u32().expect("a count") {
                assert_eq!(i.u8(), Ok(COMMAND));
                seats.push(i.u32().expect("a seat"));
                let n = i.u16().expect("a length") as usize;
                i.bytes(n).expect("a body");
            }
            assert_eq!(i.left(), 0);
        }
        assert_eq!(seats, (0..600).collect::<Vec<_>>());
    }

    #[test]
    fn welcome_and_tick_decode_from_the_vectors() {
        let (k, b) = one(&vector("welcome"));
        assert_eq!(from_server(k, &b), Ok(FromServer::Welcome { protocol: PROTOCOL, worlds: vec![(3, 640, 1)] }));
        let (k, b) = one(&vector("tick"));
        let FromServer::Tick(t) = from_server(k, &b).expect("a tick") else { panic!("not a tick") };
        assert_eq!((t.world, t.tick), (3, 42));
        assert_eq!(t.seats.len(), 1);
        let s = &t.seats[0];
        assert_eq!((s.seat, s.flags, s.index, s.x, s.y), (5, IN_WORLD | WALKING, 12, 130, 650));
        assert_eq!(s.records, vector("records"));
        assert_eq!(t.controls, vec![Control { kind: OPENED, seat: 5, code: LOGIN_OK }]);
        assert_eq!(t.section, None);
        let (k, b) = one(&vector("error"));
        assert_eq!(from_server(k, &b), Ok(FromServer::Error("COMMANDS before HELLO".into())));
        let (k, b) = one(&vector("joined"));
        assert_eq!(from_server(k, &b), Ok(FromServer::Joined { world: 4, tick_ms: 1000, join: 1 }));
        let (k, b) = one(&vector("left"));
        assert_eq!(from_server(k, &b), Ok(FromServer::Left { world: 4 }));
    }

    #[test]
    fn status_cpu_vars_and_notes_entries_are_the_vector() {
        // A status of one line, template 0 of 3; a log entry of tick 42, a text whole, "hi".
        let status = [1, 1, 0, 0, 0, 0, 1, 4, 0x40, 8, 0, 0, 0, 0, 0, 0];
        let entry = [0, 0, 0, 42, 0, 255, 255, 255, 255, 1, 5, 0, 2, b'h', b'i'];
        let mut c = Commands::new(3, 1);
        c.status(5, 0x1234, STATE_FAULTED, END_NONE, 0, "fault: x is undefined", &status);
        c.cpu(5, TURN_RAN, 12345, 300_000);
        c.vars(5, r#"{"main.ts#n":"3"}"#);
        c.heard(5, [("Bob", "hi"), ("", "")].into_iter().filter(|(f, _)| !f.is_empty()));
        c.heard(6, std::iter::empty());
        c.notes(5, Some(&status), true, [&entry[..]].into_iter());
        c.notes(5, None, false, [&entry[..]].into_iter());
        c.notes(6, None, false, std::iter::empty());
        c.status(0, 0x99, STATE_STOPPED, END_CLOSED, CLOSED_SERVER_RESTART, "its program does not load", &[]);
        assert_eq!(c.take().expect("a frame").encode(), vector("status"));
        let mut c = Commands::new(3, 1);
        c.vars(5, &format!(r#"{{"a":"{}"}}"#, "é".repeat(VARS_MOST)));
        let f = c.take().expect("a frame").encode();
        assert!(f.len() < VARS_MOST + 32, "a VARS entry is cut to VARS_MOST bytes at a character's start");
        let mut c = Commands::new(3, 1);
        let long = "é".repeat(HEARD_LINE_MOST);
        c.heard(5, (0..100).map(|_| ("Bob", long.as_str())));
        let f = c.take().expect("a frame").encode();
        let mut i = In::new(&f[5..]);
        assert_eq!((i.u16(), i.u32(), i.u32(), i.u8(), i.u32()), (Ok(3), Ok(1), Ok(1), Ok(HEARD), Ok(5)));
        let len = i.u16().expect("a length") as usize;
        let mut body = In::new(i.bytes(len).expect("a body"));
        assert_eq!(body.u8(), Ok(HEARD_MOST as u8), "the first HEARD_MOST lines");
        assert_eq!(body.str().as_deref(), Ok("Bob"));
        assert_eq!(body.str().map(|t| t.len()), Ok(HEARD_LINE_MOST), "each cut at a character's start");
    }

    #[test]
    fn bots_decode_from_the_vector() {
        let (k, b) = one(&vector("bots"));
        let all = vector("bots");
        let sha256: [u8; 32] = all[19..51].try_into().expect("32 bytes");
        let forgot: [u8; 32] = all[all.len() - 32..].try_into().expect("32 bytes");
        assert_eq!(
            from_server(k, &b),
            Ok(FromServer::Bots {
                world: 3,
                bots: vec![
                    Wanted::Stop { bot: 0x99 },
                    Wanted::Program { sha256, ir: r#"{"v":1}"#.into() },
                    Wanted::Run {
                        bot: 0x1234,
                        user: "u7".into(),
                        character: "alice".into(),
                        token: "Token".into(),
                        program: sha256,
                        mine: vec![0x11, 0x22],
                    },
                    Wanted::Forget { sha256: forgot },
                ],
            })
        );
        let mut bad = b.clone();
        bad[4] = 9;
        assert!(from_server(k, &bad).is_err(), "an entry of no kind is malformed");
    }

    #[test]
    fn a_stream_in_pieces_gives_whole_frames_and_a_bad_length_breaks_it() {
        let mut server = fastrsc_engine_link::wire::ServerEnd::new(fastrsc_engine_link::wire::Trusted::grant());
        let mut both = Vec::new();
        for name in ["welcome", "tick"] {
            let (k, b) = one(&vector(name));
            server.write(k, &b, &mut both);
        }
        let mut r = Reader::default();
        let mut got = Vec::new();
        for piece in both.chunks(3) {
            r.feed(piece);
            while let Some(f) = r.frame().expect("frames") {
                got.push(f);
            }
        }
        assert_eq!(got, vec![one(&vector("welcome")), one(&vector("tick"))]);
        // A frame's length past the most a frame holds.
        r.feed(&[3, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        assert!(r.frame().is_err());
    }

    #[test]
    fn a_walk_steps_on_each_turn_and_its_end() {
        let t = [(11, 20), (12, 20), (13, 21), (14, 22), (14, 23), (14, 24)];
        assert_eq!(Command::walk(&t), Some(Command::Walk { x: 11, y: 20, steps: vec![(1, 0), (3, 2), (3, 4)] }));
        assert_eq!(Command::walk(&[(5, 5)]), Some(Command::Walk { x: 5, y: 5, steps: vec![] }));
        assert_eq!(Command::walk(&[]), None);
    }
}
