//! Upstream's `RSCProtocolDecoder` over the bytes of one connection as they arrive (prelogin `FrameReader`): a connection
//! not known yet, a custom client's, an ISAAC family's, and the families without ISAAC. Bytes consumed without producing
//! a packet count towards the next packet's wire bytes.

use super::families::OpcodeCheck;
use super::isaac::Isaac;

const LOGIN: i32 = 0;
const REGISTER_ACCOUNT: i32 = 2;
const RELOGIN: i32 = 19;

/// The most bytes any framing's frame takes: a u16 length and up to 65535 after it.
pub const MAX_FRAME: usize = 2 + 0xFFFF;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Client {
    Unknown,
    Custom,
    Authentic,
}

/// A family's framing once its player joins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Framing {
    Custom,
    Isaac,
    Clear,
    U16,
}

/// How a frame was framed on the wire.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Head {
    One,
    Two,
    U16,
}

/// One frame read: its opcode, payload, upstream's `Packet.getLength`, the wire bytes it took and its head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub opcode: i32,
    pub payload: Vec<u8>,
    pub length: i32,
    pub wire_bytes: usize,
    pub head: Head,
}

struct Read {
    opcode: i32,
    payload: Vec<u8>,
    length: i32,
    head: Head,
}

pub struct FrameReader {
    buf: Vec<u8>,
    start: usize,
    end: usize,
    unattributed: usize,
    client: Client,
    installed: Option<(Framing, Option<Isaac>, Option<OpcodeCheck>)>,
    isaac: Option<Isaac>,
    check: Option<OpcodeCheck>,
    framing: Option<Framing>,
    broken: bool,
    stalled: bool,
}

impl Default for FrameReader {
    fn default() -> Self {
        FrameReader::new()
    }
}

impl FrameReader {
    pub fn new() -> FrameReader {
        FrameReader {
            buf: Vec::new(),
            start: 0,
            end: 0,
            unattributed: 0,
            client: Client::Unknown,
            installed: None,
            isaac: None,
            check: None,
            framing: None,
            broken: false,
            stalled: false,
        }
    }

    /// Takes `input` and hands every frame it completes to `out`, which may install a framing before the next.
    pub fn feed(&mut self, input: &[u8], out: &mut dyn FnMut(&mut FrameReader, Frame)) {
        if self.stalled {
            return;
        }
        let n = input.len();
        if self.end + n > self.buf.len() {
            let live = self.end - self.start;
            if live + n > self.buf.len() {
                let mut grown = vec![0u8; std::cmp::max(std::cmp::max(self.buf.len() * 2, 4096), live + n)];
                grown[..live].copy_from_slice(&self.buf[self.start..self.end]);
                self.buf = grown;
            } else {
                self.buf.copy_within(self.start..self.end, 0);
            }
            self.end = live;
            self.start = 0;
        }
        self.buf[self.end..self.end + n].copy_from_slice(input);
        self.end += n;
        while !self.broken {
            let before = self.start;
            let f = self.decode_one();
            self.unattributed += self.start - before;
            if let Some(f) = f {
                let wire = self.unattributed;
                self.unattributed = 0;
                out(
                    self,
                    Frame { opcode: f.opcode, payload: f.payload, length: f.length, wire_bytes: wire, head: f.head },
                );
                if self.stalled {
                    return;
                }
            } else if self.start == before {
                // A zero-length head with more than MAX_FRAME bytes behind it stalls the reader and frees what it holds,
                // a deliberate deviation (design §2, U5).
                if self.readable() > MAX_FRAME && self.zero_length_head() {
                    self.stalled = true;
                    self.buf = Vec::new();
                    self.start = 0;
                    self.end = 0;
                }
                return;
            }
        }
    }

    pub fn stalled(&self) -> bool {
        self.stalled
    }

    pub fn broken(&self) -> bool {
        self.broken
    }

    fn zero_length_head(&self) -> bool {
        let b0 = self.u8(self.start);
        let b1 = self.u8(self.start + 1);
        if b0 == 0 && b1 == 0 {
            return true;
        }
        let authentic = matches!(self.framing, Some(Framing::Isaac) | Some(Framing::Clear));
        authentic && (b0 == 0 || b0 == 160 && b1 == 0)
    }

    /// An ISAAC family's inbound cipher and check, taken up before the next frame.
    pub fn authentic(&mut self, isaac: Isaac, check: Option<OpcodeCheck>) {
        self.installed = Some((Framing::Isaac, Some(isaac), check));
    }

    /// A family without ISAAC, taken up before the next frame.
    pub fn plain(&mut self, framing: Framing) {
        self.installed = Some((framing, None, None));
    }

    pub fn mark_custom(&mut self) {
        self.client = Client::Custom;
    }

    pub fn discard_partial(&mut self) {
        self.start = 0;
        self.end = 0;
        self.unattributed = 0;
    }

    /// The connection's `authenticClient` as it stands.
    pub fn client(&self) -> Client {
        if self.installed.is_some() || self.framing.is_some() { Client::Authentic } else { self.client }
    }

    fn readable(&self) -> usize {
        self.end - self.start
    }

    fn u8(&self, at: usize) -> i32 {
        self.buf[at] as i32
    }

    fn decode_one(&mut self) -> Option<Read> {
        if self.framing.is_none() {
            if let Some((framing, isaac, check)) = self.installed.take() {
                self.framing = Some(framing);
                self.isaac = isaac;
                self.check = check;
                self.client = Client::Authentic;
            }
        }
        match self.client {
            Client::Unknown => self.unknown(),
            Client::Custom => self.custom(),
            Client::Authentic => match self.framing {
                Some(Framing::Clear) => self.clear(),
                Some(Framing::U16) => self.u16(),
                _ => self.authentic_frames(),
            },
        }
    }

