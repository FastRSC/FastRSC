//! `fastrsc.backbone.store.LoginHistoryRows`: the login history's rows of a batch written in one transaction, a
//! session's open and close together where both are in it: the opens and their closes into `game_session_log`, the
//! closes of sessions opened before by an update, the refusals into `login_refusals`. Text loses its NUL characters,
//! which Postgres's text cannot hold, to U+FFFD.

use crate::sql::{Conn, Failure, P, SqlError};
use fastrsc_server::persist::login_history::{Client, CloseRow, OpenRow, Refused, Row, Session, Snapshot};
use std::collections::HashMap;

const SESSION_COLUMNS: &str = "login_ms, instance, seq, world, realm, account_id, character_id, username, ip, net, \
    port, websocket, tls, user_agent, origin, forwarded_for, client_family, client_version, android, client_uid, \
    client_hash, reconnect, response, login_x, login_y, login_combat, login_total, login_coins, login_wealth, \
    login_played_ms, logout_ms, logout_reason, logout_detail, logout_x, logout_y, logout_combat, logout_total, \
    logout_coins, logout_wealth, logout_played_ms";

fn insert_session() -> String {
    format!(
        "INSERT INTO game_session_log ({SESSION_COLUMNS}, user_id) SELECT ?, ?, ?, ?, ?, ch.account_id, ch.id, ?, ?, \
         ?::inet, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?::session_end, ?, ?, ?, ?, ?, ?, ?, \
         ?, a.user_id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE ch.id = ? ON CONFLICT \
         (instance, seq, login_ms) DO NOTHING"
    )
}

const CLOSE_SESSION: &str = "UPDATE game_session_log SET logout_ms = greatest(login_ms, ?), logout_reason = \
    ?::session_end, logout_detail = ?, logout_estimated = false, logout_x = ?, logout_y = ?, logout_combat = ?, \
    logout_total = ?, logout_coins = ?, logout_wealth = ?, logout_played_ms = ? WHERE instance = ? AND seq = ? AND \
    login_ms = ?";

const INSERT_REFUSAL: &str = "INSERT INTO login_refusals (at_ms, world, realm, name, account_id, character_id, \
    refusal, response, reconnect, ip, net, port, websocket, tls, user_agent, origin, forwarded_for, client_family, \
    client_version, android, client_uid, client_hash) VALUES (?, ?, ?, ?, (SELECT id FROM accounts WHERE \
    lower(username) = lower(?)), ?, ?::login_refusal, ?, ?, ?, ?::inet, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";

