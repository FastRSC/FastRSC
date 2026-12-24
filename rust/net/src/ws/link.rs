//! The frames after the upgrade. A link is fed what its socket read and appends what is to be written: the control
//! frames it answers, the stream's bytes as one binary frame a flush. Once a Close has gone either way no data frame is
//! sent, and data read is dropped (RFC 6455 §5.5.1); the connection ends once both Closes have gone, or
//! [`super::CLOSE_WAIT`] after this side's.

use super::deflate::Deflate;
use super::{INVALID_PAYLOAD, MAX_LENGTH, PROTOCOL_ERROR, TOO_BIG, UNSUPPORTED_DATA, transport_link};
use fastrsc_java::string as jstr;

const CONTINUATION: u8 = 0;
const TEXT: u8 = 1;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// The most of the writer's buffer always kept from one flush to the next: a tick's frames, not a backlog's. A larger
/// one is kept while the flush before needed a quarter of it, a link's steady load: one past this every tick (a bot
/// link's batch) is held without growing the buffer again.
pub const HELD_KEPT: usize = 64 * 1024;
const HELD_FIRST: usize = 4096;
/// A frame's header room: 2 bytes, 4 with a 16-bit length, 10 with a 64-bit one.
const HEAD: usize = 10;

/// What a link does after bytes it was fed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flow {
    /// It reads on.
    More,
    /// The connection is to end, once what the link appended to write has gone: a Close has gone this side's way where
    /// the RFC asks for one.
    End,
}

/// What a close the server asked for comes to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asked {
    /// The peer's Close was read already: the connection ends now.
    EndNow,
    /// The connection ends once the peer's Close is read, or [`super::CLOSE_WAIT`] from now.
    Wait,
}

/// The header of an unmasked, final frame of `length` bytes.
fn header(out: &mut Vec<u8>, first: u8, length: usize) {
    out.push(first);
    if length < 126 {
        out.push(length as u8);
    } else if length < 65536 {
        out.push(126);
        out.extend_from_slice(&(length as u16).to_be_bytes());
    } else {
        out.push(127);
        out.extend_from_slice(&(length as u64).to_be_bytes());
    }
}

/// One unmasked, final binary frame: `head`, then `body`, whole, as the server sends a message.
pub fn binary(head: &[u8], body: &[u8]) -> Vec<u8> {
    let n = head.len() + body.len();
    let mut b = Vec::with_capacity(HEAD + n);
    header(&mut b, 0x80 | BINARY, n);
    b.extend_from_slice(head);
    b.extend_from_slice(body);
    b
}

pub struct Link {
    deflate: Option<Deflate>,
    /// A bot link: text is refused, and a frame past the limit closes with 1009.
    bot: bool,
    /// What was fed and is not yet a whole frame, from `at`.
    buf: Vec<u8>,
    at: usize,
    /// What the writer holds until its flush; a backlog's buffer is let go once it has gone, not kept for good.
    held: Vec<u8>,
    held_capacity: usize,
    /// The size of the last flush's frame, before compression.
    last_flush: usize,
    /// The opcode of the message whose fragments are being read; 0 between messages.
    message: u8,
    message_compressed: bool,
    /// A fragmented text message so far.
    text: Option<Vec<u8>>,
    close_sent: bool,
    close_read: bool,
    ended: bool,
}

impl Link {
    /// A link of the terms a handshake settled.
    pub fn new(deflate: Option<Deflate>, subprotocol: Option<&str>) -> Link {
        Link {
            deflate,
            bot: transport_link(subprotocol),
            buf: Vec::new(),
            at: 0,
            held: Vec::with_capacity(HELD_FIRST),
            held_capacity: HELD_FIRST,
            last_flush: 0,
            message: 0,
            message_compressed: false,
            text: None,
            close_sent: false,
            close_read: false,
            ended: false,
        }
    }

    /// A link of a route's ([`super::handshake::Route`]), held to a bot link's rules whatever its subprotocol.
    pub fn strict(deflate: Option<Deflate>) -> Link {
        Link { bot: true, ..Link::new(deflate, None) }
    }

    /// Whether this side's Close has gone.
    pub fn close_sent(&self) -> bool {
        self.close_sent
    }

    /// The capacity of the writer's buffer; for a test.
    pub fn held_capacity(&self) -> usize {
        self.held_capacity
    }

    /// Takes what the socket read: binary payloads onto `stream`, the frames that answer control frames and text onto
    /// `wire`.
    pub fn feed(&mut self, input: &[u8], stream: &mut Vec<u8>, wire: &mut Vec<u8>) -> Flow {
        if self.ended {
            return Flow::End;
        }
        if self.at > 0 && self.at == self.buf.len() {
            self.buf.clear();
            self.at = 0;
        }
        self.buf.extend_from_slice(input);
        let flow = self.frames(stream, wire);
        if flow == Flow::End {
            self.ended = true;
            self.buf = Vec::new();
            self.at = 0;
            // The reader's end: the compression's memory freed, its permit given back.
            self.deflate = None;
        } else if self.at > 0 {
            self.buf.drain(..self.at);
            self.at = 0;
        }
        flow
    }

