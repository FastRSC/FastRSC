//! `fastrsc.backbone.admin.LoginHistoryReads`: the login history's reads for staff (V6__login_history.sql), newest
//! first, a page at a time: a character's, an account's or an address's sessions, who was online at a time, the
//! refused logins, an account's addresses and an address's accounts. Only `StaffReads` calls them, which decides by
//! the deployment's staff rules who may read them and what of them (`StaffView`): `admin` false leaves out every
//! field that names an address or a device ([`ADMIN_FIELDS`]: the IP, the port, the X-Forwarded-For, the client's
//! uid).

use crate::accounts::{self, Error};
use crate::json::Value;
use crate::order::{self, Columns, Sorted, Type};
use fastrsc_backbone::database::Database;
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_server::fault::{Fault, Kind};
use std::sync::LazyLock;
use tokio_postgres::Row;

/// The fields a reader below the admin rank never gets, of a session's and a refusal's.
pub const ADMIN_FIELDS: [&str; 4] = ["ip", "port", "forwardedFor", "clientUid"];
pub const DEFAULT_LIMIT: i32 = 50;
pub const MAX_LIMIT: i32 = 500;
/// The shortest prefixes a read by address takes: a /8 of IPv4, a /16 of IPv6.
pub const MIN_V4_PREFIX: i32 = 8;
pub const MIN_V6_PREFIX: i32 = 16;

/// `BadCursor`'s class, which the admin API answers as a bad request: a cursor that does not read.
pub const BAD_CURSOR: &str = "fastrsc.backbone.admin.LoginHistoryReads$BadCursor";

pub struct LoginHistoryReads {
    db: Database,
}

/// A page: its items, newest first, and the cursor of the next page, none after the last.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub items: Vec<Value>,
    pub next: Option<String>,
}

/// What a read of sessions is filtered by; each none for none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub character: Option<i64>,
    pub account: Option<String>,
    pub ip: Option<Range>,
    pub world: Option<i32>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub user: Option<i64>,
}

/// An address range as `inet` compares host addresses: an address alone (lo = hi), or a prefix's first and last
/// address, the text of each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Range {
    pub lo: String,
    pub hi: String,
}

impl Range {
    /// `text`: an IPv4 or IPv6 literal, or one with `/n`, its prefix of n bits, at least [`MIN_V4_PREFIX`] or
    /// [`MIN_V6_PREFIX`]. An `IllegalArgumentException` for anything else.
    pub fn of(text: &str) -> Result<Range, Fault> {
        let t = fastrsc_java::string::strip(text);
        let slash = t.find('/');
        let literal = slash.map_or(t, |s| &t[..s]);
        let not = || Fault::illegal_argument(format!("ip is an IPv4 or IPv6 address, or one with /prefix: {text}"));
        if literal.is_empty() || literal.contains('%') {
            return Err(not());
        }
        let b = of_literal(literal).ok_or_else(not)?;
        let bits = b.len() as i32 * 8;
        let mut prefix = bits;
        if let Some(s) = slash {
            prefix = fastrsc_java::number::parse_int(&t[s + 1..], 10)
                .map_err(|_| Fault::illegal_argument(format!("ip's prefix is a number of bits: {text}")))?;
            let least = if b.len() == 4 { MIN_V4_PREFIX } else { MIN_V6_PREFIX };
            if prefix < least || prefix > bits {
                return Err(Fault::illegal_argument(format!("ip's prefix is {least} to {bits} bits: {text}")));
            }
        }
        let value = b.iter().fold(0u128, |v, x| v << 8 | u128::from(*x));
        let host = (1u128 << (bits - prefix)) - 1;
        let lo = value & !host;
        let hi = lo | host;
        Ok(Range { lo: address(lo, b.len()), hi: address(hi, b.len()) })
    }
}

