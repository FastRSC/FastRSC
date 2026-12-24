//! `fastrsc.backbone.admin.Launchers`: the launcher's and runners' sessions (docs/launcher.md §4): one session token
//! per sign-in, of the `launcher` or the `runner` kind, each signed in by a device code (RFC 8628) whose user code its
//! user types on the website: no approval is a click alone. The token opens every character of its user in every
//! realm, as a login's password, and the launcher's API; it lasts until it goes unused for its idle time. A sign-in
//! waiting is a `launcher_grants` row, its device code kept as its SHA-256. Revoking a session logs out the characters
//! it logged in (`game_sessions.token_hash`). Every time is the database's clock.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

use base64::Engine;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::sql::{Conn, P, SqlError, get};
use fastrsc_backbone::store::session_token_rows::{self, IN_USE, NOW_MS};
use fastrsc_server::fault::Fault;
use fastrsc_server::login::session_tokens;
use sha2::{Digest, Sha256};

use crate::accounts::{self, Accounts, Clock, Error, Refusal, Refused, refuse};

/// How many times a user code may be looked up, its approval among them, before it is spent.
pub const CODE_LOOKS: i32 = 5;
/// How many codes a user may type that no sign-in waits with, in [`MISS_WINDOW_MS`].
pub const MISSES: i32 = 10;
pub const MISS_WINDOW_MS: i64 = 10 * 60_000;
/// The most characters of a session's label.
pub const LABEL_MAX: usize = 64;
/// A device code's user code: 8 letters with no look-alikes, typed as `ABCD-EFGH` (RFC 8628 §6.1).
pub const USER_CODE_LETTERS: &str = "BCDFGHJKLMNPQRSTVWXZ";

/// Each user's codes typed that no sign-in waits with, in the window that started at `start`.
#[derive(Default)]
struct Misses {
    start: i64,
    count: i32,
}

pub struct Launchers {
    accounts: Weak<Accounts>,
    db: Database,
    clock: Clock,
    misses: Mutex<HashMap<i64, Arc<Mutex<Misses>>>>,
}

/// `Launchers.Session`: a session of a user's, as their list shows it: its handle (`id`, the column's), kind, label,
/// when it was made and last used, and from where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub created_ms: i64,
    pub last_used_ms: i64,
    pub last_ip: String,
}

/// `Launchers.SignedIn`: a session signed in: its handle, label and token, which only this answer carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedIn {
    pub handle: String,
    pub label: String,
    pub token: String,
}

/// `Launchers.Resolved`: the session a token names: its handle, its user, its kind and its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub handle: String,
    pub user: i64,
    pub kind: String,
    pub label: String,
}

/// `Launchers.Device`: a device code issued: the code the launcher or runner polls with, and the code its user types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub device_code: String,
    pub user_code: String,
}

/// `Launchers.Pending`: a sign-in waiting for its user's approval: its label, the address it asked from, and how long
/// ago it asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub label: String,
    pub ip: String,
    pub age_ms: i64,
}

/// `Launchers.Poll`: a device code's poll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Poll {
    /// Not approved yet.
    Pending,
    /// Polled again before its interval.
    SlowDown,
    /// Unknown, lapsed, or taken before.
    Expired,
    /// Refused by the user it was shown to.
    Denied,
    /// Approved: the session.
    Approved(SignedIn),
}

/// `Launchers.TooManyTries`: too many codes typed that no sign-in waits with: try again once the window is over.
pub fn too_many_tries() -> Refused {
    Refused::new(Refusal::Forbidden, "too many codes tried: try again in a few minutes")
}

impl Launchers {
    pub(crate) fn new(accounts: Weak<Accounts>, db: Database, clock: Clock) -> Launchers {
        Launchers { accounts, db, clock, misses: Mutex::new(HashMap::new()) }
    }

    fn accounts(&self) -> Arc<Accounts> {
        self.accounts.upgrade().expect("the launchers' accounts outlive them")
    }

