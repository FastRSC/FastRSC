//! Whose word on a connection's client a `fastrsc-net`'s `SocketTransport` takes, and what it asks of them: a
//! deployment's rules are the server's `ClientAddresses`; [`NONE`] takes no peer's word, every connection's client its
//! peer. And the one text an address is written, counted and matched by.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// What the game port expects of a trusted peer ahead of the stream.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProxyProtocol {
    /// Nothing: the peer is the client.
    Off,
    /// A PROXY header when it opens with one; else the peer is the client.
    Optional,
    /// A PROXY header, or the connection is refused.
    Required,
}

/// Who a connection's client is, or why it is refused ([`TrustedPeers::resolve`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Resolved {
    /// The client's address, an IPv6 one a proxy names by its /64.
    Client(IpAddr),
    /// Refused before the world sees it, the text for the log.
    Refused(String),
}

pub trait TrustedPeers: Send + Sync {
    /// Whether `peer`'s word is taken.
    fn trusts(&self, peer: IpAddr) -> bool;

    fn proxy_protocol(&self) -> ProxyProtocol;

    /// Whether a session must have a public address.
    fn public_only(&self) -> bool;

    /// Whether `client` may be a session's: a public address under [`TrustedPeers::public_only`], else any.
    fn admits(&self, client: IpAddr) -> bool;

    /// The client of a request from `peer` whose headers `header` gives by lower-case name (none for one absent), or
    /// why it is refused.
    fn resolve(&self, peer: IpAddr, header: &dyn Fn(&str) -> Option<String>) -> Resolved;
}

/// No peer is trusted, so every connection's client is its peer, and any address plays.
pub struct NoPeers;

/// [`NoPeers`], shared.
pub static NONE: NoPeers = NoPeers;

impl TrustedPeers for NoPeers {
    fn trusts(&self, _peer: IpAddr) -> bool {
        false
    }

    fn proxy_protocol(&self) -> ProxyProtocol {
        ProxyProtocol::Off
    }

    fn public_only(&self) -> bool {
        false
    }

    fn admits(&self, _client: IpAddr) -> bool {
        true
    }

    fn resolve(&self, peer: IpAddr, _header: &dyn Fn(&str) -> Option<String>) -> Resolved {
        Resolved::Client(peer)
    }
}

/// An address of 16 bytes as Java's `InetAddress.getByAddress` reads one: an IPv4-mapped one is its IPv4 address.
pub fn of_bytes16(b: [u8; 16]) -> IpAddr {
    if b[..10].iter().all(|x| *x == 0) && b[10] == 0xFF && b[11] == 0xFF {
        IpAddr::V4(Ipv4Addr::new(b[12], b[13], b[14], b[15]))
    } else {
        IpAddr::V6(Ipv6Addr::from(b))
    }
}

/// A socket's peer as Java names it: an IPv4-mapped peer of a dual-stack socket is its IPv4 address.
pub fn of_peer(a: IpAddr) -> IpAddr {
    match a {
        IpAddr::V6(v6) => of_bytes16(v6.octets()),
        v4 => v4,
    }
}

/// An address as the world counts it: an IPv6 one by its /64's first address, as one host holds the whole prefix; an
/// IPv4 one as it is.
pub fn counted(a: IpAddr) -> IpAddr {
    prefix(a, 8)
}

/// `a` with every byte from `keep` on zeroed; an IPv4 address, and `::1`, as it is.
pub fn prefix(a: IpAddr, keep: usize) -> IpAddr {
    match a {
        IpAddr::V6(v6) if !v6.is_loopback() => {
            let mut b = v6.octets();
            b[keep..].fill(0);
            of_bytes16(b)
        }
        other => other,
    }
}

/// Whether `s` is a dotted quad of IPv4, each part 0 to 255 without a leading zero.
fn dotted_quad(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 3
                && p.bytes().all(|c| c.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
                && p.parse::<u16>().is_ok_and(|n| n <= 255)
        })
}

