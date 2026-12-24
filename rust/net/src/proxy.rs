//! The PROXY protocol's header, v1 (a text line) or v2 (binary), that a trusted proxy sends ahead of a game port's
//! stream to name the client it took the connection from (HAProxy's proxy-protocol.txt); [`crate::trusted`]'s game
//! port. It is read a byte at a time until it can no longer be one, so a stream that opens with none loses only the
//! bytes that told it apart, which [`Header::Absent`] hands back.

use crate::trusted;
use std::net::IpAddr;

const V1: &[u8] = b"PROXY ";
const V2: [u8; 12] = [0x0D, 0x0A, 0x0D, 0x0A, 0x00, 0x0D, 0x0A, 0x51, 0x55, 0x49, 0x54, 0x0A];
/// v1's longest line, CRLF included.
pub const V1_MAX: usize = 107;
/// The most of v2's addresses and TLVs taken; the protocol allows 65,535, no proxy in practice near it.
pub const V2_MAX: usize = 4096;

/// What a stream opened with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Header {
    /// A header naming the client.
    Proxied(IpAddr),
    /// A header that names none: v2's LOCAL (the proxy's own health check), v1's UNKNOWN, v2's UNSPEC and UNIX
    /// families.
    Local,
    /// No header: the bytes read before that was plain, which are the stream's first.
    Absent(Vec<u8>),
}

/// Why a stream's opening is refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// A header begun and malformed.
    Protocol(String),
    /// A stream ended inside one.
    Eof(String),
}

impl Refusal {
    pub fn message(&self) -> &str {
        match self {
            Refusal::Protocol(m) | Refusal::Eof(m) => m,
        }
    }
}

/// How far a stream's opening has been read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Read {
    /// More bytes are needed to tell.
    Incomplete,
    /// What it opened with, and how many of the bytes given were read for it: the stream is what follows them.
    Done { header: Header, used: usize },
    /// Refused, and how many of the bytes given were read before that.
    Refused { refusal: Refusal, used: usize },
}

enum Stop {
    More,
    Refused(Refusal),
}

struct In<'a> {
    b: &'a [u8],
    at: usize,
    eof: bool,
}

impl In<'_> {
    /// The next byte; none at the stream's end.
    fn next(&mut self) -> Result<Option<u8>, Stop> {
        if self.at < self.b.len() {
            self.at += 1;
            Ok(Some(self.b[self.at - 1]))
        } else if self.eof {
            Ok(None)
        } else {
            Err(Stop::More)
        }
    }

    fn fully(&mut self, n: usize) -> Result<&[u8], Stop> {
        if self.b.len() - self.at >= n {
            self.at += n;
            Ok(&self.b[self.at - n..self.at])
        } else if self.eof {
            self.at = self.b.len();
            Err(Stop::Refused(Refusal::Eof("the stream ended inside a PROXY v2 header".to_string())))
        } else {
            Err(Stop::More)
        }
    }
}

fn protocol<T>(message: String) -> Result<T, Stop> {
    Err(Stop::Refused(Refusal::Protocol(message)))
}

fn eof<T>(message: &str) -> Result<T, Stop> {
    Err(Stop::Refused(Refusal::Eof(message.to_string())))
}

/// Reads the header at the head of a stream: `buf` everything of it read so far, `ended` whether it has ended.
pub fn read(buf: &[u8], ended: bool) -> Read {
    let mut input = In { b: buf, at: 0, eof: ended };
    match header(&mut input) {
        Ok(header) => Read::Done { header, used: input.at },
        Err(Stop::More) => Read::Incomplete,
        Err(Stop::Refused(refusal)) => Read::Refused { refusal, used: input.at },
    }
}