    /// A device code for a sign-in of kind `kind` (`launcher` or `runner`) called `label`, asking from `ip`, open for
    /// `ttl_ms`: the code it polls [`Launchers::poll`] with, and the code its user types on the website
    /// ([`Launchers::link`]). Refused for a kind or label out of shape ([`Refusal::Rules`]).
    pub fn device(&self, kind: &str, label: Option<&str>, ip: Option<&str>, ttl_ms: i64) -> Result<Device, Error> {
        if kind != "launcher" && kind != "runner" {
            return refuse(Refusal::Rules, "a sign-in is a launcher's or a runner's");
        }
        let l = label_of(label)?;
        accounts::tx(&self.db, |c| {
            lapse(c)?;
            let mut attempt = 0;
            loop {
                let code = secret()?;
                let user = user_code()?;
                let n = c.update(
                    &format!(
                        "INSERT INTO launcher_grants (code_hash, kind, user_code, label, ip, created_ms, expires_ms) VALUES (?, ?, ?, ?, ?, {NOW_MS}, {NOW_MS} + ?) ON CONFLICT (user_code) DO NOTHING"
                    ),
                    &[
                        P::Bytes(Some(sha256(&code))),
                        P::str(kind),
                        P::str(&user),
                        P::str(&l),
                        P::str(ip.unwrap_or("")),
                        P::Long(ttl_ms),
                    ],
                )?;
                if n == 1 {
                    return Ok(Device { device_code: code, user_code: format!("{}-{}", &user[..4], &user[4..]) });
                }
                if attempt > 8 {
                    return Err(Error::Thrown(Fault::illegal_state("no free user code")));
                }
                attempt += 1;
            }
        })
    }

    /// The sign-in waiting with user code `user_code` (any case, spaces and dashes ignored): its label, the address it
    /// asked from and how long ago, and, with `approve`, approved by user `user`. Refused alike, with no word of why,
    /// for a code unknown, lapsed, approved before or looked up more than [`CODE_LOOKS`] times, which spends it
    /// ([`Refusal::NotFound`]); to a banned user ([`Refusal::Forbidden`]); and to a user who has typed [`MISSES`] codes
    /// that matched none within [`MISS_WINDOW_MS`] ([`too_many_tries`]).
    pub fn link(&self, user: i64, user_code: Option<&str>, approve: bool) -> Result<Pending, Error> {
        let code = typed(user_code);
        let now = (self.clock)();
        let m = self.miss(user, now)?;
        let found = accounts::tx(&self.db, |c| {
            if banned(c, user, now)? {
                return refuse(Refusal::Forbidden, "a banned user signs in nothing");
            }
            let rows = c.query(
                &format!(
                    "UPDATE launcher_grants SET looks = looks + 1 WHERE user_code = ? AND user_id IS NULL AND expires_ms > {NOW_MS} RETURNING label, ip, {NOW_MS} - created_ms, looks"
                ),
                &[P::str(&code)],
            )?;
            let Some(rs) = rows.first() else {
                return Ok(None);
            };
            let pending =
                Pending { label: get::string(rs, 1)?, ip: get::string(rs, 2)?, age_ms: get::long(rs, 3)?.max(0) };
            let looks = get::int(rs, 4)?;
            if looks > CODE_LOOKS {
                c.update("DELETE FROM launcher_grants WHERE user_code = ?", &[P::str(&code)])?;
                return Ok(None);
            }
            if approve {
                c.update(
                    "UPDATE launcher_grants SET user_id = ? WHERE user_code = ?",
                    &[P::Long(user), P::str(&code)],
                )?;
            }
            Ok(Some(pending))
        })?;
        let Some(found) = found else {
            return Err(not_waiting());
        };
        hit(&m);
        Ok(found)
    }

    /// The sign-in waiting with user code `user_code` refused by user `user`, which spends the code: its poll answers
    /// [`Poll::Denied`]. Refused as [`Launchers::link`] refuses.
    pub fn deny(&self, user: i64, user_code: Option<&str>) -> Result<(), Error> {
        let code = typed(user_code);
        let m = self.miss(user, (self.clock)())?;
        let denied = accounts::tx(&self.db, |c| {
            Ok(c.update(
                &format!(
                    "UPDATE launcher_grants SET denied = true, user_id = ? WHERE user_code = ? AND user_id IS NULL AND expires_ms > {NOW_MS}"
                ),
                &[P::Long(user), P::str(&code)],
            )?)
        })?;
        if denied == 0 {
            return Err(not_waiting());
        }
        hit(&m);
        Ok(())
    }

    /// A miss of user `user`'s counted before the lookup it may be, so lookups at once never pass [`MISSES`];
    /// [`hit`] takes it back. Refused once the window holds [`MISSES`].
    fn miss(&self, user: i64, now: i64) -> Result<Arc<Mutex<Misses>>, Error> {
        let m = self.misses.lock().unwrap_or_else(|e| e.into_inner()).entry(user).or_default().clone();
        {
            let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
            if now - g.start >= MISS_WINDOW_MS {
                g.start = now;
                g.count = 0;
            }
            if g.count >= MISSES {
                return Err(too_many_tries().into());
            }
            g.count += 1;
        }
        Ok(m)
    }

