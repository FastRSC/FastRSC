//! `MapToken.java`: a map link's token (docs/2026-11-24-world-map.md §7.2): who the website says the link's page is,
//! signed by a key of `map_token_keys`, `m1.<key id>.<payload>.<HMAC-SHA256>`, base64url without padding, the payload a
//! JSON object. Nothing in it opens a game login.
//! The characters a link may play (`ctl`, §7.8): a deliberate deviation (design §2, D-map-control).

use crate::chat_line;
use crate::json::{Node, Value};
use base64::Engine as _;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use sha2::{Digest, Sha256};

/// The audiences a token names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Audience {
    Public,
    Owner,
    Staff,
    Site,
}

impl Audience {
    pub fn wire(self) -> &'static str {
        match self {
            Audience::Public => "public",
            Audience::Owner => "owner",
            Audience::Staff => "staff",
            Audience::Site => "site",
        }
    }

    fn of(wire: &str) -> Result<Audience, TokenError> {
        [Audience::Public, Audience::Owner, Audience::Staff, Audience::Site]
            .into_iter()
            .find(|a| a.wire() == wire)
            .ok_or_else(|| TokenError::Refused(format!("no audience {wire}")))
    }
}

/// A token's lifetime, seconds.
pub const LIFETIME_S: i64 = 120;
/// How far a world's clock may be behind the website's.
pub const SKEW_S: i64 = 30;
/// The prefix of every token of this format.
pub const PREFIX: &str = "m1.";
/// The longest token read, in UTF-16 units.
pub const MAX_LENGTH: usize = 8192;
/// A key's length, bytes.
pub const KEY_BYTES: usize = 32;

/// A token not taken: `Refused` its reason, which a link's ERROR names (`MapToken.Refused`); `Failed` an accessor's
/// failure on a payload signed but not of the shape Java reads (Jackson's `JsonNodeException`, which Java lets through
/// as it is).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenError {
    Refused(String),
    Failed(String),
}

impl std::fmt::Display for TokenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenError::Refused(m) | TokenError::Failed(m) => f.write_str(m),
        }
    }
}

fn refused<T>(why: &str) -> Result<T, TokenError> {
    Err(TokenError::Refused(why.to_string()))
}

/// The token's fields, as `MapToken.java`'s record components.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapToken {
    pub realm: String,
    pub audience: Audience,
    pub login: Option<String>,
    pub characters: Vec<String>,
    pub group: i32,
    pub chat: bool,
    pub pms: bool,
    pub details: bool,
    pub follows: Vec<String>,
    pub control: Vec<String>,
    pub session: Option<String>,
    pub checked_ms: i64,
    pub expires: i64,
}

/// Java's `Base64.getUrlDecoder()`: padding taken or not, the last unit's spare bits not checked.
const URL_DECODER: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new()
        .with_encode_padding(false)
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

fn b64(b: &[u8]) -> String {
    URL_DECODER.encode(b)
}