fn header(input: &mut In) -> Result<Header, Stop> {
    let mut n = 0;
    let mut v1 = true;
    let mut v2 = true;
    loop {
        let Some(b) = input.next()? else {
            if n == 0 {
                return Ok(Header::Absent(Vec::new()));
            }
            return eof("the stream ended inside a PROXY header's signature");
        };
        v1 &= n < V1.len() && V1[n] == b;
        v2 &= V2[n] == b;
        n += 1;
        if !v1 && !v2 {
            return Ok(Header::Absent(input.b[..n].to_vec()));
        }
        if v1 && n == V1.len() {
            return line(input);
        }
        if v2 && n == V2.len() {
            return binary(input);
        }
    }
}

fn port(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 5
        && s.bytes().all(|c| c.is_ascii_digit())
        && (s.len() == 1 || !s.starts_with('0'))
        && s.parse::<u32>().is_ok_and(|n| n <= 65535)
}

/// The rest of a v1 line, after "PROXY ".
fn line(input: &mut In) -> Result<Header, Stop> {
    let mut line = String::new();
    let mut max = V1_MAX - V1.len();
    loop {
        let Some(b) = input.next()? else {
            return eof("the stream ended inside a PROXY line");
        };
        if max == 0 {
            return protocol(format!("a PROXY line past {} bytes", V1_MAX));
        }
        max -= 1;
        if b == b'\r' {
            let Some(lf) = input.next()? else {
                return eof("the stream ended inside a PROXY line");
            };
            if lf != b'\n' {
                return protocol("a PROXY line's CR without its LF".to_string());
            }
            break;
        }
        if !(0x20..=0x7E).contains(&b) {
            return protocol(format!("a PROXY line holds byte {}", b));
        }
        line.push(b as char);
    }
    let f: Vec<&str> = line.split(' ').collect();
    if f[0] == "UNKNOWN" {
        return Ok(Header::Local);
    }
    if f.len() != 5 || !(f[0] == "TCP4" || f[0] == "TCP6") {
        return protocol(format!("a PROXY line is TCP4 or TCP6 and four fields, or UNKNOWN: {}", line));
    }
    let four = f[0] == "TCP4";
    let family = |text: &str| trusted::literal(text).map(|a| a.is_ipv4() && !text.contains(':'));
    match (trusted::literal(f[1]), family(f[1]), family(f[2])) {
        (Some(src), Some(s4), Some(d4)) if four == s4 && four == d4 && port(f[3]) && port(f[4]) => {
            Ok(Header::Proxied(src))
        }
        _ => protocol(format!("a PROXY line's addresses or ports are not its family's: {}", line)),
    }
}

/// The rest of a v2 header, after its signature.
fn binary(input: &mut In) -> Result<Header, Stop> {
    let head = input.fully(4)?;
    let version = (head[0] & 0xF0) >> 4;
    let command = head[0] & 0x0F;
    let family = head[1];
    let length = usize::from(head[2]) << 8 | usize::from(head[3]);
    if version != 2 || command > 1 {
        return protocol(format!("a PROXY v2 header of version {}, command {}", version, command));
    }
    if length > V2_MAX {
        return protocol(format!("a PROXY v2 header of {} bytes, past {}", length, V2_MAX));
    }
    let body = input.fully(length)?;
    if command == 0 {
        return Ok(Header::Local);
    }
    // The address family's high nibble, the transport's low: 1 INET, 2 INET6; 1 STREAM, 2 DGRAM.
    let af = family >> 4;
    let transport = family & 0x0F;
    if af == 0 || af == 3 || transport == 0 {
        return Ok(Header::Local);
    }
    // A datagram's addresses name no client of a stream port.
    if (af != 1 && af != 2) || transport != 1 {
        return protocol(format!("a PROXY v2 header of family {}", family));
    }
    let size = if af == 1 { 4 } else { 16 };
    if length < 2 * size + 4 {
        return protocol(format!("a PROXY v2 header too short for its addresses: {} bytes", length));
    }
    Ok(Header::Proxied(if af == 1 {
        IpAddr::from([body[0], body[1], body[2], body[3]])
    } else {
        let mut b = [0u8; 16];
        b.copy_from_slice(&body[..16]);
        trusted::of_bytes16(b)
    }))
}
