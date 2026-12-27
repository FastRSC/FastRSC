//! The bot transport's wire, protocol 2 (docs/bot-transport.md §3; the world's `BotWire`, bot-link's `Wire`): a
//! preamble, then frames of a varint head, a varint length and that many bytes. An even head is DATA for channel
//! `head >> 1`; an odd head a control frame of type `head >> 1`.

use std::fmt;
use std::io::Read;

/// The preamble's last byte is the protocol; a link naming another is answered [`UNSUPPORTED`].
pub const PREAMBLE: [u8; 5] = [b'F', b'R', b'B', b'T', PROTOCOL];
pub const PROTOCOL: u8 = 2;
/// The WebSocket subprotocol.
pub const SUBPROTOCOL: &str = "fastrsc-bot.1";
pub const MAX_FRAME: usize = 1 << 20;

/// HELLO's and WELCOME's capability bit: zstd, server to client (§3.3, §7).
pub const ZSTD: u64 = 1;
/// The least window a client may offer, zstd's own least (`ZSTD_WINDOWLOG_MIN`).
pub const MIN_WINDOW_LOG: u8 = 10;
/// The most window a link is compressed with, whatever the client offers: 64 KiB (§7.4).
pub const MAX_WINDOW_LOG: u8 = 16;
/// The window a client of this crate offers.
pub const ZSTD_WINDOW_LOG: u8 = 20;
/// The most of a batch a client sends as one WebSocket message.
pub const MAX_WS_MESSAGE: usize = 65536;

pub const HELLO: u64 = 0;
pub const WELCOME: u64 = 1;
pub const OPEN: u64 = 2;
pub const OPENED: u64 = 3;
pub const CLOSE: u64 = 4;
pub const CLOSED: u64 = 5;
pub const BATCH: u64 = 6;
pub const PING: u64 = 7;
pub const PONG: u64 = 8;
pub const ERROR: u64 = 9;
/// The answer, at once, to a client BATCH that asks for one, with its sequence number: its round trip (§3.7).
pub const ACK: u64 = 10;
/// A client BATCH's flags, an optional `uv` after its sequence number: answer it with ACK.
pub const ACK_WANTED: u64 = 1;
/// `uv channel`: a hosted-family OPEN its full world holds in its queue (docs/self-hosted-bots.md §4.2), its OPENED to
/// come once a slot lets it in; until then it is out of the link's opens in flight (D-hosted-family).
pub const HELD: u64 = 11;

/// OPEN's flags, an optional `uv` after its limits: a reopen after a lost link, which takes up the account's held
/// player or is refused, never a fresh login.
pub const REATTACH_ONLY: u64 = 1;

/// OPENED's statuses.
pub const OK: u8 = 0;
pub const REFUSED: u8 = 1;
/// The character is not the link's user's, or the link's session no longer opens it: the family's 3.
pub const NOT_YOURS: u8 = 2;
pub const BOT_LIMIT: u8 = 3;
pub const THROTTLED: u8 = 4;
/// A version of no family the server serves.
pub const NOT_TAKEN: u8 = 5;
/// A world the link's JVM does not run, or no longer does.
pub const NO_WORLD: u8 = 6;

/// CLOSED's reasons.
pub const BY_SERVER: u8 = 0;
pub const ANSWER: u8 = 1;
/// Dropped by the link's rules: the channel's queue past 4 MiB (U7), its player held as a lost link's.
pub const LINK_RULES: u8 = 2;
pub const TAKEN_OVER: u8 = 3;

/// ERROR's codes.
pub const BAD_PREAMBLE: u64 = 1;
pub const UNSUPPORTED: u64 = 2;
pub const PROTOCOL_ERROR: u64 = 3;
pub const TOO_LONG: u64 = 4;
pub const QUEUE_BOUND: u64 = 5;
pub const TOO_MANY: u64 = 6;
pub const STOPPING: u64 = 7;
pub const BANNED: u64 = 8;
pub const TLS_REQUIRED: u64 = 9;
/// A HELLO from a remote host that offered no zstd, under `bot_transport_compression: required`.
pub const COMPRESSION_REQUIRED: u64 = 10;
/// HELLO's session token unknown, lapsed or revoked, or revoked since.
pub const SESSION_REJECTED: u64 = 11;

