//! The fastrsc bot transport's wire, protocol 2 (bot-link's `Wire`): a preamble, then frames of a varint head, a varint
//! length and that many bytes. An even head is DATA for channel `head >> 1`; an odd head a control frame of type
//! `head >> 1`.

pub const PROTOCOL: u8 = 2;
pub const SUBPROTOCOL: &str = "fastrsc-bot.1";
pub const MAX_FRAME: usize = 1 << 20;
pub const ZSTD: u64 = 1;
pub const ZSTD_WINDOW_LOG: u8 = 20;
pub const MAX_WS_MESSAGE: usize = 65536;
pub const REATTACH_ONLY: u64 = 1;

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
/// The server's answer, at once, to a BATCH of this side's that asks for one, with its number.
pub const ACK: u64 = 10;
/// BATCH's flags, an optional `uv` after its number: answer it with ACK.
pub const ACK_WANTED: u64 = 1;

pub const CLOSED_ANSWER: u8 = 1;
pub const CLOSED_LINK_RULES: u8 = 2;
pub const CLOSED_TAKEN_OVER: u8 = 3;

pub const ERROR_UNSUPPORTED: i64 = 2;
pub const ERROR_PROTOCOL: u64 = 3;
pub const ERROR_SESSION_REJECTED: i64 = 11;

pub fn preamble() -> [u8; 5] {
    [b'F', b'R', b'B', b'T', PROTOCOL]
}

/// A frame builder.
#[derive(Default)]
pub struct Out {
    body: Vec<u8>,
}

impl Out {
    pub fn new() -> Out {
        Out { body: Vec::with_capacity(64) }
    }
    pub fn uv(mut self, v: u64) -> Out {
        write_uv(&mut self.body, v);
        self
    }
    pub fn u8(mut self, v: u8) -> Out {
        self.body.push(v);
        self
    }
    pub fn i64(mut self, v: i64) -> Out {
        self.body.extend_from_slice(&v.to_be_bytes());
        self
    }
    pub fn str(self, s: &str) -> Out {
        self.bytes(s.as_bytes())
    }
    pub fn bytes(mut self, b: &[u8]) -> Out {
        write_uv(&mut self.body, b.len() as u64);
        self.body.extend_from_slice(b);
        self
    }
    /// This body as a control frame of `kind`.
    pub fn control(self, kind: u64) -> Vec<u8> {
        frame(kind * 2 + 1, &self.body)
    }
}

/// A whole frame: head, length, payload.
pub fn frame(head: u64, payload: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(payload.len() + 10);
    write_uv(&mut f, head);
    write_uv(&mut f, payload.len() as u64);
    f.extend_from_slice(payload);
    f
}

pub fn data_head(channel: i32) -> u64 {
    (channel as u64) << 1
}

pub fn write_uv(out: &mut Vec<u8>, mut v: u64) {
    while v & !0x7F != 0 {
        out.push(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Reads one frame's fields from a payload, in order; any read past the end fails.
pub struct In<'a> {
    b: &'a [u8],
    at: usize,
}

pub type P<T> = Result<T, String>;

impl<'a> In<'a> {
    pub fn new(b: &'a [u8]) -> In<'a> {
        In { b, at: 0 }
    }
    pub fn uv(&mut self) -> P<u64> {
        let mut v: u64 = 0;
        let mut shift = 0;
        while shift < 64 {
            let x = self.u8()? as u64;
            v |= (x & 0x7F) << shift;
            if x & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
        }
        Err("varint too long".into())
    }
    pub fn uv_int(&mut self) -> P<i32> {
        let v = self.uv()?;
        if v > i32::MAX as u64 {
            return Err(format!("varint {} out of range", v as i64));
        }
        Ok(v as i32)
    }
    pub fn u8(&mut self) -> P<u8> {
        if self.at >= self.b.len() {
            return Err("frame ends early".into());
        }
        self.at += 1;
        Ok(self.b[self.at - 1])
    }
    pub fn i64(&mut self) -> P<i64> {
        let mut v: i64 = 0;
        for _ in 0..8 {
            v = v << 8 | self.u8()? as i64;
        }
        Ok(v)
    }
    pub fn bytes(&mut self) -> P<Vec<u8>> {
        let n = self.uv_int()? as usize;
        if n > self.b.len() - self.at {
            return Err("field longer than its frame".into());
        }
        self.at += n;
        Ok(self.b[self.at - n..self.at].to_vec())
    }
    pub fn str(&mut self) -> P<String> {
        Ok(String::from_utf8_lossy(&self.bytes()?).into_owned())
    }
    pub fn remaining(&self) -> usize {
        self.b.len() - self.at
    }
}

/// One whole frame.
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
    pub fn kind(&self) -> u64 {
        self.head >> 1
    }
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
            let x = self.buf[at] as u64;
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
