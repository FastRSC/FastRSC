//! Who a connection's client is when it comes through a proxy: the address every per-IP rule, ban, login history row,
//! staff view and log line takes for the connection's. Upstream takes the socket's peer for every connection
//! (RSCConnectionHandler.java:126, LoginRequest.java:48); so does this, unless the peer is one of
//! [`ClientAddresses::trusted`], when the peer's word is taken for the client,
//! a deliberate deviation (design §2, D-trusted-proxies):
//!
//! - on the WebSocket port, the handshake's [`ClientAddresses::headers`], the first one present, read from its right:
//!   past each address that is itself trusted, the first that is not is the client;
//! - on the game port, a PROXY protocol header (v1 or v2, `fastrsc-net`'s `proxy`) ahead of the stream, as
//!   [`ClientAddresses::proxy_protocol`] says.
//!
//! A peer not trusted is the client, whatever it sends. A header or PROXY line a trusted peer sends malformed, or a
//! header naming trusted addresses alone, refuses the connection rather than take the peer, which is often loopback,
//! exempt from the per-IP limits (RSCPacketFilter.java:200, :263, :399; LoginRequest.java:208, :249). An IPv6 client a
//! proxy names counts by its /64 ([`counted`]), as one host holds the whole prefix.
//!
//! The word taken is only as good as the proxies: each header listed must be set or replaced by every trusted proxy a
//! client can reach the port through (Cloudflare replaces `CF-Connecting-IP`), or a client names itself; and a
//! trusted peer that relays a client's bytes unread to the game port under `optional` lets the client send a PROXY
//! header of its own.
//!
//! Under [`ClientAddresses::public_only`] every player's session has a public address ([`is_public`]), or none is
//! made, a deliberate deviation (design §2, D-public-clients):
//!
//! - a trusted peer must name its client, and name a public one: a WebSocket by one of the headers, a game port
//!   connection by a PROXY header under any proxy protocol but off; else it is refused before the world sees it
//!   ([`TrustedPeers::resolve`]);
//! - a login or a registration from an address not public is refused, unless its name is one of
//!   [`ClientAddresses::operator_local`], the operator's own clients on the box or its network: such a session is
//!   [`Standing::OperatorLocal`], and its address is recorded nowhere an IP is matched or sanctioned
//!   ([`ClientAddresses::standing`]).
//!
//! The conf keys, each a world's override too:
//!
//! ```text
//! trusted_proxies: 127.0.0.1 ::1 10.0.0.0/8     (default none: off) addresses and CIDR blocks, by spaces or commas
//! client_address_headers: CF-Connecting-IP          (default none: a trusted peer's WebSocket is its own client)
//! proxy_protocol: off                            (default off; optional, required: the game port's PROXY header)
//! public_clients_only: true                      (default false: upstream's, any address)
//! operator_local_accounts: Bot* Probe*           (default none) names, a trailing * a prefix, by spaces or commas
//! ```
//!
//! A conf file's value holding two colons is dropped by upstream's reader (YMLReader.java:50-81): an IPv6 block goes
//! in the overrides.

use crate::trusted::{self, ProxyProtocol, Resolved, TrustedPeers};
use fastrsc_java::{character, number, string};
use std::net::IpAddr;
use std::sync::LazyLock;

/// A value the boot refuses, the server's `ConfigException`: its message names the key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// An address block: `bits` leading bits of `base`; an address alone is all of its bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cidr {
    pub base: IpAddr,
    pub bits: u32,
}

fn octets(a: IpAddr) -> Vec<u8> {
    match a {
        IpAddr::V4(v4) => v4.octets().to_vec(),
        IpAddr::V6(v6) => v6.octets().to_vec(),
    }
}

impl Cidr {
    pub fn parse(s: &str) -> Result<Cidr, Refused> {
        let not = || Refused(format!("trusted_proxies lists addresses and CIDR blocks, not {s}"));
        let slash = s.find('/');
        let base = literal(match slash {
            None => s,
            Some(at) => &s[..at],
        })
        .ok_or_else(not)?;
        let max = octets(base).len() as i32 * 8;
        let mut bits = max;
        if let Some(at) = slash {
            bits = number::parse_int(&s[at + 1..], 10).map_err(|_| not())?;
            if bits < 0 || bits > max {
                return Err(Refused(format!("trusted_proxies: {s} has more bits than its address")));
            }
        }
        Ok(Cidr { base, bits: bits as u32 })
    }

