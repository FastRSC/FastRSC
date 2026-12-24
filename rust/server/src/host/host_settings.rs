//! The settings a world's host reads besides the engine's: where its ports bind, whose word on a client's address
//! it takes, its WebSocket port's path and origins, and the countdown a stop of the process runs first. The keys of
//! the store, the feed, the logs and the bot transport are their own parts'.

use fastrsc_addresses::client_addresses::ClientAddresses;
use fastrsc_addresses::trusted;
use fastrsc_world::config::{ConfSettings, ConfigException};
use std::net::IpAddr;

/// `login_reads_per_second`'s default.
pub const LOGIN_READS_PER_SECOND: i32 = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostSettings {
    /// `stop_countdown_seconds`: a stop of the process (SIGTERM) runs upstream's update countdown of this many
    /// seconds first; 0, the default, stops at once.
    pub stop_countdown_seconds: i32,
    /// `bind_address`: the one address, a literal, the world's ports bind; none for every interface.
    pub bind_address: Option<IpAddr>,
    pub client_addresses: ClientAddresses,
    /// `ws_server_path`: the request path the WebSocket port serves its upgrade on, any case.
    pub ws_server_path: String,
    /// `ws_origins`: the origins whose pages a browser's upgrade is taken from; none for any.
    pub ws_origins: Vec<String>,
    /// `login_reads_per_second`: the login and registration packets a host may have read in a second.
    pub login_reads_per_second: i32,
    /// `hosted_engine_socket`: the path of the Unix domain socket the hosted engine's links reach the process's
    /// worlds of the realm on (docs/hosted-engine.md), in a directory only the service's user can open; none unless
    /// set. A deliberate deviation (design §2, D-hosted-engine).
    pub hosted_engine_socket: Option<String>,
    /// `audit_log`: the world keeps its audit log (`crate::audit::audit_log`) in `audit` beside its log; on unless
    /// set to anything but `true`, any case.
    pub audit_log: bool,
    /// `audit_movements`: the audit log also holds every change of an inventory, a bank or what is worn; off unless
    /// set.
    pub audit_movements: bool,
    /// `crash_dir`: the crash reports' directory; none for `crashes` beside the world's log.
    pub crash_dir: Option<String>,
    /// `crash_dir_cap_mb`: past this many MB of reports the oldest go; 256 unless set, 1 or more.
    pub crash_dir_cap_mb: i32,
    /// `inbound_ring_mb`: the ring of the last packets in memory, in MB; 32 unless set, 1 to 2047.
    pub inbound_ring_mb: i32,
    /// `inbound_log_dir`: where the inbound log's segments go on disk; none, the default, for none.
    pub inbound_log_dir: Option<String>,
    /// `inbound_log_mb`: the most the segments take on disk, in MB, the oldest deleted past it; 10240 unless set, 64
    /// or more.
    pub inbound_log_mb: i64,
}

/// `Boolean.parseBoolean` of a key: whether it is set to `true`, any case.
fn boolean(raw: &ConfSettings, key: &str) -> Option<bool> {
    raw.get(key).map(|v| v.eq_ignore_ascii_case("true"))
}

fn text<'a>(raw: &'a ConfSettings, key: &str) -> Option<&'a str> {
    raw.get(key).map(fastrsc_java::string::trim).filter(|v| !v.is_empty())
}

fn integer(raw: &ConfSettings, key: &str, otherwise: i32) -> Result<i32, ConfigException> {
    match raw.get(key) {
        None => Ok(otherwise),
        Some(v) => v.parse().map_err(|_| ConfigException::new(format!("For input string: \"{v}\""))),
    }
}

fn unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'-')
}

/// `ws_server_path`: `/`, the default, or `/` and segments of unreserved characters, none empty, with no query,
/// escape or trailing `/`.
pub fn ws_server_path(raw: &ConfSettings) -> Result<String, ConfigException> {
    let path = text(raw, "ws_server_path").unwrap_or("/");
    let segments = path.starts_with('/')
        && path[1..].split('/').all(|segment| !segment.is_empty() && segment.bytes().all(unreserved));
    if path != "/" && !segments {
        return Err(ConfigException::new(format!(
            "ws_server_path is / or /<segment>/..., letters, digits, . _ ~ and -, not {path}"
        )));
    }
    Ok(path.to_string())
}