/// `rows` of `world` of `realm`, of this boot's `instance`, in `c`'s transaction (LoginHistoryRows.java:59-151).
pub fn write(c: &mut Conn, world: i32, realm: i16, instance: i64, rows: &[Row]) -> Result<(), Failure> {
    // LinkedHashMaps by session: a later open of a session replaces the earlier in place.
    let mut opens: Vec<&OpenRow> = Vec::new();
    let mut open_at: HashMap<Session, usize> = HashMap::new();
    let mut closed_with: HashMap<Session, &CloseRow> = HashMap::new();
    let mut closes: Vec<&CloseRow> = Vec::new();
    let mut refusals: Vec<&Refused> = Vec::new();
    for r in rows {
        match r {
            Row::Open(o) => match open_at.get(&o.session) {
                Some(&i) => opens[i] = o,
                None => {
                    open_at.insert(o.session, opens.len());
                    opens.push(o);
                }
            },
            Row::Close(k) => {
                if open_at.contains_key(&k.session) {
                    closed_with.insert(k.session, k);
                } else {
                    closes.push(k);
                }
            }
            Row::Refused(f) => refusals.push(f),
        }
    }
    if !opens.is_empty() {
        let mut batch = Vec::with_capacity(opens.len());
        for o in &opens {
            let k = closed_with.get(&o.session);
            let mut p = vec![
                P::Long(o.session.login_ms),
                P::Long(instance),
                P::Int(o.session.seq),
                P::Int(world),
                P::Short(realm),
                P::Str(text(Some(&o.username))),
            ];
            client(&mut p, &o.client);
            p.push(P::Bool(o.reconnect));
            p.push(P::Int(o.response));
            snapshot(&mut p, o.at.as_ref());
            match k {
                None => {
                    p.push(P::NullLong);
                    p.push(P::Str(None));
                    p.push(P::Str(None));
                    snapshot(&mut p, None);
                }
                Some(k) => {
                    p.push(P::Long(k.logout_ms.max(o.session.login_ms)));
                    p.push(P::Str(Some(k.end.db().to_string())));
                    p.push(P::Str(text(k.detail.as_deref())));
                    snapshot(&mut p, k.at.as_ref());
                }
            }
            p.push(P::Long(o.character_id));
            batch.push(p);
        }
        c.batch(&insert_session(), &batch)?;
    }
    if !closes.is_empty() {
        let mut batch = Vec::with_capacity(closes.len());
        for k in &closes {
            let mut p =
                vec![P::Long(k.logout_ms), P::Str(Some(k.end.db().to_string())), P::Str(text(k.detail.as_deref()))];
            snapshot(&mut p, k.at.as_ref());
            p.push(P::Long(instance));
            p.push(P::Int(k.session.seq));
            p.push(P::Long(k.session.login_ms));
            batch.push(p);
        }
        c.batch(CLOSE_SESSION, &batch)?;
    }
    if !refusals.is_empty() {
        let mut batch = Vec::with_capacity(refusals.len());
        for f in &refusals {
            let mut p = vec![
                P::Long(f.at_ms),
                P::Int(world),
                P::Short(realm),
                P::Str(text(Some(&f.name))),
                P::Str(text(Some(&f.name))),
                if f.character_id == 0 { P::NullLong } else { P::Long(f.character_id) },
                P::Str(Some(refusal(f.response).to_string())),
                P::Int(f.response),
                P::Bool(f.reconnect),
            ];
            client(&mut p, &f.client);
            batch.push(p);
        }
        // An INSERT … VALUES the driver rewrites into multi-row inserts.
        c.insert_batch(INSERT_REFUSAL, &batch)?;
    }
    Ok(())
}

fn client(p: &mut Vec<P>, cl: &Client) {
    p.push(P::Str(text(cl.ip.as_deref())));
    p.push(P::Str(cl.ip.as_deref().and_then(net)));
    p.push(P::Int(cl.port));
    p.push(P::Bool(cl.web_socket));
    p.push(cl.tls.map_or(P::NullBool, P::Bool));
    p.push(P::Str(text(cl.user_agent.as_deref())));
    p.push(P::Str(text(cl.origin.as_deref())));
    p.push(P::Str(text(cl.forwarded_for.as_deref())));
    p.push(P::Str(cl.family.clone()));
    p.push(P::Int(cl.version));
    p.push(P::Bool(cl.android));
    p.push(cl.uid.map_or(P::NullLong, P::Long));
    p.push(P::Str(text(cl.hash.as_deref())));
}

fn snapshot(p: &mut Vec<P>, s: Option<&Snapshot>) {
    p.push(s.map_or(P::NullInt, |s| P::Int(s.x)));
    p.push(s.map_or(P::NullInt, |s| P::Int(s.y)));
    p.push(s.and_then(|s| s.combat).map_or(P::NullInt, P::Int));
    p.push(s.map_or(P::NullInt, |s| P::Int(s.total)));
    p.push(s.and_then(|s| s.coins).map_or(P::NullLong, P::Long));
    p.push(s.and_then(|s| s.wealth).map_or(P::NullLong, P::Long));
    p.push(s.and_then(|s| s.played_ms).map_or(P::NullLong, P::Long));
}

/// The `login_refusal` a response is stored as (LoginHistoryRows.java:182-197).
pub fn refusal(response: i32) -> &'static str {
    match response {
        0 => "database_error",
        3 => "invalid_credentials",
        4 => "already_logged_in",
        5 => "client_outdated",
        6 => "ip_in_use",
        7 => "attempts_exceeded",
        11 => "banned",
        12 => "banned_permanently",
        14 => "world_full",
        15 => "members_only",
        24 => "not_accepting",
        _ => "other",
    }
}