    /// Whether `a`, of the same family, shares the block's leading bits.
    pub fn contains(&self, a: IpAddr) -> bool {
        let x = octets(self.base);
        let y = octets(a);
        if x.len() != y.len() {
            return false;
        }
        let full = (self.bits / 8) as usize;
        if x[..full] != y[..full] {
            return false;
        }
        let rest = self.bits % 8;
        if rest == 0 {
            return true;
        }
        let mask = (0xFFu32 << (8 - rest) & 0xFF) as u8;
        x[full] & mask == y[full] & mask
    }
}

/// What a session's address is under [`ClientAddresses::standing`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Recorded as upstream records it: a public address, or any under upstream's rules.
    Recorded,
    /// Not public, of an account in [`ClientAddresses::operator_local`]: it plays, and its address is recorded
    /// nowhere.
    OperatorLocal,
    /// Not public, of any other account: refused.
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientAddresses {
    /// The peers whose word is taken; none, the default, for upstream's.
    pub trusted: Vec<Cidr>,
    /// Lower case, in the order tried.
    pub headers: Vec<String>,
    /// What the game port expects of a trusted peer.
    pub proxy_protocol: ProxyProtocol,
    /// Whether a session must have a public address.
    pub public_only: bool,
    /// Lower case, `_` for a space, each a name or a prefix ending in `*`: the accounts that may play from an address
    /// not public under [`ClientAddresses::public_only`].
    pub operator_local: Vec<String>,
}

/// `[\s,]+`'s characters.
fn separator(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ',')
}

fn items(spec: &str) -> Vec<&str> {
    spec.split(separator).filter(|s| !s.is_empty()).collect()
}

