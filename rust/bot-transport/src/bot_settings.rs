//! The bot transport's switches (docs/bot-transport.md §10.2), from the realm's conf or a world's overrides.

use fastrsc_java::{number, string};
use fastrsc_net::trusted;
use fastrsc_world::config::{ConfSettings, ConfigException};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};

/// Off unless `fastrsc_websocket` is true: then `fastrsc_websocket_port`, when set, is the JVM's one WebSocket port
/// for the fastrsc link's subprotocol `fastrsc-bot.1`, served on the path `/ws/<fastrsc_websocket_name>`, and
/// `bot_transport_port`, when set, listens for links over TCP, TLS required but from loopback. A world's own
/// WebSocket port (`ws_server_port`) serves the game's own wire alone.
/// A deliberate deviation (design §2, D-bot-transport).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotSettings {
    /// `fastrsc_websocket`
    pub enabled: bool,
    /// `bot_transport_port`: the TCP port, 0 for none
    pub port: i32,
    /// `bot_transport_max_channels`: channels open on one link
    pub max_channels: i32,
    /// `bot_transport_opens_in_flight`: opens of one link not yet answered
    pub opens_in_flight: i32,
    /// `bot_transport_open_burst`: a host's bucket of opens
    pub open_burst: i32,
    /// `bot_transport_open_refill`: opens a second the bucket refills by
    pub open_refill: i32,
    /// `bot_transport_max_players_per_ip`: bot channels a host holds open or held, every link of the world's together
    pub max_players_per_ip: i32,
    /// `bot_transport_max_links_per_ip`
    pub max_links_per_ip: i32,
    /// `bot_transport_max_pending_per_ip`: a host's links not yet past WELCOME
    pub max_pending_per_ip: i32,
    /// `bot_transport_handshakes_per_ip`: a host's bucket of TCP connects, refilled at one a second
    pub handshake_burst: i32,
    /// `bot_transport_handshakes_per_second`: the TCP port's connects a second, every host's
    pub handshakes_per_second: i32,
    /// `bot_transport_heartbeat_seconds`: a PING after this long with nothing sent; a link silent three times as long
    /// is closed
    pub heartbeat_seconds: i32,
    /// `bot_transport_queue_kib_per_player`: what one link may have waiting to be written, this many KiB for each
    /// channel open on it, never less than 4 MiB
    pub queue_kib_per_player: i32,
    /// `bot_transport_exempt_hosts`: hosts, by spaces or commas, held to none of the per-host caps and buckets, as
    /// 127.0.0.1 always is
    pub exempt_hosts: Vec<String>,
    /// `bot_transport_compression`: `required` (true, the default), a link from any host but loopback refused unless
    /// its HELLO offers zstd, which every link offering it is granted; `off` (false), zstd granted to none and every
    /// link taken uncompressed, a switch for a fault in the compressor or a box short of CPU
    pub compression: bool,
    /// `bot_transport_zstd_level`: zstd's level for a link's stream, -7 to 19 (-1 unset)
    pub zstd_level: i32,
    /// `bot_transport_max_browser_links_per_ip`: a host's browser links, each signed in by a browser token the
    /// website minted (one character's), counted apart from `max_links_per_ip`; unset, the world's
    /// `max_connections_per_ip` (20), which caps a host's game WebSockets.
    /// A deliberate deviation (design §2, D-browser-link).
    pub max_browser_links_per_ip: i32,
    /// `upstream_websocket`: each world opens its own WebSocket port (`ws_server_port`) for the game's own wire, true
    /// unless set; false, no world opens one, and the JVM's fastrsc links are its WebSocket alone; needs
    /// `fastrsc_websocket`. A deliberate deviation (design §2, D-ws-bot-links-only).
    pub upstream_web_socket: bool,
    /// `bot_transport_max_deflate_links`: the bot links of the JVM's WebSocket endpoint granted `permessage-deflate`
    /// at once, a browser's link compressed as no other is; past it a link's upgrade grants none and the link goes
    /// uncompressed. 0 grants it to none. A deliberate deviation (design §2, D-browser-link).
    pub max_deflate_links: i32,
    /// `fastrsc_websocket_port`: the JVM's WebSocket port for fastrsc links, every world of the JVM served there, 0
    /// for none
    pub endpoint_port: i32,
    /// `fastrsc_websocket_name`: the JVM's public name, its links' path `/ws/<name>`, which the world publishes for
    /// the website's world list; none without a port
    pub endpoint_name: Option<String>,
}