/// The address an IP's text is as `inet`, its zone and brackets let go; none for no literal (`net`,
/// LoginHistoryRows.java:204-218).
pub fn net(ip: &str) -> Option<String> {
    if ip.is_empty() {
        return None;
    }
    let mut literal = if ip.starts_with('[') && ip.ends_with(']') && ip.len() > 1 { &ip[1..ip.len() - 1] } else { ip };
    if let Some(scope) = literal.find('%') {
        literal = &literal[..scope];
    }
    of_literal(literal)
}

/// `InetAddress.ofLiteral(literal).getHostAddress()` (LoginHistoryRows.java:201): an IPv4 literal as `Inet4Address.ofLiteral` reads one (one to
/// four decimal parts, the last filling the bytes left), else an IPv6 one as `Inet6Address.ofLiteral` does, square
/// brackets taken off; none where neither reads it.
fn of_literal(literal: &str) -> Option<String> {
    let units: Vec<u16> = literal.encode_utf16().collect();
    if let Some(v4) = text_to_numeric_v4(&units) {
        return Some(std::net::Ipv4Addr::from(v4).to_string());
    }
    let mut units = units.as_slice();
    if units.first() == Some(&u16::from(b'[')) && units.len() > 2 && units.last() == Some(&u16::from(b']')) {
        units = &units[1..units.len() - 1];
    }
    match text_to_numeric_v6(units)? {
        Bytes::V4(v4) => Some(std::net::Ipv4Addr::from(v4).to_string()),
        Bytes::V6(v6) => Some(
            (0..8)
                .map(|i| format!("{:x}", (u16::from(v6[2 * i]) << 8) | u16::from(v6[2 * i + 1])))
                .collect::<Vec<_>>()
                .join(":"),
        ),
    }
}

/// `IPAddressUtil.parseAsciiDigit`: an ASCII digit of the radix, else -1.
fn digit(ch: u16, radix: u32) -> i64 {
    char::from_u32(u32::from(ch)).filter(char::is_ascii).and_then(|c| c.to_digit(radix)).map_or(-1, i64::from)
}

/// `IPAddressUtil.textToNumericFormatV4`.
fn text_to_numeric_v4(src: &[u16]) -> Option<[u8; 4]> {
    let mut res = [0u8; 4];
    let mut tmp: i64 = 0;
    let mut curr = 0usize;
    let mut new_octet = true;
    if src.is_empty() || src.len() > 15 {
        return None;
    }
    for &c in src {
        if c == u16::from(b'.') {
            if new_octet || !(0..=0xff).contains(&tmp) || curr == 3 {
                return None;
            }
            res[curr] = tmp as u8;
            curr += 1;
            tmp = 0;
            new_octet = true;
        } else {
            let d = digit(c, 10);
            if d < 0 {
                return None;
            }
            tmp = tmp * 10 + d;
            new_octet = false;
        }
    }
    if new_octet || tmp < 0 || tmp >= (1i64 << ((4 - curr) * 8)) {
        return None;
    }
    for (i, byte) in res.iter_mut().enumerate().skip(curr) {
        *byte = (tmp >> (8 * (3 - i))) as u8;
    }
    Some(res)
}

enum Bytes {
    V4([u8; 4]),
    V6([u8; 16]),
}