    /// A launcher's or runner's poll with device code `device_code`, at most once each `interval_ms`: pending, too
    /// soon, lapsed, or, once approved, its session (used from `ip`, open until unused for `idle_ms`), which spends the
    /// code.
    pub fn poll(
        &self,
        device_code: Option<&str>,
        ip: Option<&str>,
        interval_ms: i64,
        idle_ms: i64,
    ) -> Result<Poll, Error> {
        let Some(device_code) = device_code.filter(|d| code_shaped(d)) else {
            return Ok(Poll::Expired);
        };
        let now = (self.clock)();
        let hash = sha256(device_code);
        accounts::tx(&self.db, |c| {
            let rows = c.query(
                &format!(
                    "SELECT user_id, label, polled_ms > {NOW_MS} - ?, kind, denied FROM launcher_grants WHERE code_hash = ? AND expires_ms > {NOW_MS} FOR UPDATE"
                ),
                &[P::Long(interval_ms), P::Bytes(Some(hash.clone()))],
            )?;
            let Some(rs) = rows.first() else {
                return Ok(Poll::Expired);
            };
            let user = get::opt_long(rs, 1)?;
            let label = get::string(rs, 2)?;
            let early = get::bool(rs, 3)?;
            let kind = get::string(rs, 4)?;
            let denied = get::bool(rs, 5)?;
            c.update(
                &format!("UPDATE launcher_grants SET polled_ms = {NOW_MS} WHERE code_hash = ?"),
                &[P::Bytes(Some(hash.clone()))],
            )?;
            let Some(user) = user else {
                return Ok(if early { Poll::SlowDown } else { Poll::Pending });
            };
            c.update("DELETE FROM launcher_grants WHERE code_hash = ?", &[P::Bytes(Some(hash.clone()))])?;
            if denied {
                return Ok(Poll::Denied);
            }
            if banned(c, user, now)? {
                return Ok(Poll::Expired);
            }
            let m = session_token_rows::mint_session(c, user, &kind, &label, ip, idle_ms)?;
            Ok(Poll::Approved(SignedIn { handle: m.handle, label, token: m.token }))
        })
    }

    /// The session whose token is `token`, used now from `ip`: kept open for its idle time from now. None for a token
    /// of no launcher's or runner's session, and for one lapsed.
    pub fn resolve(&self, token: Option<&str>, ip: Option<&str>) -> Result<Option<Resolved>, Error> {
        let Some(token) = token.filter(|t| session_tokens::shaped(t)) else {
            return Ok(None);
        };
        let hash = session_tokens::digest(token).to_vec();
        accounts::tx(&self.db, |c| {
            let rows = c.query(
                &format!(
                    "UPDATE session_tokens SET last_used_ms = {NOW_MS}, last_ip = ?, expires_ms = {NOW_MS} + idle_ms WHERE token_hash = ? AND kind IN ('launcher', 'runner') AND expires_ms > {NOW_MS} RETURNING handle, user_id, kind, label"
                ),
                &[P::str(ip.unwrap_or("")), P::Bytes(Some(hash.clone()))],
            )?;
            match rows.first() {
                Some(rs) => Ok(Some(Resolved {
                    handle: get::string(rs, 1)?,
                    user: get::long(rs, 2)?,
                    kind: get::string(rs, 3)?,
                    label: get::string(rs, 4)?,
                })),
                None => Ok(None),
            }
        })
    }

    /// The session of handle `handle` of user `user` called `label` from now, as kept ([`label_of`]): the label kept;
    /// none for none of theirs. Refused for a label out of shape ([`Refusal::Rules`]).
    pub fn relabel(&self, user: i64, handle: &str, label: Option<&str>) -> Result<Option<String>, Error> {
        let l = label_of(label)?;
        accounts::tx(&self.db, |c| {
            let rows = c.query(
                "UPDATE session_tokens SET label = ? WHERE handle = ? AND user_id = ? AND kind IN ('launcher', 'runner') RETURNING label",
                &[P::str(&l), P::str(handle), P::Long(user)],
            )?;
            match rows.first() {
                Some(rs) => Ok(Some(get::string(rs, 1)?)),
                None => Ok(None),
            }
        })
    }