type Read<T> = Result<T, ConfigException>;

impl BotSettings {
    pub fn off() -> BotSettings {
        BotSettings {
            enabled: false,
            port: 0,
            max_channels: 256,
            opens_in_flight: 32,
            open_burst: 600,
            open_refill: 10,
            max_players_per_ip: 1000,
            max_links_per_ip: 4,
            max_pending_per_ip: 2,
            handshake_burst: 4,
            handshakes_per_second: 50,
            heartbeat_seconds: 15,
            queue_kib_per_player: 64,
            exempt_hosts: Vec::new(),
            compression: true,
            zstd_level: -1,
            max_browser_links_per_ip: 20,
            upstream_web_socket: true,
            max_deflate_links: 1000,
            endpoint_port: 0,
            endpoint_name: None,
        }
    }

    /// The path the JVM's WebSocket endpoint serves its links on: `/ws/<name>`.
    pub fn endpoint_path(name: &str) -> String {
        format!("/ws/{name}")
    }

    /// Whether a link from `host`, the client's address as the transport resolved it, must offer zstd: under
    /// `required`, any host but loopback's, where bandwidth is free and the CPU is not (§7.3).
    pub fn compression_required(&self, host: &str) -> bool {
        if !self.compression {
            return false;
        }
        match literal(host) {
            Some(a) => !trusted::is_loopback(a),
            None => true,
        }
    }

    /// Whether `host` is held to the per-host caps.
    pub fn exempt(&self, host: &str) -> bool {
        host == "127.0.0.1" || host == "0:0:0:0:0:0:0:1" || self.exempt_hosts.iter().any(|h| h == host)
    }