/// `InetAddress.getByAddress(…).getHostAddress()` of the low `length` bytes of `v`: an IPv4-mapped IPv6 address is
/// its IPv4 one, as `getByAddress` makes it.
fn address(v: u128, length: usize) -> String {
    let bytes: Vec<u8> = (0..length).rev().map(|i| (v >> (8 * i)) as u8).collect();
    let dotted = |b: &[u8]| format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]);
    if length == 4 {
        return dotted(&bytes);
    }
    if bytes[..10].iter().all(|x| *x == 0) && bytes[10] == 0xff && bytes[11] == 0xff {
        return dotted(&bytes[12..]);
    }
    (0..8)
        .map(|g| format!("{:x}", u16::from(bytes[2 * g]) << 8 | u16::from(bytes[2 * g + 1])))
        .collect::<Vec<_>>()
        .join(":")
}

/// `InetAddress.ofLiteral`'s bytes: the literal as IPv4 (`IPAddressUtil.textToNumericFormatV4`), else as IPv6
/// (`Inet6Address.parseAddressString`, square brackets taken off, an IPv4-mapped one its IPv4 bytes); none for
/// neither. A zone is refused before it gets here.
fn of_literal(s: &str) -> Option<Vec<u8>> {
    if let Some(v4) = text_to_numeric_v4(s) {
        return Some(v4.to_vec());
    }
    let units: Vec<char> = s.chars().collect();
    let inner: &[char] = if units.len() > 2 && units[0] == '[' && units[units.len() - 1] == ']' {
        &units[1..units.len() - 1]
    } else {
        &units
    };
    if inner.is_empty() {
        return None;
    }
    let v6 = text_to_numeric_v6(inner)?;
    if v6[..10].iter().all(|x| *x == 0) && v6[10] == 0xff && v6[11] == 0xff {
        return Some(v6[12..].to_vec());
    }
    Some(v6.to_vec())
}

/// `IPAddressUtil.textToNumericFormatV4`: one to four decimal parts, the last filling the bytes left.
fn text_to_numeric_v4(src: &str) -> Option<[u8; 4]> {
    let len = src.encode_utf16().count();
    if len == 0 || len > 15 {
        return None;
    }
    let mut res = [0u8; 4];
    let mut tmp: i64 = 0;
    let mut curr = 0usize;
    let mut new_octet = true;
    for c in src.chars() {
        if c == '.' {
            if new_octet || !(0..=0xff).contains(&tmp) || curr == 3 {
                return None;
            }
            res[curr] = tmp as u8;
            curr += 1;
            tmp = 0;
            new_octet = true;
        } else {
            let digit = c.to_digit(10).filter(|_| c.is_ascii_digit())?;
            tmp = tmp * 10 + i64::from(digit);
            new_octet = false;
        }
    }
    if new_octet || tmp < 0 || tmp >= 1i64 << ((4 - curr) * 8) {
        return None;
    }
    for (i, slot) in res.iter_mut().enumerate().skip(curr) {
        *slot = (tmp >> (8 * (3 - i))) as u8;
    }
    Some(res)
}