    fn unknown(&mut self) -> Option<Read> {
        if self.readable() <= 2 {
            return None;
        }
        let mut at = self.start;
        let mut length = self.u8(at);
        at += 1;
        let mut length_length = 1;
        if length >= 160 {
            length = 256 * length - (40960 - self.u8(at));
            at += 1;
            length_length = 2;
        }
        let after = self.end as i64 - at as i64;
        if after >= length as i64 && length > 0 {
            return self.authentic_frame(at, length as usize, length_length, false);
        }
        if after <= 0 {
            return None;
        }
        let b_length = self.buf[at] as i8;
        at += 1;
        if b_length == 1 {
            self.client = Client::Custom;
            if at >= self.end {
                self.broken = true;
                return None;
            }
            let op = self.buf[at] as i8;
            at += 1;
            if op == 19 {
                self.start = at;
                return Some(Read { opcode: 19, payload: Vec::new(), length: 1, head: Head::U16 });
            }
            return None;
        }
        let login_length = (self.u8(self.start) << 8 | self.u8(self.start + 1)) as usize;
        if self.readable() - 2 < login_length || login_length == 0 {
            return None;
        }
        let opcode = self.u8(self.start + 2);
        let after_opcode = self.readable() as i64 - 3;
        if after_opcode >= 38 && opcode == LOGIN {
            self.client = Client::Custom;
        } else if after_opcode < 80 && opcode == REGISTER_ACCOUNT {
            self.client = Client::Custom;
        } else if opcode > 2 && opcode != RELOGIN {
            self.client = Client::Custom;
        }
        let payload = self.buf[self.start + 3..self.start + 2 + login_length].to_vec();
        self.start += 2 + login_length;
        let length = payload.len() as i32;
        Some(Read { opcode, payload, length, head: Head::U16 })
    }

    fn authentic_frames(&mut self) -> Option<Read> {
        if self.readable() < 2 {
            return None;
        }
        let mut at = self.start;
        let mut length = self.u8(at);
        at += 1;
        let mut length_length = 1;
        if length >= 160 {
            length = 256 * length - (40960 - self.u8(at));
            at += 1;
            length_length = 2;
        }
        if (self.end - at) as i64 >= length as i64 && length > 0 {
            return self.authentic_frame(at, length as usize, length_length, true);
        }
        None
    }

    fn clear(&mut self) -> Option<Read> {
        if self.readable() < 2 {
            return None;
        }
        let mut at = self.start;
        let mut length = self.u8(at);
        at += 1;
        let mut length_length = 1;
        if length >= 160 {
            length = 256 * length - (40960 - self.u8(at));
            at += 1;
            length_length = 2;
        }
        if ((self.end - at) as i64) < length as i64 || length <= 0 {
            return None;
        }
        let f = self.authentic_frame(at, length as usize, length_length, false)?;
        Some(Read { opcode: f.opcode, payload: f.payload, length, head: f.head })
    }

    fn u16(&mut self) -> Option<Read> {
        if self.readable() < 2 {
            return None;
        }
        let length = (self.u8(self.start) << 8 | self.u8(self.start + 1)) as usize;
        if self.readable() - 2 < length || length == 0 {
            return None;
        }
        let opcode = self.u8(self.start + 2);
        let payload = self.buf[self.start + 3..self.start + 2 + length].to_vec();
        self.start += 2 + length;
        let l = payload.len() as i32;
        Some(Read { opcode, payload, length: l, head: Head::U16 })
    }

    fn authentic_frame(&mut self, at: usize, length: usize, length_length: i32, ciphered: bool) -> Option<Read> {
        if length_length == 1 {
            let mut ordered = vec![0u8; length];
            ordered[..length - 1].copy_from_slice(&self.buf[at + 1..at + length]);
            ordered[length - 1] = self.buf[at];
            self.start = at + length;
            let sent = ordered[0] as i32;
            let payload = ordered[1..length].to_vec();
            if !ciphered {
                return Some(Read { opcode: sent, payload, length: length as i32, head: Head::One });
            }
            let isaac = self.isaac.as_mut().expect("an ISAAC framing has its cipher");
            for _ in 0..256 {
                let opcode = isaac.decode(sent);
                let valid = match &self.check {
                    Some(c) => c.possibly_valid(opcode, length as i32),
                    None => true,
                };
                if valid {
                    return Some(Read { opcode, payload, length: length as i32, head: Head::One });
                }
            }
            return None;
        }
        let sent = self.u8(at);
        let opcode =
            if ciphered { self.isaac.as_mut().expect("an ISAAC framing has its cipher").decode(sent) } else { sent };
        let payload = self.buf[at + 1..at + length].to_vec();
        self.start = at + length;
        let l = payload.len() as i32;
        Some(Read { opcode, payload, length: l, head: Head::Two })
    }

    fn custom(&mut self) -> Option<Read> {
        if self.readable() <= 2 {
            return None;
        }
        let length = (self.u8(self.start) << 8 | self.u8(self.start + 1)) as usize;
        if self.readable() - 2 < length || length == 0 {
            return None;
        }
        let opcode = self.u8(self.start + 2);
        let payload = self.buf[self.start + 3..self.start + 2 + length].to_vec();
        self.start += 2 + length;
        let l = payload.len() as i32;
        Some(Read { opcode, payload, length: l, head: Head::U16 })
    }
}