    pub fn read(raw: &ConfSettings) -> Read<BotSettings> {
        if raw.get("bot_transport_max_queued_mib").is_some() {
            return Err(ConfigException::new(
                "bot_transport_max_queued_mib is gone: bot_transport_queue_kib_per_player (64) bounds a link's queue at \
                 that many KiB a channel, never less than 4 MiB",
            ));
        }
        if raw.get("bot_transport_hold_seconds").is_some() {
            return Err(ConfigException::new(
                "bot_transport_hold_seconds is gone: a lost link's player stays as a silent connection's does, until \
                 the 30 s activity time-out or a logout, and a reattach takes it up until then",
            ));
        }
        if raw.get("bot_transport").is_some() {
            return Err(ConfigException::new("bot_transport is gone: fastrsc_websocket: true serves the fastrsc link"));
        }
        if raw.get("ws_bot_links_only").is_some() {
            return Err(ConfigException::new(
                "ws_bot_links_only is gone: upstream_websocket: false refuses upstream's game WebSocket",
            ));
        }
        let enabled = boolean(raw, "fastrsc_websocket", false)?;
        let port = integer(raw, "bot_transport_port", 0, 0, 65535)?;
        let endpoint_port = integer(raw, "fastrsc_websocket_port", 0, 0, 65535)?;
        let endpoint_name = set(raw, "fastrsc_websocket_name").map(str::to_string);
        let d = BotSettings::off();
        let s = BotSettings {
            enabled,
            port,
            max_channels: integer(raw, "bot_transport_max_channels", d.max_channels, 1, 1 << 16)?,
            opens_in_flight: integer(raw, "bot_transport_opens_in_flight", d.opens_in_flight, 1, 1 << 16)?,
            open_burst: integer(raw, "bot_transport_open_burst", d.open_burst, 1, 1 << 20)?,
            open_refill: integer(raw, "bot_transport_open_refill", d.open_refill, 1, 1 << 20)?,
            max_players_per_ip: integer(raw, "bot_transport_max_players_per_ip", d.max_players_per_ip, 1, 1 << 20)?,
            max_links_per_ip: integer(raw, "bot_transport_max_links_per_ip", d.max_links_per_ip, 1, 1 << 16)?,
            max_pending_per_ip: integer(raw, "bot_transport_max_pending_per_ip", d.max_pending_per_ip, 1, 1 << 16)?,
            handshake_burst: integer(raw, "bot_transport_handshakes_per_ip", d.handshake_burst, 1, 1 << 16)?,
            handshakes_per_second: integer(
                raw,
                "bot_transport_handshakes_per_second",
                d.handshakes_per_second,
                1,
                1 << 20,
            )?,
            heartbeat_seconds: integer(raw, "bot_transport_heartbeat_seconds", d.heartbeat_seconds, 1, 600)?,
            queue_kib_per_player: integer(
                raw,
                "bot_transport_queue_kib_per_player",
                d.queue_kib_per_player,
                1,
                1 << 20,
            )?,
            exempt_hosts: hosts(raw.get("bot_transport_exempt_hosts"))?,
            compression: compression(raw)?,
            zstd_level: integer(raw, "bot_transport_zstd_level", d.zstd_level, -7, 19)?,
            max_browser_links_per_ip: integer(
                raw,
                "bot_transport_max_browser_links_per_ip",
                integer(raw, "max_connections_per_ip", d.max_browser_links_per_ip, i32::MIN, i32::MAX)?
                    .clamp(1, 1 << 16),
                1,
                1 << 16,
            )?,
            upstream_web_socket: boolean(raw, "upstream_websocket", true)?,
            max_deflate_links: integer(raw, "bot_transport_max_deflate_links", d.max_deflate_links, 0, 1 << 20)?,
            endpoint_port,
            endpoint_name,
        };
        if !enabled && port != 0 {
            return Err(ConfigException::new("bot_transport_port needs fastrsc_websocket: true"));
        }
        if !enabled && !s.upstream_web_socket {
            return Err(ConfigException::new(
                "upstream_websocket: false needs fastrsc_websocket: true, or no WebSocket takes anything",
            ));
        }
        if !enabled && (endpoint_port != 0 || s.endpoint_name.is_some()) {
            let key = if endpoint_port != 0 { "fastrsc_websocket_port" } else { "fastrsc_websocket_name" };
            return Err(ConfigException::new(format!("{key} needs fastrsc_websocket: true")));
        }
        if endpoint_port != 0 && s.endpoint_name.is_none() {
            return Err(ConfigException::new(
                "fastrsc_websocket_port needs fastrsc_websocket_name, the JVM's public name: its links are served on \
                 /ws/<name>",
            ));
        }
        if let Some(name) = &s.endpoint_name {
            if endpoint_port == 0 {
                return Err(ConfigException::new(
                    "fastrsc_websocket_name needs fastrsc_websocket_port, the JVM's WebSocket port for its links",
                ));
            }
            if !endpoint_name_ok(name) {
                return Err(ConfigException::new(format!(
                    "fastrsc_websocket_name is lower-case letters, digits and inner -, at most 32, not {name}"
                )));
            }
        }
        if !s.upstream_web_socket && raw.get("ws_server_path").is_some() {
            return Err(ConfigException::new(
                "ws_server_path is the path of a world's own WebSocket port, which upstream_websocket: false does not \
                 open: drop it; the JVM's fastrsc links are served on /ws/<fastrsc_websocket_name>",
            ));
        }
        Ok(s)
    }

    /// Refuses a world's overrides that name its own WebSocket port (`ws_server_port`) under `upstream_websocket:
    /// false`, where the world opens none: the JVM's links are on `fastrsc_websocket_port`. A conf's own
    /// `ws_server_port`, as upstream's confs carry one, is not the operator's line and is not refused.
    pub fn check_overrides(overrides: &BTreeMap<String, String>, s: &BotSettings) -> Read<()> {
        if !s.upstream_web_socket && overrides.contains_key("ws_server_port") {
            return Err(ConfigException::new(
                "ws_server_port opens a world's own WebSocket port for upstream's game wire, which upstream_websocket: \
                 false refuses: drop it; the JVM's fastrsc links are on fastrsc_websocket_port, one a JVM",
            ));
        }
        Ok(())
    }
}

