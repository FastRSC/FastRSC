//! `ClientAddress`: the address a request comes from, which login attempts are counted by and staff sessions recorded
//! with: the worlds' own rules ([`ClientAddresses`]), the connection's address unless it comes from a trusted proxy,
//! when the headers named say, each read from its right past the trusted hops. An IPv6 address is reduced to its /64,
//! written as the worlds write it.
//!
//! Under `public_clients_only` the website keeps the worlds' rule (D-public-clients): a request that names no public
//! client makes no user and no character ([`ClientAddress::refusal`]), and wherever the website records the address of
//! a request it records `0.0.0.0` for such a request ([`ClientAddress::recorded`]):
//! a deliberate deviation (design §2, D-public-clients).
//!
//! A request is its connection's address (`getRemoteAddr`) and its headers by lower-case name, a header sent on
//! several lines their values joined by commas, in order.

use std::net::IpAddr;

use fastrsc_addresses::client_addresses::{self, ClientAddresses};
use fastrsc_addresses::trusted::{Resolved, TrustedPeers, host_address};
use fastrsc_java::string;

use crate::http::Request;
use crate::settings::Invalid;

/// What the website records for a request that names no public client under `public_clients_only`.
pub const UNRECORDED: &str = "0.0.0.0";

/// A request's headers by lower-case name, none for one it lacks.
pub type Headers<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientAddress {
    /// The worlds' rules, under which a trusted proxy naming no client is its own client.
    pub rules: ClientAddresses,
    /// The same rules under `public_clients_only`; none when it is off.
    pub strict: Option<ClientAddresses>,
}

impl ClientAddress {
    /// - `headers`: `client_address_header`, header names by spaces or commas, tried in order; blank for none
    /// - `proxies`: `trusted_proxies`, addresses and CIDR blocks by spaces or commas
    /// - `public_only`: `public_clients_only`
    pub fn parse(headers: &str, proxies: &str, public_only: bool) -> Result<ClientAddress, Invalid> {
        let rules = ClientAddresses::of(proxies, headers, "off", false, "").map_err(|e| Invalid(e.0))?;
        let strict = if public_only {
            Some(
                ClientAddresses::new(
                    rules.trusted.clone(),
                    rules.headers.clone(),
                    rules.proxy_protocol,
                    true,
                    Vec::new(),
                )
                .map_err(|e| Invalid(e.0))?,
            )
        } else {
            None
        };
        Ok(ClientAddress { rules, strict })
    }

    /// Whether a request must name a public client to make a user or a character (`public_clients_only`).
    pub fn public_only(&self) -> bool {
        self.strict.is_some()
    }

    /// Whether the request reached a trusted proxy over https: it comes from one of the trusted proxies, and the last
    /// protocol its `X-Forwarded-Proto` names is `https`.
    pub fn forwarded_https(&self, remote: Option<&str>, proto: Option<&str>) -> Result<bool, IndexOutOfBounds> {
        let (Some(hop), Some(proto)) = (literal(remote), proto) else { return Ok(false) };
        if !self.rules.trusts(hop) {
            return Ok(false);
        }
        // `String.split` drops trailing empty parts: of commas alone it leaves none, and Java's last part throws.
        let parts = string::split(proto, ',');
        let last = parts.last().ok_or(IndexOutOfBounds)?;
        Ok(string::equals_ignore_case(string::trim(last), "https"))
    }

    /// The client address of a connection from `remote` whose request's headers `headers` gives by name; `?` when it
    /// does not read as one.
    pub fn of(&self, remote: Option<&str>, headers: Headers) -> String {
        let Some(hop) = literal(remote) else { return "?".to_string() };
        self.rules.client(hop, headers).map_or_else(|| "?".to_string(), key)
    }

    /// The address the website records for the request: its client address ([`of`](Self::of)); under
    /// `public_clients_only`, `0.0.0.0` for a request that names no public client ([`refusal`](Self::refusal)).
    pub fn recorded(&self, remote: Option<&str>, headers: Headers) -> String {
        if self.strict.is_some() && self.refusal(remote, headers).is_some() {
            UNRECORDED.to_string()
        } else {
            self.of(remote, headers)
        }
    }

    /// Why the request may make no user and no character: under `public_clients_only`, it names no public client;
    /// none when it names one, and always without the setting.
    pub fn refusal(&self, remote: Option<&str>, headers: Headers) -> Option<String> {
        let strict = self.strict.as_ref()?;
        let Some(hop) = literal(remote) else {
            return Some("its connection's address does not read (public_clients_only)".to_string());
        };
        match strict.resolve(hop, headers) {
            Resolved::Client(a) => (!client_addresses::is_public_addr(a))
                .then(|| format!("{} is not a public address (public_clients_only)", host_address(a))),
            Resolved::Refused(why) => Some(if strict.headers.is_empty() {
                "a trusted proxy names no client: client_address_header is unset (public_clients_only)".to_string()
            } else {
                why
            }),
        }
    }
}

/// The request's side of [`ClientAddress`]: its connection's address and its headers, a header sent on several lines
/// read as their values joined by commas, in order, as the worlds read a WebSocket's (`WebSocketWire`).
impl ClientAddress {
    /// The request's client address; `?` when it does not read as one.
    pub fn of_request(&self, request: &Request) -> String {
        self.of(Some(&request.remote_addr()), &|n| joined(request, n))
    }

    /// [`recorded`](Self::recorded) of the request.
    pub fn recorded_request(&self, request: &Request) -> String {
        self.recorded(Some(&request.remote_addr()), &|n| joined(request, n))
    }

    /// [`refusal`](Self::refusal) of the request.
    pub fn refusal_request(&self, request: &Request) -> Option<String> {
        self.refusal(Some(&request.remote_addr()), &|n| joined(request, n))
    }

    /// [`forwarded_https`](Self::forwarded_https) of the request's `X-Forwarded-Proto`.
    pub fn forwarded_https_request(&self, request: &Request) -> Result<bool, IndexOutOfBounds> {
        self.forwarded_https(Some(&request.remote_addr()), request.header("X-Forwarded-Proto"))
    }
}

fn joined(request: &Request, name: &str) -> Option<String> {
    let lines = request.headers(name);
    (!lines.is_empty()).then(|| lines.join(","))
}

/// Java's `ArrayIndexOutOfBoundsException`, which fails the request it is thrown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexOutOfBounds;

/// Its `toString()`: the index the last of no parts is read at.
impl std::fmt::Display for IndexOutOfBounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("java.lang.ArrayIndexOutOfBoundsException: Index -1 out of bounds for length 0")
    }
}

fn literal(s: Option<&str>) -> Option<IpAddr> {
    let s = s.filter(|s| !string::is_blank(s))?;
    let t = if s.starts_with('[') && s.ends_with(']') && s.len() >= 2 { &s[1..s.len() - 1] } else { s };
    client_addresses::literal(&string::to_lower_case(t))
}

/// The worlds' text of the address ([`client_addresses::host`]), so the website's records match theirs.
pub fn key(address: IpAddr) -> String {
    client_addresses::host(address)
}