/// HMAC-SHA256 of `signed`'s UTF-8 under `key`.
fn mac(key: &[u8], signed: &str) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(k.map(|b| b ^ 0x36));
    inner.update(signed.as_bytes());
    let mut outer = Sha256::new();
    outer.update(k.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// `MessageDigest.isEqual`: constant time over the expected's length.
fn is_equal(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// `Long.parseLong`: an optional sign and decimal digits within a long.
fn parse_long(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
    if digits.is_empty() || !digits.chars().all(|c| fastrsc_java::character::digit(c as u32, 10) >= 0) {
        return None;
    }
    let neg = s.starts_with('-');
    let mut v: i64 = 0;
    for c in digits.chars() {
        let d = i64::from(fastrsc_java::character::digit(c as u32, 10));
        v = v.checked_mul(10)?;
        v = if neg { v.checked_sub(d)? } else { v.checked_add(d)? };
    }
    Some(v)
}

impl MapToken {
    /// Whether the link may play `name`: [`MapToken::control`] names it, as [`chat_line::name`] folds a name.
    pub fn may_control(&self, name: &str) -> bool {
        let folded = chat_line::name(name);
        self.control.iter().any(|c| chat_line::name(c) == folded)
    }

    /// Whether a staff token may follow `name` live.
    pub fn may_follow(&self, name: &str) -> bool {
        if self.audience != Audience::Staff {
            return false;
        }
        let folded = chat_line::name(name);
        self.follows.iter().any(|f| f == "*" || chat_line::name(f) == folded)
    }

    /// Whether `token` is shaped as a map token, unread.
    pub fn shaped(token: &str) -> bool {
        token.starts_with(PREFIX)
    }

    /// `t` signed by key `key_id`, `key` its bytes.
    pub fn sign(&self, key_id: i64, key: &[u8]) -> String {
        let strings = |v: &[String]| Value::Array(v.iter().map(|s| Value::str(s.as_str())).collect());
        let mut p = vec![("r", Value::str(self.realm.as_str())), ("a", Value::str(self.audience.wire()))];
        if let Some(l) = &self.login {
            p.push(("l", Value::str(l.as_str())));
        }
        if !self.characters.is_empty() {
            p.push(("c", strings(&self.characters)));
        }
        if self.audience == Audience::Staff {
            p.push(("g", Value::Int(i64::from(self.group))));
            p.push((
                "rd",
                Value::Array(vec![Value::Bool(self.chat), Value::Bool(self.pms), Value::Bool(self.details)]),
            ));
            if !self.follows.is_empty() {
                p.push(("f", strings(&self.follows)));
            }
        }
        if !self.control.is_empty() {
            p.push(("ctl", strings(&self.control)));
        }
        if let Some(s) = &self.session {
            p.push(("s", Value::str(s.as_str())));
            p.push(("k", Value::Int(self.checked_ms)));
        }
        p.push(("e", Value::Int(self.expires)));
        let head = format!("{PREFIX}{key_id}.{}", b64(Value::object(p).to_json().as_bytes()));
        let sig = b64(&mac(key, &head));
        format!("{head}.{sig}")
    }

    /// `token` read: signed by a key `keys` has, of `realm`, not lapsed at `now_s`, and lapsing no later than
    /// [`LIFETIME_S`] and [`SKEW_S`] after it.
    pub fn verify(
        token: &str,
        realm: &str,
        now_s: i64,
        keys: &dyn Fn(i64) -> Option<Vec<u8>>,
    ) -> Result<MapToken, TokenError> {
        if fastrsc_java::string::length(token) > MAX_LENGTH || !MapToken::shaped(token) {
            return refused("not a map token");
        }
        let dot1 = token[PREFIX.len()..].find('.').map(|i| i + PREFIX.len());
        let dot2 = dot1.and_then(|d| token[d + 1..].find('.').map(|i| i + d + 1));
        let (Some(dot1), Some(dot2)) = (dot1, dot2) else { return refused("not a map token") };
        if token[dot2 + 1..].contains('.') {
            return refused("not a map token");
        }
        let Some(key_id) = parse_long(&token[PREFIX.len()..dot1]) else { return refused("not a map token") };
        let Some(key) = keys(key_id) else {
            return refused("the token's key is unknown: ask the website for another");
        };
        let (Ok(given), Ok(payload)) =
            (URL_DECODER.decode(&token[dot2 + 1..]), URL_DECODER.decode(&token[dot1 + 1..dot2]))
        else {
            return refused("not a map token");
        };
        if !is_equal(&given, &mac(&key, &token[..dot2])) {
            return refused("the token's signature does not hold");
        }
        let Ok(p) = Node::parse_bytes(&payload) else { return refused("not a map token") };
        let failed = |e: crate::json::NodeError| TokenError::Failed(e.0);
        let strings = |a: &Node| -> Result<Vec<String>, TokenError> {
            let mut out = Vec::new();
            if a.is_array() {
                for n in a.elements() {
                    out.push(n.as_string().map_err(failed)?);
                }
            }
            Ok(out)
        };
        let realm_of = p.path("r").as_string_or("");
        let audience = Audience::of(&p.path("a").as_string_or(""))?;
        let t = MapToken {
            realm: realm_of,
            audience,
            login: if p.has_non_null("l") { Some(p.path("l").as_string().map_err(failed)?) } else { None },
            characters: strings(p.path("c"))?,
            group: p.path("g").as_int_or(-1),
            chat: p.path("rd").at(0).as_boolean_or(false),
            pms: p.path("rd").at(1).as_boolean_or(false),
            details: p.path("rd").at(2).as_boolean_or(false),
            follows: strings(p.path("f"))?,
            control: strings(p.path("ctl"))?,
            session: if p.has_non_null("s") { Some(p.path("s").as_string().map_err(failed)?) } else { None },
            checked_ms: p.path("k").as_long_or(0),
            expires: p.path("e").as_long_or(0),
        };
        if t.realm != realm {
            return refused("the token is another realm's");
        }
        if t.expires < now_s {
            return refused("the token has lapsed: ask the website for another");
        }
        if t.expires > now_s + LIFETIME_S + SKEW_S {
            return Err(TokenError::Refused(format!(
                "the token lapses too late: no token lasts more than {LIFETIME_S} s"
            )));
        }
        if matches!(t.audience, Audience::Owner | Audience::Staff) == t.login.is_none() {
            return refused("not a map token");
        }
        if !t.control.is_empty() && t.session.is_none() {
            return refused("not a map token");
        }
        Ok(t)
    }
}