    fn frames(&mut self, stream: &mut Vec<u8>, wire: &mut Vec<u8>) -> Flow {
        loop {
            let b = &self.buf[self.at..];
            if b.len() < 2 {
                return Flow::More;
            }
            let (b0, b1) = (b[0], b[1]);
            let fin = b0 & 0x80 != 0;
            let rsv = (b0 >> 4) & 7;
            let opcode = b0 & 0x0F;
            let masked = b1 & 0x80 != 0;
            let (length, head) = match b1 & 0x7F {
                126 if b.len() < 4 => return Flow::More,
                126 => (i64::from(u16::from_be_bytes([b[2], b[3]])), 4),
                127 if b.len() < 10 => return Flow::More,
                127 => (i64::from_be_bytes([b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9]]), 10),
                n => (i64::from(n), 2),
            };
            let control = opcode >= 8;
            let compressed = rsv & 4 != 0;
            let per_frame = self.deflate.as_ref().map(|d| d.per_frame);
            // WebSocket08FrameDecoder's protocol violations, each answered with a close of 1002; and RFC 6455 §5.4's
            // and RFC 7692 §6.1's for a fragmented message: a continuation with no message begun, a new message
            // before the last ended, RSV1 past a permessage-deflate message's first frame.
            if !masked
                || rsv & 3 != 0
                || compressed && (per_frame.is_none() || control || opcode == CONTINUATION && per_frame == Some(false))
                || control && (!fin || length > 125)
                || opcode > 2 && opcode < 8
                || opcode > 10
                || length < 0
                || opcode == CONTINUATION && self.message == 0
                || (opcode == BINARY || opcode == TEXT) && self.message != 0
            {
                return self.fail(PROTOCOL_ERROR, wire);
            }
            if length > MAX_LENGTH as i64 {
                return self.fail(if self.bot { TOO_BIG } else { PROTOCOL_ERROR }, wire);
            }
            let length = length as usize;
            if b.len() < head + 4 + length {
                return Flow::More;
            }
            let mask = [b[head], b[head + 1], b[head + 2], b[head + 3]];
            let mut payload = b[head + 4..head + 4 + length].to_vec();
            self.at += head + 4 + length;
            for (i, p) in payload.iter_mut().enumerate() {
                *p ^= mask[i & 3];
            }
            if control {
                if opcode == CLOSE {
                    return self.close_read(&payload, wire);
                }
                if opcode == PING && !self.close_sent {
                    self.send_frame(PONG, &payload, wire);
                }
                continue;
            }
            if opcode != CONTINUATION {
                self.message = opcode;
                self.message_compressed = compressed;
            }
            let kind = self.message;
            if fin {
                self.message = 0;
            }
            if let Some(d) = self.deflate.as_mut()
                && if d.per_frame { compressed } else { self.message_compressed }
            {
                let last = d.per_frame || fin;
                match d.decompress(&payload, last) {
                    Some(p) => payload = p,
                    // No Close answers bytes that are no deflate stream, or a message inflated past the bound.
                    None => return Flow::End,
                }
            }
            if self.close_sent {
                continue;
            }
            if kind == BINARY {
                stream.extend_from_slice(&payload);
                continue;
            }
            if self.bot {
                return self.fail(UNSUPPORTED_DATA, wire);
            }
            let text = self.text.get_or_insert_with(Vec::new);
            text.extend_from_slice(&payload);
            if text.len() > MAX_LENGTH {
                return self.fail(PROTOCOL_ERROR, wire);
            }
            if !fin {
                continue;
            }
            let whole = self.text.take().unwrap_or_default();
            // Utf8FrameValidator: an invalid text frame closes with 1007.
            let Ok(t) = std::str::from_utf8(&whole) else {
                return self.fail(INVALID_PAYLOAD, wire);
            };
            // WebSocketFrameHandler.java:28-31: the text sent back upper-cased.
            let upper = jstr::to_upper_case(t);
            self.send_frame(TEXT, upper.as_bytes(), wire);
        }
    }

    /// The peer's Close: its body checked as WebSocket08FrameDecoder checks it (no lone byte; no status under 1000, of
    /// 1004 to 1006 or of 1012 to 2999; a reason in UTF-8), a bad one closed with 1002; a good one echoed, as the
    /// handshaker echoes it, unless this side's went first. The connection then ends.
    fn close_read(&mut self, payload: &[u8], wire: &mut Vec<u8>) -> Flow {
        self.close_read = true;
        if payload.len() == 1 {
            return self.fail(PROTOCOL_ERROR, wire);
        }
        if payload.len() >= 2 {
            let status = u16::from_be_bytes([payload[0], payload[1]]);
            if status <= 999 || (1004..=1006).contains(&status) || (1012..=2999).contains(&status) {
                return self.fail(PROTOCOL_ERROR, wire);
            }
            if std::str::from_utf8(&payload[2..]).is_err() {
                // RFC 6455 §7.4.1's 1007 on a bot link; WebSocket08FrameDecoder's protocol violation else.
                return self.fail(if self.bot { INVALID_PAYLOAD } else { PROTOCOL_ERROR }, wire);
            }
        }
        if !self.close_sent {
            self.close_sent = true;
            self.send_frame(CLOSE, payload, wire);
        }
        Flow::End
    }

    /// Closes with `status` for what the peer sent, and ends the stream.
    fn fail(&mut self, status: u16, wire: &mut Vec<u8>) -> Flow {
        if !self.close_sent {
            self.close_sent = true;
            self.send_frame(CLOSE, &status.to_be_bytes(), wire);
        }
        Flow::End
    }

    /// One unmasked, final frame, a data frame compressed when the handshake settled it. Messages are compressed in
    /// the order they go on the wire: the peer inflates them in that order.
    fn send_frame(&mut self, opcode: u8, payload: &[u8], wire: &mut Vec<u8>) {
        let compressed = match self.deflate.as_mut() {
            Some(d) if opcode < 8 && !payload.is_empty() => d.compress(payload),
            _ => None,
        };
        match compressed {
            Some(c) => {
                header(wire, 0x80 | 0x40 | opcode, c.len());
                wire.extend_from_slice(&c);
            }
            None => {
                header(wire, 0x80 | opcode, payload.len());
                wire.extend_from_slice(payload);
            }
        }
    }

    /// What is held, then `payload` as a binary frame of its own, onto `wire`; nothing once this side's Close has gone.
    pub fn message(&mut self, payload: &[u8], wire: &mut Vec<u8>) {
        self.flush(wire);
        if !self.close_sent && !payload.is_empty() {
            self.send_frame(BINARY, payload, wire);
        }
    }

    /// What is held, then the head of a binary frame of `length` bytes, onto `wire`, for the caller to send the
    /// payload after it as it is; false, nothing written, when the payload would be compressed or this side's Close
    /// has gone: [`Link::message`] sends it then.
    pub fn head(&mut self, length: usize, wire: &mut Vec<u8>) -> bool {
        if self.close_sent || length == 0 || self.deflate.as_ref().is_some_and(|d| !d.stopped()) {
            return false;
        }
        self.flush(wire);
        header(wire, 0x80 | BINARY, length);
        true
    }

    /// Bytes to send, held until [`Link::flush`].
    pub fn write(&mut self, b: &[u8]) {
        let end = self.held.len() + b.len();
        if end > self.held_capacity {
            self.held_capacity = std::cmp::max((self.held_capacity + HEAD) * 2, HEAD + end) - HEAD;
            self.held.reserve_exact(self.held_capacity - self.held.len());
        }
        self.held.extend_from_slice(b);
    }

    /// What is held as one binary frame onto `wire`; nothing once this side's Close has gone.
    pub fn flush(&mut self, wire: &mut Vec<u8>) {
        let size = self.held.len();
        if size == 0 {
            return;
        }
        let held = std::mem::take(&mut self.held);
        if !self.close_sent {
            self.send_frame(BINARY, &held, wire);
        }
        if self.held_capacity > std::cmp::max(HELD_KEPT, 4 * self.last_flush) {
            self.held = Vec::with_capacity(HELD_FIRST);
            self.held_capacity = HELD_FIRST;
        } else {
            self.held = held;
            self.held.clear();
        }
        self.last_flush = size;
    }

    /// Sends what is written from now uncompressed by the wire, for a stream compressed already, and lets the wire's
    /// compressor go.
    pub fn stop_deflating(&mut self) {
        if let Some(d) = self.deflate.as_mut() {
            d.stop_compressing();
        }
    }

    /// Ends the stream for a close the server asked for: a Close of `status` (RFC 6455 §7.4.1) onto `wire`, unless one
    /// has gone, what is written after it dropped.
    pub fn close(&mut self, status: u16, wire: &mut Vec<u8>) -> Asked {
        if self.close_read || self.ended {
            return Asked::EndNow;
        }
        if !self.close_sent {
            self.close_sent = true;
            self.send_frame(CLOSE, &status.to_be_bytes(), wire);
        }
        Asked::Wait
    }
}