/// The dotted IPv4 tail of an IPv6 literal as the JDK's `IPAddressUtil.textToNumericFormatV4` reads one of three dots:
/// decimal parts of any number of digits, each to 255.
fn v4_tail(s: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut parts = 0;
    for p in s.split('.') {
        if parts == 4 || p.is_empty() || !p.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let n = p.bytes().fold(0u32, |n, c| n.saturating_mul(10).saturating_add(u32::from(c - b'0')));
        if n > 255 {
            return None;
        }
        out[parts] = n as u8;
        parts += 1;
    }
    (parts == 4).then_some(out)
}

/// An IPv6 literal as the JDK's `IPAddressUtil.textToNumericFormatV6` reads one with no zone: groups of hex digits to
/// 0xffff however many digits write them, one `::`, a dotted IPv4 tail.
fn v6(src: &str) -> Option<[u8; 16]> {
    let s = src.as_bytes();
    if s.len() < 2 {
        return None;
    }
    let mut dst = [0u8; 16];
    let mut colon: Option<usize> = None;
    let mut i = 0;
    let mut j = 0;
    if s[0] == b':' {
        i = 1;
        if s[1] != b':' {
            return None;
        }
    }
    let mut token = i;
    let mut saw_digit = false;
    let mut val: u32 = 0;
    while i < s.len() {
        let ch = s[i];
        i += 1;
        if let Some(d) = (ch as char).to_digit(16) {
            val = val << 4 | d;
            if val > 0xFFFF {
                return None;
            }
            saw_digit = true;
            continue;
        }
        if ch == b':' {
            token = i;
            if !saw_digit {
                if colon.is_some() {
                    return None;
                }
                colon = Some(j);
                continue;
            } else if i == s.len() {
                return None;
            }
            if j + 2 > 16 {
                return None;
            }
            dst[j] = (val >> 8) as u8;
            dst[j + 1] = val as u8;
            j += 2;
            saw_digit = false;
            val = 0;
            continue;
        }
        if ch == b'.' && j + 4 <= 16 {
            let tail = &src[token..];
            if tail.bytes().filter(|c| *c == b'.').count() != 3 {
                return None;
            }
            dst[j..j + 4].copy_from_slice(&v4_tail(tail)?);
            j += 4;
            saw_digit = false;
            break;
        }
        return None;
    }
    if saw_digit {
        if j + 2 > 16 {
            return None;
        }
        dst[j] = (val >> 8) as u8;
        dst[j + 1] = val as u8;
        j += 2;
    }
    if let Some(at) = colon {
        if j == 16 {
            return None;
        }
        let n = j - at;
        for k in 1..=n {
            dst[16 - k] = dst[at + n - k];
            dst[at + n - k] = 0;
        }
        j = 16;
    }
    (j == 16).then_some(dst)
}

/// An address literal, never a name looked up: IPv4 as a dotted quad alone (not `127.1` or `2130706433`), IPv6 without
/// a zone, in square brackets or not; none for anything else.
pub fn literal(s: &str) -> Option<IpAddr> {
    if s.is_empty() || s.encode_utf16().count() > 45 || s.contains('%') || !s.is_ascii() {
        return None;
    }
    if !s.contains(':') {
        return dotted_quad(s).then(|| s.parse::<Ipv4Addr>().ok().map(IpAddr::V4)).flatten();
    }
    let inner = if s.len() > 2 && s.starts_with('[') && s.ends_with(']') { &s[1..s.len() - 1] } else { s };
    v6(inner).map(of_bytes16)
}

/// An address as Java's `InetAddress.getHostAddress` writes it: IPv4 dotted, IPv6 its eight groups in hex, none
/// shortened (`2a01:4f8:1:2:0:0:0:0`).
pub fn host_address(a: IpAddr) -> String {
    match a {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => v6.segments().iter().map(|g| format!("{:x}", g)).collect::<Vec<_>>().join(":"),
    }
}

/// The one text an address is recorded, counted and matched by, on the worlds and on the website alike: IPv4 dotted,
/// an IPv6 address by its /64, the prefix's first address as [`host_address`] writes it.
pub fn host(a: IpAddr) -> String {
    host_address(counted(a))
}

/// Whether `a` is a loopback address as Java's `InetAddress.isLoopbackAddress` has it: `127.0.0.0/8`, or `::1`.
pub fn is_loopback(a: IpAddr) -> bool {
    a.is_loopback()
}