pub fn preamble() -> [u8; 5] {
    PREAMBLE
}

/// A malformed frame: the link answers ERROR with `code` and closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtocolError {
    pub code: u64,
    pub message: String,
}

impl ProtocolError {
    pub fn new(code: u64, message: impl Into<String>) -> ProtocolError {
        ProtocolError { code, message: message.into() }
    }
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<ProtocolError> for String {
    fn from(e: ProtocolError) -> String {
        e.message
    }
}

/// A growable buffer the frames are written into: a frame's body built field by field, or whole frames one after
/// another.
#[derive(Default)]
pub struct Out {
    buf: Vec<u8>,
}

impl Out {
    pub fn new() -> Out {
        Out::with_capacity(64)
    }

    pub fn with_capacity(capacity: usize) -> Out {
        Out { buf: Vec::with_capacity(capacity.max(16)) }
    }

    pub fn size(&self) -> usize {
        self.buf.len()
    }

    /// The bytes written so far.
    pub fn array(&self) -> &[u8] {
        &self.buf
    }

    /// What the buffer holds without growing.
    pub fn capacity(&self) -> usize {
        self.buf.capacity()
    }

    pub fn reset(&mut self) {
        self.buf.clear();
    }

    /// The bytes written, the buffer left empty and without capacity.
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.buf)
    }

    /// A buffer to write into, `buf`'s capacity kept and its bytes dropped.
    pub fn of(mut buf: Vec<u8>) -> Out {
        buf.clear();
        Out { buf }
    }

    pub fn u8(mut self, v: u8) -> Out {
        self.buf.push(v);
        self
    }

    pub fn uv(mut self, v: u64) -> Out {
        write_uv(&mut self.buf, v);
        self
    }

    pub fn i64(mut self, v: i64) -> Out {
        self.buf.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn raw(mut self, b: &[u8]) -> Out {
        self.buf.extend_from_slice(b);
        self
    }

    pub fn bytes(mut self, b: &[u8]) -> Out {
        write_uv(&mut self.buf, b.len() as u64);
        self.buf.extend_from_slice(b);
        self
    }

    pub fn str(self, s: &str) -> Out {
        self.bytes(s.as_bytes())
    }

    /// This body as a control frame of `kind`.
    pub fn control(self, kind: u64) -> Vec<u8> {
        frame(control(kind), &self.buf)
    }

    /// `b` appended as it is.
    pub fn extend(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    /// A whole frame appended: `head`, then `body`'s bytes as the payload.
    pub fn frame(&mut self, head: u64, body: &Out) {
        write_uv(&mut self.buf, head);
        write_uv(&mut self.buf, body.buf.len() as u64);
        self.buf.extend_from_slice(&body.buf);
    }

    /// A DATA frame for `channel` appended.
    pub fn data(&mut self, channel: i32, b: &[u8]) {
        write_uv(&mut self.buf, data_head(channel));
        write_uv(&mut self.buf, b.len() as u64);
        self.buf.extend_from_slice(b);
    }

    /// Every DATA frame for `channel` taken out, the other frames kept in order; the bytes it took out.
    pub fn drop_data(&mut self, channel: i32) -> usize {
        let head = data_head(channel);
        let size = self.buf.len();
        let mut from = 0;
        let mut to = 0;
        while from < size {
            let start = from;
            let h = uv_at(&self.buf, &mut from);
            let length = uv_at(&self.buf, &mut from);
            from += length as usize;
            if h != head {
                self.buf.copy_within(start..from, to);
                to += from - start;
            }
        }
        self.buf.truncate(to);
        size - to
    }
}

/// The varint at `at` of whole frames this side wrote, and `at` moved past it.
fn uv_at(buf: &[u8], at: &mut usize) -> u64 {
    let mut v: u64 = 0;
    let mut shift = 0;
    loop {
        let c = buf[*at];
        *at += 1;
        v |= u64::from(c & 0x7F) << shift;
        if c & 0x80 == 0 {
            return v;
        }
        shift += 7;
    }
}

/// A control frame's head.
pub fn control(kind: u64) -> u64 {
    kind << 1 | 1
}

/// A DATA frame's head.
pub fn data_head(channel: i32) -> u64 {
    (channel as i64 as u64) << 1
}

/// A whole frame: head, length, payload.
pub fn frame(head: u64, payload: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(payload.len() + 10);
    write_uv(&mut f, head);
    write_uv(&mut f, payload.len() as u64);
    f.extend_from_slice(payload);
    f
}

pub fn write_uv(out: &mut Vec<u8>, mut v: u64) {
    while v & !0x7F != 0 {
        out.push(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
    out.push(v as u8);
}

pub type P<T> = Result<T, String>;

/// `b` as UTF-8, each malformed sequence one U+FFFD, the sequence's length the JDK's decoder's: a lead with fewer
/// continuation bytes than it asks for is replaced with the ones it has, an overlong or surrogate form of three
/// bytes or a form past U+10FFFF as far as it is well formed.
fn utf8(b: &[u8]) -> String {
    const REPLACEMENT: char = '\u{FFFD}';
    let continues = |x: u8| x & 0xc0 == 0x80;
    let bad_second_of_3 = |b1: u8, b2: u8| (b1 == 0xe0 && b2 & 0xe0 == 0x80) || !continues(b2);
    let bad_second_of_4 = |b1: u8, b2: u8| {
        (b1 == 0xf0 && !(0x90..=0xbf).contains(&b2)) || (b1 == 0xf4 && b2 & 0xf0 != 0x80) || !continues(b2)
    };
    let mut out = String::with_capacity(b.len());
    let mut at = 0;
    while at < b.len() {
        let b1 = b[at];
        let left = b.len() - at - 1;
        match b1 {
            0x00..=0x7f => {
                out.push(b1 as char);
                at += 1;
            }
            0xc2..=0xdf => {
                if left >= 1 && continues(b[at + 1]) {
                    out.push(char::from_u32(u32::from(b1 & 0x1f) << 6 | u32::from(b[at + 1] & 0x3f)).unwrap());
                    at += 2;
                } else {
                    out.push(REPLACEMENT);
                    at += 1;
                }
            }
            0xe0..=0xef => {
                if left >= 2 {
                    let (b2, b3) = (b[at + 1], b[at + 2]);
                    if bad_second_of_3(b1, b2) || !continues(b3) {
                        out.push(REPLACEMENT);
                        at += if bad_second_of_3(b1, b2) { 1 } else { 2 };
                    } else {
                        let c = u32::from(b1 & 0x0f) << 12 | u32::from(b2 & 0x3f) << 6 | u32::from(b3 & 0x3f);
                        // A surrogate, three bytes of it, is one replacement.
                        out.push(char::from_u32(c).unwrap_or(REPLACEMENT));
                        at += 3;
                    }
                } else {
                    out.push(REPLACEMENT);
                    if left == 1 && bad_second_of_3(b1, b[at + 1]) {
                        at += 1;
                    } else {
                        break;
                    }
                }
            }
            0xf0..=0xf7 => {
                if left >= 3 {
                    let (b2, b3, b4) = (b[at + 1], b[at + 2], b[at + 3]);
                    let c = u32::from(b1 & 0x07) << 18
                        | u32::from(b2 & 0x3f) << 12
                        | u32::from(b3 & 0x3f) << 6
                        | u32::from(b4 & 0x3f);
                    let formed = continues(b2) && continues(b3) && continues(b4);
                    if formed && (0x1_0000..=0x10_ffff).contains(&c) {
                        out.push(char::from_u32(c).unwrap());
                        at += 4;
                    } else {
                        out.push(REPLACEMENT);
                        at += if b1 > 0xf4 || bad_second_of_4(b1, b2) {
                            1
                        } else if !continues(b3) {
                            2
                        } else {
                            3
                        };
                    }
                } else {
                    out.push(REPLACEMENT);
                    if b1 > 0xf4 || (left >= 1 && bad_second_of_4(b1, b[at + 1])) {
                        at += 1;
                    } else if left == 2 && !continues(b[at + 2]) {
                        at += 2;
                    } else {
                        break;
                    }
                }
            }
            _ => {
                out.push(REPLACEMENT);
                at += 1;
            }
        }
    }
    out
}

/// A payload read in order; any read past its end fails.
pub struct In<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> In<'a> {
    pub fn new(b: &'a [u8]) -> In<'a> {
        In { b, at: 0 }
    }

    pub fn more(&self) -> bool {
        self.at < self.b.len()
    }

    pub fn remaining(&self) -> usize {
        self.b.len() - self.at
    }

    pub fn u8(&mut self) -> Result<u8, ProtocolError> {
        if self.at >= self.b.len() {
            return Err(ProtocolError::new(PROTOCOL_ERROR, "a frame ends early"));
        }
        self.at += 1;
        Ok(self.b[self.at - 1])
    }

    pub fn uv(&mut self) -> Result<u64, ProtocolError> {
        let mut v: u64 = 0;
        let mut shift = 0;
        while shift < 64 {
            let c = u64::from(self.u8()?);
            v |= (c & 0x7F) << shift;
            if c & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
        }
        Err(ProtocolError::new(PROTOCOL_ERROR, "a varint past 64 bits"))
    }

    /// A varint of at most `max`.
    pub fn uv_int(&mut self, max: i32) -> Result<i32, ProtocolError> {
        let v = self.uv()? as i64;
        if v < 0 || v > i64::from(max) {
            return Err(ProtocolError::new(PROTOCOL_ERROR, format!("a value past {max}: {v}")));
        }
        Ok(v as i32)
    }

    pub fn i64(&mut self) -> Result<i64, ProtocolError> {
        let mut v: i64 = 0;
        for _ in 0..8 {
            v = v << 8 | i64::from(self.u8()?);
        }
        Ok(v)
    }

    /// A length of at most `max`, then that many bytes.
    pub fn bytes(&mut self, max: i32) -> Result<Vec<u8>, ProtocolError> {
        let n = self.uv_int(max)? as usize;
        if self.b.len() - self.at < n {
            return Err(ProtocolError::new(PROTOCOL_ERROR, "a frame ends early"));
        }
        self.at += n;
        Ok(self.b[self.at - n..self.at].to_vec())
    }

    /// [`In::bytes`] as UTF-8, what is malformed replaced as the JDK's decoder replaces it.
    pub fn str(&mut self, max: i32) -> Result<String, ProtocolError> {
        Ok(utf8(&self.bytes(max)?))
    }

    /// What is left of the payload, taken whole.
    pub fn rest(&mut self) -> Vec<u8> {
        let out = self.b[self.at..].to_vec();
        self.at = self.b.len();
        out
    }
}

/// One whole frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub head: u64,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn data(&self) -> bool {
        self.head & 1 == 0
    }

    pub fn channel(&self) -> i32 {
        (self.head >> 1) as i32
    }

    /// A control frame's type.
    pub fn kind(&self) -> u64 {
        self.head >> 1
    }

    /// A control frame's type as the world reads it, in 32 bits.
    pub fn kind_int(&self) -> i32 {
        (self.head >> 1) as i32
    }
}

/// Why [`read`] gave no frame.
#[derive(Debug)]
pub enum ReadError {
    /// A malformed frame.
    Protocol(ProtocolError),
    /// The stream ended inside a frame.
    Eof,
    /// A length no payload has.
    Length,
    Io(std::io::Error),
}

/// As the world's log names it.
impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Protocol(e) => write!(f, "fastrsc.server.net.BotWire$ProtocolException: {}", e.message),
            ReadError::Eof => f.write_str("java.io.EOFException: the stream ended inside a frame"),
            ReadError::Length => f.write_str("java.lang.IllegalArgumentException: len < 0"),
            ReadError::Io(e) => write!(f, "java.io.IOException: {e}"),
        }
    }
}