/// Whether `o` is `https?://[A-Za-z0-9.-]+(:[0-9]{1,5})?`.
fn origin(o: &str) -> bool {
    let Some(rest) = o.strip_prefix("https://").or_else(|| o.strip_prefix("http://")) else { return false };
    let (host, port) = match rest.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (rest, None),
    };
    !host.is_empty()
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && port.is_none_or(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

fn ws_origins(raw: &ConfSettings) -> Result<Vec<String>, ConfigException> {
    let mut out = Vec::new();
    // `\s` of a Java pattern: space, tab, line feed, vertical tab, form feed, carriage return.
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ',');
    for o in text(raw, "ws_origins").unwrap_or("").split(space) {
        if o.is_empty() {
            continue;
        }
        if !origin(o) {
            return Err(ConfigException::new(format!(
                "ws_origins lists origins, https://host or https://host:port, not {o}"
            )));
        }
        out.push(o.to_string());
    }
    Ok(out)
}

impl HostSettings {
    pub fn read(raw: &ConfSettings) -> Result<HostSettings, ConfigException> {
        let stop_countdown_seconds = integer(raw, "stop_countdown_seconds", 0)?;
        if stop_countdown_seconds < 0 {
            return Err(ConfigException::new(format!(
                "stop_countdown_seconds is 0 or more, not {stop_countdown_seconds}"
            )));
        }
        let login_reads_per_second = integer(raw, "login_reads_per_second", LOGIN_READS_PER_SECOND)?;
        if login_reads_per_second < 0 {
            return Err(ConfigException::new(format!(
                "login_reads_per_second is 0 or more, not {login_reads_per_second}"
            )));
        }
        let bind_address = match text(raw, "bind_address") {
            None => None,
            Some(v) => Some(trusted::literal(v).ok_or_else(|| {
                ConfigException::new(format!("bind_address is an address literal, 127.0.0.1 or ::1, not {v}"))
            })?),
        };
        let audit_log = boolean(raw, "audit_log").unwrap_or(true);
        let audit_movements = boolean(raw, "audit_movements").unwrap_or(false);
        // Settings.java:299-317.
        let crash_dir_cap_mb = integer(raw, "crash_dir_cap_mb", 256)?;
        if crash_dir_cap_mb < 1 {
            return Err(ConfigException::new(format!("crash_dir_cap_mb is 1 or more, not {crash_dir_cap_mb}")));
        }
        let crash_dir = text(raw, "crash_dir").map(str::to_string);
        let inbound_ring_mb = integer(raw, "inbound_ring_mb", 32)?;
        if !(1..=2047).contains(&inbound_ring_mb) {
            return Err(ConfigException::new(format!("inbound_ring_mb is 1 to 2047, not {inbound_ring_mb}")));
        }
        let inbound_log_mb = match raw.get("inbound_log_mb").map(fastrsc_java::string::trim) {
            None => 10_240,
            Some(v) => v.parse::<i64>().map_err(|_| ConfigException::new(format!("For input string: \"{v}\"")))?,
        };
        if inbound_log_mb < 64 {
            return Err(ConfigException::new(format!("inbound_log_mb is 64 or more, not {inbound_log_mb}")));
        }
        let inbound_log_dir = text(raw, "inbound_log_dir").map(str::to_string);
        let client_addresses = ClientAddresses::read(|k| raw.get(k)).map_err(|e| ConfigException::new(e.0))?;
        Ok(HostSettings {
            audit_log,
            audit_movements,
            crash_dir,
            crash_dir_cap_mb,
            inbound_ring_mb,
            inbound_log_dir,
            inbound_log_mb,
            stop_countdown_seconds,
            bind_address,
            client_addresses,
            ws_server_path: ws_server_path(raw)?,
            ws_origins: ws_origins(raw)?,
            login_reads_per_second,
            hosted_engine_socket: text(raw, "hosted_engine_socket").map(str::to_string),
        })
    }
}