/// `IPAddressUtil.textToNumericFormatV6`, of a literal without a scope (the caller took it off): an IPv4-mapped
/// address as its IPv4 bytes.
fn text_to_numeric_v6(src: &[u16]) -> Option<Bytes> {
    if src.len() < 2 {
        return None;
    }
    let colon = u16::from(b':');
    let mut dst = [0u8; 16];
    let mut colonp: Option<usize> = None;
    let (mut i, mut j) = (0usize, 0usize);
    if src[i] == colon {
        i += 1;
        if src[i] != colon {
            return None;
        }
    }
    let mut curtok = i;
    let mut saw_xdigit = false;
    let mut val: i64 = 0;
    while i < src.len() {
        let ch = src[i];
        i += 1;
        let chval = digit(ch, 16);
        if chval != -1 {
            val = (val << 4) | chval;
            if val > 0xffff {
                return None;
            }
            saw_xdigit = true;
            continue;
        }
        if ch == colon {
            curtok = i;
            if !saw_xdigit {
                if colonp.is_some() {
                    return None;
                }
                colonp = Some(j);
                continue;
            } else if i == src.len() {
                return None;
            }
            if j + 2 > 16 {
                return None;
            }
            dst[j] = (val >> 8) as u8;
            dst[j + 1] = val as u8;
            j += 2;
            saw_xdigit = false;
            val = 0;
            continue;
        }
        if ch == u16::from(b'.') && j + 4 <= 16 {
            let ia4 = &src[curtok..];
            if ia4.iter().filter(|&&c| c == u16::from(b'.')).count() != 3 {
                return None;
            }
            let v4 = text_to_numeric_v4(ia4)?;
            dst[j..j + 4].copy_from_slice(&v4);
            j += 4;
            saw_xdigit = false;
            break;
        }
        return None;
    }
    if saw_xdigit {
        if j + 2 > 16 {
            return None;
        }
        dst[j] = (val >> 8) as u8;
        dst[j + 1] = val as u8;
        j += 2;
    }
    if let Some(at) = colonp {
        let n = j - at;
        if j == 16 {
            return None;
        }
        for k in 1..=n {
            dst[16 - k] = dst[at + n - k];
            dst[at + n - k] = 0;
        }
        j = 16;
    }
    if j != 16 {
        return None;
    }
    // `convertFromIPv4MappedAddress`.
    if dst[..10].iter().all(|&b| b == 0) && dst[10] == 0xff && dst[11] == 0xff {
        return Some(Bytes::V4([dst[12], dst[13], dst[14], dst[15]]));
    }
    Some(Bytes::V6(dst))
}

/// Whether a write failed for what a row holds, a data exception or an integrity constraint's (SQL states 22, 23),
/// rather than for the database (`refusedRow`, LoginHistoryRows.java:220-228).
pub fn refused_row(e: &SqlError) -> bool {
    e.state.as_deref().is_some_and(|s| s.starts_with("22") || s.starts_with("23"))
}

fn text(s: Option<&str>) -> Option<String> {
    s.map(|s| s.replace('\0', "\u{FFFD}"))
}

/// A row as the Java record's `toString` writes it, for the log line of a row dropped.
pub fn java_string(r: &Row) -> String {
    match r {
        Row::Open(o) => format!(
            "OpenRow[session={}, characterId={}, username={}, client={}, reconnect={}, response={}, at={}]",
            session(&o.session),
            o.character_id,
            o.username,
            client_string(&o.client),
            o.reconnect,
            o.response,
            snapshot_string(o.at.as_ref())
        ),
        Row::Close(k) => format!(
            "CloseRow[session={}, logoutMs={}, end={}, detail={}, at={}]",
            session(&k.session),
            k.logout_ms,
            fastrsc_java::string::to_upper_case(k.end.db()),
            or_null(k.detail.as_ref()),
            snapshot_string(k.at.as_ref())
        ),
        Row::Refused(f) => format!(
            "RefusedRow[atMs={}, name={}, characterId={}, client={}, reconnect={}, response={}]",
            f.at_ms,
            f.name,
            f.character_id,
            client_string(&f.client),
            f.reconnect,
            f.response
        ),
    }
}

fn or_null<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or("null".to_string(), |v| v.to_string())
}

fn session(s: &Session) -> String {
    format!("Session[seq={}, loginMs={}]", s.seq, s.login_ms)
}

fn client_string(c: &Client) -> String {
    format!(
        "Client[ip={}, port={}, webSocket={}, tls={}, userAgent={}, origin={}, forwardedFor={}, family={}, \
         version={}, android={}, uid={}, hash={}]",
        or_null(c.ip.as_ref()),
        c.port,
        c.web_socket,
        or_null(c.tls),
        or_null(c.user_agent.as_ref()),
        or_null(c.origin.as_ref()),
        or_null(c.forwarded_for.as_ref()),
        or_null(c.family.as_ref()),
        c.version,
        c.android,
        or_null(c.uid),
        or_null(c.hash.as_ref())
    )
}

fn snapshot_string(s: Option<&Snapshot>) -> String {
    s.map_or("null".to_string(), |s| {
        format!(
            "Snapshot[x={}, y={}, combat={}, total={}, coins={}, wealth={}, playedMs={}]",
            s.x,
            s.y,
            or_null(s.combat),
            s.total,
            or_null(s.coins),
            or_null(s.wealth),
            or_null(s.played_ms)
        )
    })
}