impl From<ProtocolError> for ReadError {
    fn from(e: ProtocolError) -> ReadError {
        ReadError::Protocol(e)
    }
}

/// One byte of `input`; none at its end.
fn byte(input: &mut dyn Read) -> Result<Option<u8>, ReadError> {
    let mut one = [0u8; 1];
    loop {
        match input.read(&mut one) {
            Ok(0) => return Ok(None),
            Ok(_) => return Ok(Some(one[0])),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(ReadError::Io(e)),
        }
    }
}

fn next(input: &mut dyn Read) -> Result<u8, ReadError> {
    byte(input)?.ok_or(ReadError::Eof)
}

fn varint(input: &mut dyn Read, first: u8) -> Result<u64, ReadError> {
    let mut v = u64::from(first & 0x7F);
    let mut c = first;
    let mut shift = 7;
    while c & 0x80 != 0 {
        if shift >= 64 {
            return Err(ProtocolError::new(PROTOCOL_ERROR, "a varint past 64 bits").into());
        }
        c = next(input)?;
        v |= u64::from(c & 0x7F) << shift;
        shift += 7;
    }
    Ok(v)
}

/// The next frame of `input`, a blocking stream; none at a clean end of the stream. The head and the length are held
/// to their bounds as signed numbers, as the world reads them: one with its top bit set is under every bound.
pub fn read(input: &mut dyn Read, max_frame: usize) -> Result<Option<Frame>, ReadError> {
    let Some(first) = byte(input)? else {
        return Ok(None);
    };
    let head = varint(input, first)?;
    let first = next(input)?;
    let length = varint(input, first)? as i64;
    if length > max_frame as i64 {
        return Err(ProtocolError::new(TOO_LONG, format!("a frame of {length} bytes, past {max_frame}")).into());
    }
    if head as i64 > i64::from(i32::MAX) {
        return Err(ProtocolError::new(PROTOCOL_ERROR, format!("a head past any channel: {}", head as i64)).into());
    }
    let n = length as i32;
    if n < 0 {
        return Err(ReadError::Length);
    }
    let mut payload = Vec::new();
    loop {
        match input.take(n as u64 - payload.len() as u64).read_to_end(&mut payload) {
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(ReadError::Io(e)),
        }
    }
    if (payload.len() as i64) < length {
        return Err(ReadError::Eof);
    }
    Ok(Some(Frame { head, payload }))
}