/// `[!#$%&'*+.^_`|~0-9A-Za-z-]+`.
fn token(h: &str) -> bool {
    !h.is_empty() && h.bytes().all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+.^_`|~-".contains(&c)) && h.is_ascii()
}

/// An account name as [`ClientAddresses::operator_local`] holds it and a login's is matched: lower case, `_` a space.
fn name(s: &str) -> String {
    string::to_lower_case(s).replace('_', " ")
}

impl ClientAddresses {
    /// Upstream's: every connection's client is its peer.
    pub fn none() -> ClientAddresses {
        ClientAddresses {
            trusted: Vec::new(),
            headers: Vec::new(),
            proxy_protocol: ProxyProtocol::Off,
            public_only: false,
            operator_local: Vec::new(),
        }
    }

    pub fn new(
        trusted: Vec<Cidr>,
        headers: Vec<String>,
        proxy_protocol: ProxyProtocol,
        public_only: bool,
        operator_local: Vec<String>,
    ) -> Result<ClientAddresses, Refused> {
        let headers: Vec<String> = headers.iter().map(|h| string::to_lower_case(h)).collect();
        let operator_local: Vec<String> = operator_local.iter().map(|a| name(a)).collect();
        if trusted.is_empty() && (!headers.is_empty() || proxy_protocol != ProxyProtocol::Off) {
            return Err(Refused(
                "client_address_headers and proxy_protocol need trusted_proxies: only a trusted peer's word is taken"
                    .to_string(),
            ));
        }
        if !public_only && !operator_local.is_empty() {
            return Err(Refused(
                "operator_local_accounts needs public_clients_only: without it every address may play".to_string(),
            ));
        }
        Ok(ClientAddresses { trusted, headers, proxy_protocol, public_only, operator_local })
    }

    /// The conf's `trusted_proxies`, `client_address_headers`, `proxy_protocol`, `public_clients_only` and
    /// `operator_local_accounts`, each as `get` gives it, none for a key not set.
    pub fn read<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Result<ClientAddresses, Refused> {
        let public_only = string::to_lower_case(string::trim(get("public_clients_only").unwrap_or("false")));
        if public_only != "true" && public_only != "false" {
            return Err(Refused(format!("public_clients_only is true or false, not {public_only}")));
        }
        ClientAddresses::of(
            get("trusted_proxies").unwrap_or(""),
            get("client_address_headers").unwrap_or(""),
            get("proxy_protocol").unwrap_or("off"),
            public_only == "true",
            get("operator_local_accounts").unwrap_or(""),
        )
    }

    /// - `trusted`: addresses and CIDR blocks, by spaces or commas
    /// - `headers`: header names, by spaces or commas
    /// - `proxy_protocol`: `off`, `optional` or `required`
    /// - `public_only`: whether a session must have a public address
    /// - `operator_local`: account names, each perhaps ending in `*`, by spaces or commas
    ///
    /// Refused naming the key of a value it cannot read.
    pub fn of(
        trusted: &str,
        headers: &str,
        proxy_protocol: &str,
        public_only: bool,
        operator_local: &str,
    ) -> Result<ClientAddresses, Refused> {
        let mut blocks = Vec::new();
        for s in items(trusted) {
            blocks.push(Cidr::parse(s)?);
        }
        let mut names = Vec::new();
        for h in items(headers) {
            if !token(h) {
                return Err(Refused(format!("client_address_headers names headers, not {h}")));
            }
            names.push(h.to_string());
        }
        let mode = match string::to_lower_case(string::trim(proxy_protocol)).as_str() {
            "" | "off" => ProxyProtocol::Off,
            "optional" => ProxyProtocol::Optional,
            "required" => ProxyProtocol::Required,
            _ => {
                return Err(Refused(format!(
                    "proxy_protocol is off, optional or required, not {}",
                    string::trim(proxy_protocol)
                )));
            }
        };
        let mut accounts = Vec::new();
        for a in items(operator_local) {
            let star = a.find('*');
            let length = string::length(a);
            if star.is_some_and(|at| at != a.len() - 1) || length > if star.is_some() { 13 } else { 12 } || a == "*" {
                return Err(Refused(format!("operator_local_accounts lists names and prefixes ending in *, not {a}")));
            }
            accounts.push(a.to_string());
        }
        ClientAddresses::new(blocks, names, mode, public_only, accounts)
    }

    /// Whether `username` is one of [`ClientAddresses::operator_local`].
    pub fn is_operator_local(&self, username: &str) -> bool {
        let n = name(string::trim(username));
        self.operator_local.iter().any(|a| match a.strip_suffix('*') {
            Some(prefix) => n.starts_with(prefix),
            None => n == *a,
        })
    }

    /// What a session of `username` from `host`, a connection's address, is: recorded, as upstream's every one is,
    /// unless [`ClientAddresses::public_only`] and the address is not public; then operator-local for an account of
    /// [`ClientAddresses::operator_local`], else refused.
    pub fn standing(&self, host: &str, username: &str) -> Standing {
        if !self.public_only || is_public(host) {
            return Standing::Recorded;
        }
        if self.is_operator_local(username) { Standing::OperatorLocal } else { Standing::Refused }
    }

    /// Whether any peer's word is taken.
    pub fn on(&self) -> bool {
        !self.trusted.is_empty()
    }

    /// The client of a request from `peer` whose headers `header` gives by lower-case name (none for one absent), as
    /// [`TrustedPeers::resolve`] has it; none when it is refused.
    pub fn client(&self, peer: IpAddr, header: &dyn Fn(&str) -> Option<String>) -> Option<IpAddr> {
        match self.resolve(peer, header) {
            Resolved::Client(a) => Some(a),
            Resolved::Refused(_) => None,
        }
    }
}

impl TrustedPeers for ClientAddresses {
    fn trusts(&self, peer: IpAddr) -> bool {
        self.trusted.iter().any(|c| c.contains(peer))
    }

    fn proxy_protocol(&self) -> ProxyProtocol {
        self.proxy_protocol
    }

    fn public_only(&self) -> bool {
        self.public_only
    }

    fn admits(&self, client: IpAddr) -> bool {
        !self.public_only || is_public_addr(client)
    }

    /// The client of a request from `peer`: the peer when it is not trusted; when it is, the first of
    /// [`ClientAddresses::headers`] it sends, read from the right past the trusted hops, or the peer when it sends
    /// none. Refused when the first it sends is malformed or names trusted addresses alone, and under
    /// [`ClientAddresses::public_only`] when it sends none or names a client not public.
    fn resolve(&self, peer: IpAddr, header: &dyn Fn(&str) -> Option<String>) -> Resolved {
        if !self.trusts(peer) {
            return Resolved::Client(peer);
        }
        for name in &self.headers {
            let Some(value) = header(name) else { continue };
            if string::is_blank(&value) {
                continue;
            }
            for h in value.split(',').rev() {
                let Some(hop) = hop(string::trim(h)) else {
                    return Resolved::Refused(format!("its {name} header is malformed"));
                };
                if !self.trusts(hop) {
                    if self.public_only && !is_public_addr(hop) {
                        return Resolved::Refused(format!(
                            "its {name} header names {}, not a public address (public_clients_only)",
                            trusted::host_address(hop)
                        ));
                    }
                    return Resolved::Client(counted(hop));
                }
            }
            return Resolved::Refused(format!("its {name} header names trusted addresses alone"));
        }
        if self.public_only {
            return Resolved::Refused(if self.headers.is_empty() {
                "a trusted proxy's WebSocket names no client: client_address_headers is unset (public_clients_only)"
                    .to_string()
            } else {
                format!("it names no client by {} (public_clients_only)", self.headers.join(" or "))
            });
        }
        Resolved::Client(peer)
    }
}

/// Whether every unit of `s` is a `Character.isDigit` one.
fn digits(s: &str) -> bool {
    s.chars().all(|c| (c as u32) <= 0xFFFF && character::is_digit(c as u32))
}

/// `:` and a port: one to five digits, to 65535.
fn port(s: &str) -> bool {
    let length = string::length(s);
    (2..=6).contains(&length)
        && s.starts_with(':')
        && digits(&s[1..])
        && number::parse_int(&s[1..], 10).is_ok_and(|n| n <= 65535)
}

/// One hop of a header: an address, an IPv6 one perhaps in brackets, either perhaps with a port, as some proxies
/// append; none for anything else.
pub fn hop(s: &str) -> Option<IpAddr> {
    if let Some(a) = literal(s) {
        return Some(a);
    }
    if s.starts_with('[') {
        let close = s.find(']')?;
        if close > 0 && (close == s.len() - 1 || port(&s[close + 1..])) {
            return literal(&s[1..close]);
        }
        return None;
    }
    let colon = s.rfind(':')?;
    if colon > 0 && s.find(':') == Some(colon) && port(&s[colon..]) {
        return literal(&s[..colon]).filter(IpAddr::is_ipv4);
    }
    None
}

/// [`trusted::counted`].
pub fn counted(a: IpAddr) -> IpAddr {
    trusted::counted(a)
}

/// [`trusted::host`].
pub fn host(a: IpAddr) -> String {
    trusted::host(a)
}

/// [`trusted::literal`].
pub fn literal(s: &str) -> Option<IpAddr> {
    trusted::literal(s)
}

/// [`host`] of an address in any form a row or a staff member may hold it in: a literal, after a slash
/// (`/203.0.113.9`), an IPv4 one with a port, an IPv6 one in brackets, with a port, or with a prefix length
/// (`2a01:04f8:0001:0002::/64`); none for anything else.
pub fn canonical(text: &str) -> Option<String> {
    let mut s = string::strip(text);
    if let Some(rest) = s.strip_prefix('/') {
        s = rest;
    }
    if let Some(slash) = s.rfind('/') {
        let tail = &s[slash + 1..];
        if slash > 0 && s.contains(':') && !tail.is_empty() && string::length(tail) < 4 && digits(tail) {
            s = &s[..slash];
        }
    }
    hop(&string::to_lower_case(s)).map(host)
}

/// Whether an address relates characters and may be IP banned or muted: one that reads ([`canonical`]), names a host
/// (not 0.0.0.0 or `::`) and is not 127.0.0.1, which upstream never IP bans (RSCPacketFilter.java:200, :263) and calls
/// webclient-only (SuperModerator.java:287-309); under `public_clients_only`, a public one alone,
/// a deliberate deviation (design §2, D-public-clients).
pub fn relatable(text: &str, public_only: bool) -> bool {
    match canonical(text) {
        None => false,
        Some(c) if c == "0.0.0.0" || c == "0:0:0:0:0:0:0:0" || c == "127.0.0.1" => false,
        Some(c) => !public_only || is_public(&c),
    }
}

/// The hosts, as the worlds write them ([`host`]), that a ban or mute of `text` holds: the IPv4 address, or each /64
/// of an IPv6 address's /56; text that does not read, as it is.
/// A deliberate deviation (design §2, D-ipv6-sanction-prefix).
pub fn held(text: &str) -> Vec<String> {
    let Some(key) = sanction_key(text) else { return vec![text.to_string()] };
    let Some(IpAddr::V6(v6)) = literal(&key).filter(|_| key.contains(':')) else { return vec![key] };
    let mut b = v6.octets();
    (0..=255u8)
        .map(|i| {
            b[7] = i;
            trusted::host_address(trusted::of_bytes16(b))
        })
        .collect()
}

/// Whether a ban or mute of `a` holds `b`, or one of `b` holds `a`: the same key.
pub fn same_hold(a: &str, b: &str) -> bool {
    match (sanction_key(a), sanction_key(b)) {
        (Some(ka), Some(kb)) => ka == kb,
        _ => a == b,
    }
}

/// The key an IP ban or mute holds a host by: [`canonical`], an IPv6 address by its /56, a site's usual prefix, so a
/// holder's other /64s are held with it; none for text that does not read.
/// A deliberate deviation (design §2, D-ipv6-sanction-prefix).
pub fn sanction_key(text: &str) -> Option<String> {
    let c = canonical(text)?;
    if !c.contains(':') {
        return Some(c);
    }
    Some(trusted::host_address(trusted::prefix(literal(&c)?, 7)))
}

fn cidrs(spec: &str) -> Vec<Cidr> {
    items(spec).into_iter().map(|s| Cidr::parse(s).expect("a block of the table")).collect()
}

/// The IPv4 blocks no public client has (RFC 6890 and its updates, the IANA special-purpose registry): this network,
/// private (RFC 1918), shared (CGNAT, RFC 6598), loopback, link-local, IETF protocol assignments, documentation,
/// benchmarking, multicast, and the reserved 240.0.0.0/4 with the broadcast address.
static NOT_PUBLIC_V4: LazyLock<Vec<Cidr>> = LazyLock::new(|| {
    cidrs(
        "0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16 172.16.0.0/12 192.0.0.0/24 192.0.2.0/24 \
         192.168.0.0/16 198.18.0.0/15 198.51.100.0/24 203.0.113.0/24 224.0.0.0/4 240.0.0.0/4",
    )
});
/// IPv6's global unicast block, outside which no public client is (unspecified, loopback, ULA, link-local,
/// multicast...).
static GLOBAL_V6: LazyLock<Cidr> = LazyLock::new(|| Cidr::parse("2000::/3").expect("a block"));
/// Its blocks no public client has: documentation (RFC 3849, RFC 9637) and benchmarking (RFC 5180).
static NOT_PUBLIC_V6: LazyLock<Vec<Cidr>> = LazyLock::new(|| cidrs("2001:db8::/32 3fff::/20 2001:2::/48"));

/// Whether `a` is a public address, one a client on the internet has: not loopback, private, ULA, link-local,
/// unspecified, multicast, reserved or documentation. An IPv4-mapped IPv6 address is its IPv4 one.
pub fn is_public_addr(a: IpAddr) -> bool {
    let a = trusted::of_peer(a);
    if a.is_ipv4() {
        return !NOT_PUBLIC_V4.iter().any(|c| c.contains(a));
    }
    GLOBAL_V6.contains(a) && !NOT_PUBLIC_V6.iter().any(|c| c.contains(a))
}

/// [`is_public_addr`] of a connection's address as text; false for anything not an address literal, a scoped one
/// too.
pub fn is_public(host: &str) -> bool {
    literal(host).is_some_and(is_public_addr)
}