    /// User `user`'s launcher and runner sessions, the one used last first.
    pub fn sessions(&self, user: i64) -> Result<Vec<Session>, Error> {
        accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            // A lapsed one still in use is listed, so it can be revoked: keepOpen leaves none, but a world out of reach may.
            for rs in c.query(
                &format!(
                    "SELECT handle, kind, label, created_ms, last_used_ms, last_ip FROM session_tokens t WHERE user_id = ? AND kind IN ('launcher', 'runner') AND (expires_ms > {NOW_MS} OR {IN_USE}) ORDER BY last_used_ms DESC, id DESC"
                ),
                &[P::Long(user)],
            )? {
                out.push(Session {
                    id: get::string(&rs, 1)?,
                    kind: get::string(&rs, 2)?,
                    label: get::string(&rs, 3)?,
                    created_ms: get::long(&rs, 4)?,
                    last_used_ms: get::long(&rs, 5)?,
                    last_ip: get::string(&rs, 6)?,
                });
            }
            Ok(out)
        })
    }

    /// The session of handle `handle` of user `user` revoked, and the characters it logged in logged out where they
    /// play (`Accounts::log_out`); false for none of theirs.
    pub fn revoke(&self, user: i64, handle: &str) -> Result<bool, Error> {
        let kicked = accounts::tx(&self.db, |c| {
            let opened = session_token_rows::opened_by(
                c,
                "t.handle = ? AND t.user_id = ? AND t.kind IN ('launcher', 'runner')",
                &[P::str(handle), P::Long(user)],
            )?;
            let n = c.update(
                "DELETE FROM session_tokens WHERE handle = ? AND user_id = ? AND kind IN ('launcher', 'runner')",
                &[P::str(handle), P::Long(user)],
            )?;
            Ok(if n > 0 { Some(opened) } else { None })
        })?;
        let Some(kicked) = kicked else {
            return Ok(false);
        };
        self.log_out(&kicked, "session revoked")?;
        Ok(true)
    }

    /// The characters `names` logged out where they play, each by `why` (`Accounts::log_out`); a name gone meanwhile
    /// is passed.
    pub fn log_out(&self, names: &[String], why: &str) -> Result<(), Error> {
        let accounts = self.accounts();
        for name in names {
            match accounts.log_out(name, Some(why)) {
                Ok(_) => {}
                // renamed or deleted since: nothing of it plays under that name
                Err(Error::Refused(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

fn typed(user_code: Option<&str>) -> String {
    let kept: String = user_code
        .unwrap_or("")
        .chars()
        .filter(|c| *c != '-' && !matches!(*c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r'))
        .collect();
    fastrsc_java::string::to_upper_case(&kept)
}

fn not_waiting() -> Error {
    Error::Refused(Refused::new(Refusal::NotFound, "that code is not one waiting: check it and try again"))
}

fn hit(m: &Mutex<Misses>) {
    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
    g.count = (g.count - 1).max(0);
}

/// `Launchers.label`: a session's label as kept: stripped, 1 to [`LABEL_MAX`] characters, none a control character,
/// an invisible formatting one (Unicode's Cf, the bidirectional controls among them, which could make a page show
/// another name than the label's), or a line or paragraph separator; refused ([`Refusal::Rules`]) otherwise.
pub fn label_of(label: Option<&str>) -> Result<String, Error> {
    let l = fastrsc_java::string::strip(label.unwrap_or(""));
    if l.is_empty() || fastrsc_java::string::length(l) > LABEL_MAX || l.chars().any(|c| hidden(c as u32)) {
        return refuse(
            Refusal::Rules,
            format!(
                "a machine's name is 1 to {LABEL_MAX} characters, with no control or invisible formatting character"
            ),
        );
    }
    Ok(l.to_string())
}

/// `Character.isISOControl`, or of `Character.getType` `FORMAT`, `LINE_SEPARATOR` or `PARAGRAPH_SEPARATOR`.
fn hidden(cp: u32) -> bool {
    cp <= 0x1F
        || (0x7F..=0x9F).contains(&cp)
        || cp == 0x2028
        || cp == 0x2029
        || FORMAT.iter().any(|&(first, last)| (first..=last).contains(&cp))
}

/// The code points of `Character.FORMAT` (Unicode's Cf) under JDK 27, by `tests/vectors/LauncherLabels.java`.
const FORMAT: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

/// The approvals lapsed deleted, and the launcher's and runners' sessions lapsed and in use nowhere.
fn lapse(c: &mut Conn) -> Result<(), SqlError> {
    c.update(&format!("DELETE FROM launcher_grants WHERE expires_ms <= {NOW_MS}"), &[])?;
    session_token_rows::sweep(c)?;
    Ok(())
}

fn banned(c: &mut Conn, user: i64, now: i64) -> Result<bool, SqlError> {
    let rows = c.query("SELECT banned_until_ms FROM users WHERE id = ?", &[P::Long(user)])?;
    let Some(rs) = rows.first() else {
        return Ok(true);
    };
    let banned = get::long(rs, 1)?;
    Ok(banned == -1 || banned > now)
}

/// `SecureRandom.nextInt(bound)` of the operating system's random bytes, by `Random.nextInt`'s rule.
fn next_int(bound: i32) -> Result<i32, Error> {
    let next31 = || -> Result<i32, Error> {
        let mut b = [0u8; 4];
        getrandom::fill(&mut b).map_err(|e| Error::Thrown(Fault::illegal_state(format!("no random bytes: {e}"))))?;
        Ok((u32::from_be_bytes(b) >> 1) as i32)
    };
    let m = bound - 1;
    let mut r = next31()?;
    if bound & m == 0 {
        return Ok(((i64::from(bound) * i64::from(r)) >> 31) as i32);
    }
    let mut u = r;
    loop {
        r = u % bound;
        if u.wrapping_sub(r).wrapping_add(m) >= 0 {
            return Ok(r);
        }
        u = next31()?;
    }
}

fn user_code() -> Result<String, Error> {
    let letters = USER_CODE_LETTERS.as_bytes();
    let mut out = String::with_capacity(8);
    for _ in 0..8 {
        out.push(letters[next_int(letters.len() as i32)? as usize] as char);
    }
    Ok(out)
}

/// 256 random bits, base64url without padding: 43 characters.
fn secret() -> Result<String, Error> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|e| Error::Thrown(Fault::illegal_state(format!("no random bytes: {e}"))))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b))
}

/// `[A-Za-z0-9_-]{43}`.
fn code_shaped(code: &str) -> bool {
    code.len() == 43 && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// SHA-256 of the code's US-ASCII bytes: a code is base64url, all ASCII.
fn sha256(s: &str) -> Vec<u8> {
    Sha256::digest(s.as_bytes()).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A vectors line's text: `\\`, `\r`, `\n` and `\xHH` unescaped.
    fn unescape(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next().expect("an escape") {
                '\\' => out.push('\\'),
                'r' => out.push('\r'),
                'n' => out.push('\n'),
                'x' => {
                    let hex: String = chars.by_ref().take(2).collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).expect("hex")).expect("a character"));
                }
                e => panic!("escape \\{e}"),
            }
        }
        out
    }

    fn escape(s: &str) -> String {
        let mut b = String::new();
        for c in s.chars() {
            match c {
                '\\' => b.push_str("\\\\"),
                '\r' => b.push_str("\\r"),
                '\n' => b.push_str("\\n"),
                c if (c as u32) < 0x20 || c as u32 == 0x7f => b.push_str(&format!("\\x{:02x}", c as u32)),
                c => b.push(c),
            }
        }
        b
    }

    fn answer(r: Result<String, Error>) -> String {
        match r {
            Ok(s) => format!("= {}", escape(&s)),
            Err(Error::Refused(r)) => format!("! {}", escape(r.message())),
            Err(e) => panic!("{e}"),
        }
    }

    fn input(s: &str) -> Option<String> {
        if s == "null" { None } else { Some(unescape(s)) }
    }

    /// Every code point's label and the labels and codes of tests/vectors/LauncherLabels.java, as Java's
    /// `Launchers.label` and `typed` answer them. A lone surrogate, which no Rust string holds, Java keeps.
    #[test]
    fn labels_and_codes_are_javas() {
        let frozen = include_str!("../tests/vectors/launcher_labels.pairs");
        let mut out = Vec::new();
        let mut start = None;
        for cp in 0..=0x11_0000u32 {
            let refused = char::from_u32(cp).is_some_and(|c| label_of(Some(&format!("a{c}"))).is_err());
            match (refused, start) {
                (true, None) => start = Some(cp),
                (false, Some(first)) => {
                    out.push(format!("hidden {first:X} {:X}", cp - 1));
                    start = None;
                }
                _ => {}
            }
        }
        let mut lines = frozen.lines().skip_while(|l| l.starts_with("hidden "));
        while let Some(line) = lines.next() {
            out.push(line.to_string());
            lines.next().expect("an answer");
            if let Some(l) = line.strip_prefix("label ? ") {
                out.push(answer(label_of(input(l).as_deref())));
            } else if let Some(c) = line.strip_prefix("typed ? ") {
                out.push(answer(Ok(typed(input(c).as_deref()))));
            } else {
                panic!("{line}");
            }
        }
        assert_eq!(frozen.lines().collect::<Vec<_>>(), out);
    }
}