/// A JVM endpoint's name: lower-case letters, digits and inner `-`, at most 32.
fn endpoint_name_ok(name: &str) -> bool {
    let b = name.as_bytes();
    let edge = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    !b.is_empty() && b.len() <= 32 && edge(b[0]) && edge(b[b.len() - 1]) && b.iter().all(|c| edge(*c) || *c == b'-')
}

/// A key's value, trimmed, when it is set to more than blanks.
fn set<'a>(raw: &'a ConfSettings, key: &str) -> Option<&'a str> {
    raw.get(key).map(string::trim).filter(|x| !x.is_empty())
}

/// What a pattern's `\s` matches.
fn blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{B}' | '\u{C}' | '\r')
}

/// An IPv4 literal as Java reads one: four parts of a byte each, or fewer, the last filling the bytes left.
fn v4(s: &str) -> Option<Ipv4Addr> {
    if s.is_empty() || s.len() > 15 {
        return None;
    }
    let mut parts = Vec::new();
    for part in s.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts.push(part.parse::<u64>().ok()?);
    }
    let n = parts.len();
    if n > 4 {
        return None;
    }
    let mut value: u64 = 0;
    for (i, part) in parts.iter().enumerate() {
        let last = i == n - 1;
        let most = if last { (1u64 << (8 * (5 - n))) - 1 } else { 255 };
        if *part > most {
            return None;
        }
        value = if last { value << (8 * (5 - n)) | part } else { value << 8 | part };
    }
    Some(Ipv4Addr::from(value as u32))
}

/// An address literal, never a name looked up.
fn literal(s: &str) -> Option<IpAddr> {
    if s.contains(':') { trusted::literal(s) } else { v4(s).map(IpAddr::V4) }
}

fn hosts(value: Option<&str>) -> Read<Vec<String>> {
    let mut out = Vec::new();
    for h in value.unwrap_or("").split(|c| blank(c) || c == ',') {
        if h.is_empty() {
            continue;
        }
        let refused = || ConfigException::new(format!("bot_transport_exempt_hosts lists IP addresses, not {h}"));
        let digits = h.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        let hex = h.bytes().all(|b| b.is_ascii_hexdigit() || b == b':');
        if !digits && !hex {
            return Err(refused());
        }
        // A name of hex letters alone is refused, where Java would look it up.
        let address = if digits { v4(h).map(IpAddr::V4) } else { trusted::literal(h).filter(|_| h.contains(':')) };
        out.push(trusted::host_address(address.ok_or_else(refused)?));
    }
    Ok(out)
}

fn compression(raw: &ConfSettings) -> Read<bool> {
    let v = string::to_lower_case(set(raw, "bot_transport_compression").unwrap_or("required"));
    match v.as_str() {
        "required" => Ok(true),
        "off" => Ok(false),
        _ => Err(ConfigException::new(format!("bot_transport_compression is required or off, not {v}"))),
    }
}

fn boolean(raw: &ConfSettings, key: &str, otherwise: bool) -> Read<bool> {
    let v = string::to_lower_case(set(raw, key).unwrap_or(if otherwise { "true" } else { "false" }));
    if v != "true" && v != "false" {
        return Err(ConfigException::new(format!("{key} is true or false, not {v}")));
    }
    Ok(v == "true")
}

fn integer(raw: &ConfSettings, key: &str, otherwise: i32, min: i32, max: i32) -> Read<i32> {
    let v = match set(raw, key) {
        Some(text) => number::parse_int(text, 10).map_err(|_| {
            ConfigException::new(format!("{key} is a whole number, not {}", raw.get(key).unwrap_or("")))
        })?,
        None => otherwise,
    };
    if v < min || v > max {
        return Err(ConfigException::new(format!("{key} is {min} to {max}, not {v}")));
    }
    Ok(v)
}