/// Splits a byte stream into frames as it arrives, in pieces of any size.
pub struct Reader {
    buf: Vec<u8>,
    start: usize,
    max_frame: usize,
    paused: bool,
}

impl Reader {
    pub fn new(max_frame: usize) -> Reader {
        Reader { buf: Vec::new(), start: 0, max_frame, paused: false }
    }

    /// Takes `input` and hands every frame it completes to `out`.
    pub fn feed(&mut self, input: &[u8], out: &mut dyn FnMut(Frame, &mut Reader) -> P<()>) -> P<()> {
        if self.start > 0 && self.start == self.buf.len() {
            self.buf.clear();
            self.start = 0;
        }
        self.buf.extend_from_slice(input);
        loop {
            let at = self.start;
            let Some((head, at)) = self.read_uv(at)? else { break };
            let Some((length, at)) = self.read_uv(at)? else { break };
            if length > self.max_frame as u64 {
                return Err(format!("frame of {} bytes, past {}", length as i64, self.max_frame));
            }
            let len = length as usize;
            if self.buf.len() - at < len {
                break;
            }
            let payload = self.buf[at..at + len].to_vec();
            self.start = at + len;
            out(Frame { head, payload }, self)?;
            if self.paused {
                break;
            }
        }
        if self.start > 0 && !self.paused {
            self.buf.drain(..self.start);
            self.start = 0;
        }
        if self.buf.is_empty() && self.buf.capacity() > 65536 {
            self.buf = Vec::new();
        }
        Ok(())
    }

    /// Stops the feed under way after the frame it is handing out: the bytes after it are not this stream's.
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// The bytes fed but not yet framed, taken out.
    pub fn take_rest(&mut self) -> Vec<u8> {
        let rest = self.buf[self.start..].to_vec();
        self.buf.clear();
        self.start = 0;
        self.paused = false;
        rest
    }

    fn read_uv(&self, mut at: usize) -> P<Option<(u64, usize)>> {
        let mut v: u64 = 0;
        let mut shift = 0;
        while shift < 64 {
            if at >= self.buf.len() {
                return Ok(None);
            }
            let x = u64::from(self.buf[at]);
            at += 1;
            v |= (x & 0x7F) << shift;
            if x & 0x80 == 0 {
                return Ok(Some((v, at)));
            }
            shift += 7;
        }
        Err("varint too long".into())
    }
}