/// `IPAddressUtil.textToNumericFormatV6` of a literal with no zone, before the IPv4-mapped bytes are taken out.
fn text_to_numeric_v6(srcb: &[char]) -> Option<[u8; 16]> {
    if srcb.len() < 2 {
        return None;
    }
    let mut dst = [0u8; 16];
    let n = srcb.len();
    let mut colonp: Option<usize> = None;
    let mut i = 0;
    let mut j = 0;
    if srcb[i] == ':' {
        i += 1;
        if srcb[i] != ':' {
            return None;
        }
    }
    let mut curtok = i;
    let mut saw_xdigit = false;
    let mut val: u32 = 0;
    while i < n {
        let ch = srcb[i];
        i += 1;
        if let Some(d) = ch.to_digit(16).filter(|_| ch.is_ascii_hexdigit()) {
            val = val << 4 | d;
            if val > 0xffff {
                return None;
            }
            saw_xdigit = true;
            continue;
        }
        if ch == ':' {
            curtok = i;
            if !saw_xdigit {
                if colonp.is_some() {
                    return None;
                }
                colonp = Some(j);
                continue;
            } else if i == n {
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
        if ch == '.' && j + 4 <= 16 {
            let ia4: String = srcb[curtok..n].iter().collect();
            if ia4.matches('.').count() != 3 {
                return None;
            }
            let v4 = text_to_numeric_v4(&ia4)?;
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
        let moved = j - at;
        if j == 16 {
            return None;
        }
        for k in 1..=moved {
            dst[16 - k] = dst[at + moved - k];
            dst[at + moved - k] = 0;
        }
        j = 16;
    }
    (j == 16).then_some(dst)
}

/// `new BadCursor(cursor)`: a cursor that does not read, an `IllegalArgumentException`.
fn bad_cursor(cursor: &str) -> Fault {
    Fault::new(Kind::Runtime, BAD_CURSOR, Some(format!("before is a cursor a page gave as its next: {cursor}")))
}

const SESSION: &str = "SELECT s.instance, s.seq, s.login_ms, s.world, r.name, s.account_id, a.username, s.character_id, s.username, s.ip, s.port, s.websocket, s.tls, s.user_agent, s.origin, s.forwarded_for, s.client_family, s.client_version, s.android, s.client_uid, s.client_hash, s.reconnect, s.response, s.login_x, s.login_y, s.login_combat, s.login_total, s.login_coins, s.login_wealth, s.login_played_ms, s.logout_ms, s.logout_reason, s.logout_detail, s.logout_estimated, s.logout_x, s.logout_y, s.logout_combat, s.logout_total, s.logout_coins, s.logout_wealth, s.logout_played_ms, s.user_id";
const SESSION_FROM: &str =
    " FROM game_session_log s LEFT JOIN accounts a ON a.id = s.account_id LEFT JOIN realms r ON r.id = s.realm";
const ORDER: &str = " ORDER BY s.login_ms DESC, s.instance DESC, s.seq DESC LIMIT ?";

/// How many columns [`SESSION`] selects.
const SESSION_COLUMNS: usize = 42;

/// The staff page's orders of a user's sessions: by login, newest first, until another is asked for; by how long each
/// lasted, the open ones the longest, the earliest login first among them; by its end as the page names it, an open
/// one's `online`; by address (for those who see addresses alone) as `inet` orders them.
pub static USER_SESSIONS: LazyLock<Columns> = LazyLock::new(|| {
    Columns::of(
        "login",
        vec![
            order::key("s.login_ms", Type::Long),
            order::key("s.instance", Type::Long),
            order::key("s.seq", Type::Long),
        ],
        vec![
            order::column("login", true, vec![order::key("s.login_ms", Type::Long)]),
            order::column("account", false, vec![order::key("lower(coalesce(a.username, s.username))", Type::Text)]),
            order::column("world", false, vec![order::key("s.world", Type::Long)]),
            order::column(
                "lasted",
                true,
                vec![
                    order::key("s.logout_ms IS NULL", Type::Bool),
                    order::key(
                        "CASE WHEN s.logout_ms IS NULL THEN -s.login_ms ELSE s.logout_ms - s.login_ms END",
                        Type::Long,
                    ),
                ],
            ),
            order::column(
                "end",
                false,
                vec![order::or_empty(
                    "CASE WHEN s.logout_ms IS NULL THEN 'online' ELSE s.logout_reason::text END",
                    Type::Text,
                )],
            ),
            order::column(
                "client",
                false,
                vec![order::or_empty("lower(s.client_family)", Type::Text), order::key("s.client_version", Type::Long)],
            ),
            order::column("ip", false, vec![order::or_empty("s.net", Type::Inet)]),
        ],
    )
});

impl LoginHistoryReads {
    pub fn new(db: Database) -> LoginHistoryReads {
        LoginHistoryReads { db }
    }

    /// Sessions as `f` filters them, a page of `limit` from `before`.
    pub fn sessions(&self, f: &Filter, before: Option<&str>, limit: i32, admin: bool) -> Result<Page, Error> {
        let cursor = cursor(before, 3)?;
        accounts::snapshot(&self.db, |c| {
            let mut w = String::new();
            let mut args: Vec<P> = Vec::new();
            if let Some(character) = f.character {
                and(&mut w, "s.character_id = ?", &mut args, [P::Long(character)]);
            }
            if let Some(account) = &f.account {
                and(
                    &mut w,
                    "s.account_id = (SELECT id FROM accounts WHERE lower(username) = lower(?))",
                    &mut args,
                    [P::str(account)],
                );
            }
            if let Some(user) = f.user {
                and(&mut w, "s.user_id = ?", &mut args, [P::Long(user)]);
            }
            if let Some(ip) = &f.ip {
                and(&mut w, "s.net BETWEEN ?::inet AND ?::inet", &mut args, [P::str(&ip.lo), P::str(&ip.hi)]);
            }
            if let Some(world) = f.world {
                and(&mut w, "s.world = ?", &mut args, [P::Int(world)]);
            }
            if let Some(from) = f.from {
                and(&mut w, "s.login_ms >= ?", &mut args, [P::Long(from)]);
            }
            if let Some(to) = f.to {
                and(&mut w, "s.login_ms < ?", &mut args, [P::Long(to)]);
            }
            session_cursor(&mut w, &mut args, cursor.as_deref());
            session_page(c, &format!("{SESSION}{SESSION_FROM}{w}{ORDER}"), args, limit, admin)
        })
    }

    /// The user's sessions in `sort`'s order, a page after `cursor` (the last page's, of the same order).
    pub fn user_sessions(
        &self,
        user: i64,
        sort: &Sorted,
        cursor: Option<&str>,
        limit: i32,
        admin: bool,
    ) -> Result<Page, Error> {
        self.sorted("s.user_id", user, sort, cursor, limit, admin)
    }

    /// The character's sessions in `sort`'s order, as [`LoginHistoryReads::user_sessions`].
    pub fn character_sessions(
        &self,
        character: i64,
        sort: &Sorted,
        cursor: Option<&str>,
        limit: i32,
        admin: bool,
    ) -> Result<Page, Error> {
        self.sorted("s.character_id", character, sort, cursor, limit, admin)
    }

    fn sorted(
        &self,
        column: &str,
        id: i64,
        sort: &Sorted,
        cursor: Option<&str>,
        limit: i32,
        admin: bool,
    ) -> Result<Page, Error> {
        let after = match cursor {
            Some(cursor) => Some(sort.open(cursor)?),
            None => None,
        };
        accounts::snapshot(&self.db, |c| {
            let mut items = Vec::new();
            let mut next = None;
            let sql = format!(
                "{SESSION}{}{SESSION_FROM} WHERE {column} = ?{}{} LIMIT ?",
                sort.select(),
                if after.is_none() { String::new() } else { format!(" AND {}", sort.after()) },
                sort.order_by()
            );
            let mut p = vec![P::Long(id)];
            if let Some(after) = &after {
                sort.bind(&mut p, after);
            }
            p.push(P::Int(limit + 1));
            let mut last: Option<Vec<Value>> = None;
            for rs in c.query(&sql, &p)? {
                if items.len() == limit as usize {
                    next = Some(sort.cursor(last.as_deref().unwrap_or(&[])));
                    break;
                }
                last = Some(sort.read(&rs, SESSION_COLUMNS + 1)?);
                items.push(session(&rs, admin)?);
            }
            Ok(Page { items, next })
        })
    }

    /// The sessions open at wall ms `at`, on `world` or every world, a page from `before`.
    pub fn online(
        &self,
        at: i64,
        world: Option<i32>,
        before: Option<&str>,
        limit: i32,
        admin: bool,
    ) -> Result<Page, Error> {
        let cursor = cursor(before, 3)?;
        accounts::snapshot(&self.db, |c| {
            let mut w = String::new();
            let mut args: Vec<P> = Vec::new();
            // The span's own expression, so the GiST serves it; the login's bound prunes the months after.
            and(&mut w, "int8range(s.login_ms, s.logout_ms) @> ?::bigint", &mut args, [P::Long(at)]);
            and(&mut w, "s.login_ms <= ?", &mut args, [P::Long(at)]);
            if let Some(world) = world {
                and(&mut w, "s.world = ?", &mut args, [P::Int(world)]);
            }
            session_cursor(&mut w, &mut args, cursor.as_deref());
            session_page(c, &format!("{SESSION}{SESSION_FROM}{w}{ORDER}"), args, limit, admin)
        })
    }

    /// Refused logins of the name `name` (as typed, any case), from `ip`, in a time range, a page from `before`.
    #[allow(clippy::too_many_arguments)]
    pub fn refusals(
        &self,
        name: Option<&str>,
        ip: Option<&Range>,
        from: Option<i64>,
        to: Option<i64>,
        before: Option<&str>,
        limit: i32,
        admin: bool,
    ) -> Result<Page, Error> {
        let cursor = cursor(before, 2)?;
        accounts::snapshot(&self.db, |c| {
            let mut w = String::new();
            let mut args: Vec<P> = Vec::new();
            if let Some(name) = name {
                and(&mut w, "lower(f.name) = lower(?)", &mut args, [P::str(name)]);
            }
            if let Some(ip) = ip {
                and(&mut w, "f.net BETWEEN ?::inet AND ?::inet", &mut args, [P::str(&ip.lo), P::str(&ip.hi)]);
            }
            if let Some(from) = from {
                and(&mut w, "f.at_ms >= ?", &mut args, [P::Long(from)]);
            }
            if let Some(to) = to {
                and(&mut w, "f.at_ms < ?", &mut args, [P::Long(to)]);
            }
            if let Some(cursor) = &cursor {
                and(&mut w, "(f.at_ms, f.id) < (?, ?)", &mut args, [P::Long(cursor[0]), P::Long(cursor[1])]);
            }
            args.push(P::Int(limit + 1));
            let mut items: Vec<Value> = Vec::new();
            let mut next = None;
            for rs in c.query(&format!("{REFUSAL}{w} ORDER BY f.at_ms DESC, f.id DESC LIMIT ?"), &args)? {
                if items.len() == limit as usize {
                    let last = items.last().expect("a page of at least one item");
                    next = Some(format!("{}:{}", shown(last.get("at")), shown(last.get("id"))));
                    break;
                }
                items.push(refusal(&rs, admin)?);
            }
            Ok(Page { items, next })
        })
    }

    /// The addresses the account `account`'s sessions came from, the latest first: each with its sessions, its first
    /// and its last login. For the admin rank alone.
    pub fn addresses_of(
        &self,
        account: &str,
        from: Option<i64>,
        to: Option<i64>,
        limit: i32,
    ) -> Result<Vec<Value>, Error> {
        accounts::snapshot(&self.db, |c| {
            let mut w =
                String::from(" WHERE s.account_id = (SELECT id FROM accounts WHERE lower(username) = lower(?))");
            let mut args = vec![P::str(account)];
            bounds(&mut w, &mut args, from, to);
            args.push(P::Int(limit));
            let mut out = Vec::new();
            for rs in c.query(
                &format!(
                    "SELECT s.ip, count(*), min(s.login_ms), max(s.login_ms) FROM game_session_log s{w} GROUP BY s.ip ORDER BY max(s.login_ms) DESC, s.ip LIMIT ?"
                ),
                &args,
            )? {
                let mut o = Value::map();
                o.put("ip", get::opt_string(&rs, 1)?);
                o.put("sessions", get::long(&rs, 2)?);
                o.put("firstLogin", get::long(&rs, 3)?);
                o.put("lastLogin", get::long(&rs, 4)?);
                out.push(o);
            }
            Ok(out)
        })
    }

    /// The accounts whose sessions came from `ip` (an address or a prefix), the latest first: each with its sessions,
    /// its first and its last login, and the addresses of the range it used. For the admin rank alone.
    pub fn accounts_on(&self, ip: &Range, from: Option<i64>, to: Option<i64>, limit: i32) -> Result<Vec<Value>, Error> {
        accounts::snapshot(&self.db, |c| {
            let mut w = String::from(" WHERE s.net BETWEEN ?::inet AND ?::inet");
            let mut args = vec![P::str(&ip.lo), P::str(&ip.hi)];
            bounds(&mut w, &mut args, from, to);
            args.push(P::Int(limit));
            let mut out = Vec::new();
            for rs in c.query(
                &format!(
                    "SELECT s.account_id, a.username, count(*), min(s.login_ms), max(s.login_ms), array_agg(DISTINCT s.ip ORDER BY s.ip) FROM game_session_log s LEFT JOIN accounts a ON a.id = s.account_id{w} GROUP BY s.account_id, a.username ORDER BY max(s.login_ms) DESC, s.account_id LIMIT ?"
                ),
                &args,
            )? {
                let mut o = Value::map();
                o.put("accountId", get::long(&rs, 1)?);
                o.put("account", get::opt_string(&rs, 2)?);
                o.put("sessions", get::long(&rs, 3)?);
                o.put("firstLogin", get::long(&rs, 4)?);
                o.put("lastLogin", get::long(&rs, 5)?);
                let ips: Vec<Value> = get::strings(&rs, 6)?.into_iter().map(Value::from).collect();
                o.put("ips", Value::List(ips));
                out.push(o);
            }
            Ok(out)
        })
    }
}

const REFUSAL: &str = "SELECT f.id, f.at_ms, f.world, r.name, f.name, f.account_id, f.character_id, f.refusal, f.response, f.reconnect, f.ip, f.port, f.websocket, f.tls, f.user_agent, f.origin, f.forwarded_for, f.client_family, f.client_version, f.android, f.client_uid, f.client_hash FROM login_refusals f LEFT JOIN realms r ON r.id = f.realm";

/// A value as Java's string concatenation writes it.
fn shown(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "null".to_string(),
        Some(Value::Long(l)) => l.to_string(),
        Some(Value::Str(s)) => s.clone(),
        Some(other) => crate::json::write(other),
    }
}

fn bounds(w: &mut String, args: &mut Vec<P>, from: Option<i64>, to: Option<i64>) {
    if let Some(from) = from {
        and(w, "s.login_ms >= ?", args, [P::Long(from)]);
    }
    if let Some(to) = to {
        and(w, "s.login_ms < ?", args, [P::Long(to)]);
    }
}

fn session_cursor(w: &mut String, args: &mut Vec<P>, cursor: Option<&[i64]>) {
    if let Some(cursor) = cursor {
        and(
            w,
            "(s.login_ms, s.instance, s.seq) < (?, ?, ?)",
            args,
            [P::Long(cursor[0]), P::Long(cursor[1]), P::Long(cursor[2])],
        );
    }
}

fn session_page(c: &mut Conn, sql: &str, mut args: Vec<P>, limit: i32, admin: bool) -> Result<Page, Error> {
    args.push(P::Int(limit + 1));
    let mut items = Vec::new();
    let mut next = None;
    let mut last: Option<[i64; 3]> = None;
    for rs in c.query(sql, &args)? {
        if items.len() == limit as usize {
            let l = last.expect("a page of at least one item");
            next = Some(format!("{}:{}:{}", l[0], l[1], l[2]));
            break;
        }
        last = Some([
            get::long(&rs, labelled(&rs, "login_ms"))?,
            get::long(&rs, labelled(&rs, "instance"))?,
            i64::from(get::int(&rs, labelled(&rs, "seq"))?),
        ]);
        items.push(session(&rs, admin)?);
    }
    Ok(Page { items, next })
}

/// The 1-based column `label` names, the first of that label: `ResultSet`'s `findColumn`.
fn labelled(rs: &Row, label: &str) -> usize {
    rs.columns().iter().position(|c| c.name() == label).map_or(0, |i| i + 1)
}

fn object(rs: &Row, column: usize) -> Result<Value, Error> {
    Ok(get::opt_long(rs, column)?.map_or(Value::Null, Value::Long))
}

fn session(rs: &Row, admin: bool) -> Result<Value, Error> {
    let mut o = Value::map();
    o.put("id", format!("{}-{}", get::long(rs, 1)?, get::int(rs, 2)?));
    let login = get::long(rs, 3)?;
    o.put("world", get::int(rs, 4)?);
    o.put("realm", get::opt_string(rs, 5)?);
    o.put("accountId", get::long(rs, 6)?);
    o.put("account", get::opt_string(rs, 7)?);
    o.put("characterId", get::long(rs, 8)?);
    o.put("username", get::opt_string(rs, 9)?);
    o.put("userId", object(rs, 42)?);
    o.put("loginAt", login);
    let logout = get::opt_long(rs, 31)?;
    o.put("logoutAt", logout);
    o.put("durationMs", logout.map(|l| l - login));
    o.put("end", get::opt_label(rs, 32)?);
    o.put("endDetail", get::opt_string(rs, 33)?);
    o.put("endEstimated", get::bool(rs, 34)?);
    o.put("reconnect", get::bool(rs, 22)?);
    o.put("response", get::int(rs, 23)?);
    if admin {
        o.put("ip", get::opt_string(rs, 10)?);
        o.put("port", get::int(rs, 11)?);
        o.put("forwardedFor", get::opt_string(rs, 16)?);
    }
    o.put("client", client(rs, 12, 17, admin)?);
    o.put("atLogin", figures(rs, 24)?);
    o.put("atLogout", if logout.is_none() { Value::Null } else { figures(rs, 35)? });
    Ok(o)
}

/// The client's fields: the transport at `transport` (websocket, tls, user agent, origin), the client's at `family`.
fn client(rs: &Row, transport: usize, family: usize, admin: bool) -> Result<Value, Error> {
    let mut o = Value::map();
    o.put("webSocket", get::bool(rs, transport)?);
    o.put("tls", get::opt_bool(rs, transport + 1)?);
    o.put("userAgent", get::opt_string(rs, transport + 2)?);
    o.put("origin", get::opt_string(rs, transport + 3)?);
    o.put("family", get::opt_string(rs, family)?);
    o.put("version", get::int(rs, family + 1)?);
    o.put("android", get::bool(rs, family + 2)?);
    if admin {
        o.put("clientUid", object(rs, family + 3)?);
    }
    o.put("hash", get::opt_string(rs, family + 4)?);
    Ok(o)
}

/// The seven figures from column `at`: tile, combat, total, coins, wealth, play time; null where none was kept.
fn figures(rs: &Row, at: usize) -> Result<Value, Error> {
    let mut o = Value::map();
    o.put("x", object(rs, at)?);
    o.put("y", object(rs, at + 1)?);
    o.put("combat", object(rs, at + 2)?);
    o.put("totalLevel", object(rs, at + 3)?);
    o.put("coins", object(rs, at + 4)?);
    o.put("wealth", object(rs, at + 5)?);
    o.put("playedMs", object(rs, at + 6)?);
    Ok(o)
}

fn refusal(rs: &Row, admin: bool) -> Result<Value, Error> {
    let mut o = Value::map();
    o.put("id", get::long(rs, 1)?);
    o.put("at", get::long(rs, 2)?);
    o.put("world", get::int(rs, 3)?);
    o.put("realm", get::opt_string(rs, 4)?);
    o.put("name", get::opt_string(rs, 5)?);
    o.put("accountId", object(rs, 6)?);
    o.put("characterId", object(rs, 7)?);
    o.put("refusal", get::opt_label(rs, 8)?);
    o.put("response", get::int(rs, 9)?);
    o.put("reconnect", get::bool(rs, 10)?);
    if admin {
        o.put("ip", get::opt_string(rs, 11)?);
        o.put("port", get::int(rs, 12)?);
        o.put("forwardedFor", get::opt_string(rs, 17)?);
    }
    o.put("client", client(rs, 13, 18, admin)?);
    Ok(o)
}

fn and<const N: usize>(w: &mut String, condition: &str, args: &mut Vec<P>, values: [P; N]) {
    w.push_str(if w.is_empty() { " WHERE " } else { " AND " });
    w.push_str(condition);
    args.extend(values);
}

/// A cursor's `parts` numbers, none for none.
fn cursor(before: Option<&str>, parts: usize) -> Result<Option<Vec<i64>>, Error> {
    let Some(before) = before.filter(|b| !b.is_empty()) else {
        return Ok(None);
    };
    let s = fastrsc_java::regex::split_char(before, ':', 0);
    if s.len() != parts {
        return Err(bad_cursor(before).into());
    }
    let mut out = Vec::with_capacity(parts);
    for x in s {
        out.push(fastrsc_java::number::parse_long(x, 10).map_err(|_| bad_cursor(before))?);
    }
    Ok(Some(out))
}
