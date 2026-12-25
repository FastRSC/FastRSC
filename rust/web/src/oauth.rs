//! `OAuth`: the OAuth 2 authorization-code grant (RFC 6749 §4.1) with PKCE (RFC 7636, S256), as the website signs in
//! with a provider: [`OAuth::begin`] makes a sign-in's state, its code verifier and a browser binding;
//! [`OAuth::take`] hands back a state's sign-in once, to the browser that began it, within [`TTL_MS`];
//! [`OAuth::identify`] trades the code for a token and reads the provider's user object. The states live in this
//! process alone: a restart between the two halves fails that sign-in, which is begun again. At most [`MAX_PENDING`]
//! sign-ins wait at once, the oldest given up past that, and [`MAX_PENDING_PER_ADDRESS`] of one address. A first
//! sign-in that needs an invite code is held ([`OAuth::hold`]) for the browser that made it, as long and under the
//! same caps, until a right code takes it ([`OAuth::take_held`]) or [`MAX_WRONG`] wrong ones give it up. Thread-safe.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use fastrsc_java::uri::Uri;
use fastrsc_java::url_encoder;
use fastrsc_map::json::Node;
use sha2::{Digest, Sha256};

use crate::http_client::{self, Request};
use crate::site_settings::{Provider, SiteSettings};

/// How long a sign-in may take from its start to its callback.
pub const TTL_MS: i64 = 10 * 60_000;
pub const MAX_PENDING: usize = 10_000;
/// The most sign-ins one address has waiting: a new one gives up its oldest, so no address fills the rest's room.
pub const MAX_PENDING_PER_ADDRESS: usize = 5;
/// The wrong invite codes a held sign-in takes before it is given up.
pub const MAX_WRONG: i32 = 5;
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BODY: usize = 64 * 1024;

/// A sign-in begun: its provider, state, code verifier, the browser binding's SHA-256, where to go after, when begun.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub provider: String,
    pub state: String,
    pub verifier: String,
    pub binding: [u8; 32],
    pub return_to: String,
    pub at_ms: i64,
    pub peer: String,
}

/// A first sign-in held for an invite code: its provider, who the provider proved, the browser binding's SHA-256 (the
/// key it is held by), where to go after, when held, from where, and how many wrong codes it has had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub provider: String,
    pub identity: Identity,
    pub binding: String,
    pub return_to: String,
    pub at_ms: i64,
    pub peer: String,
    pub wrong: i32,
}

/// What a provider's user object names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub subject: String,
    pub username: String,
    pub display_name: String,
    pub avatar: String,
}

/// A sign-in the provider or its answer refused: the reason is logged, never shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed(pub String);

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// `LinkedHashMap` of keys to values, in the order first put: a key removed and put again goes last, a value
/// replaced keeps its place.
struct Ordered<V> {
    by_key: HashMap<String, (u64, V)>,
    order: BTreeMap<u64, String>,
    next: u64,
}

impl<V> Ordered<V> {
    fn new() -> Ordered<V> {
        Ordered { by_key: HashMap::new(), order: BTreeMap::new(), next: 0 }
    }

    fn len(&self) -> usize {
        self.by_key.len()
    }

    fn get(&self, key: &str) -> Option<&V> {
        self.by_key.get(key).map(|(_, v)| v)
    }

    fn put(&mut self, key: String, v: V) {
        if let Some((_, old)) = self.by_key.get_mut(&key) {
            *old = v;
            return;
        }
        self.next += 1;
        self.order.insert(self.next, key.clone());
        self.by_key.insert(key, (self.next, v));
    }

    fn remove(&mut self, key: &str) -> Option<V> {
        let (seq, v) = self.by_key.remove(key)?;
        self.order.remove(&seq);
        Some(v)
    }

    /// The values, oldest first.
    fn values(&self) -> impl Iterator<Item = &V> {
        self.order.values().map(|k| &self.by_key[k].1)
    }

    /// The iterator's removal from the front: the oldest given up while `drop` says so, stopping at the first kept.
    fn drop_oldest_while(&mut self, mut drop: impl FnMut(&V, usize) -> bool) {
        while let Some((_, k)) = self.order.first_key_value() {
            let k = k.clone();
            if drop(&self.by_key[&k].1, self.by_key.len()) {
                self.remove(&k);
            } else {
                break;
            }
        }
    }
}

pub struct OAuth {
    site: Arc<SiteSettings>,
    clock: Box<dyn Fn() -> i64 + Send + Sync>,
    pending: Mutex<Ordered<Pending>>,
    held: Mutex<Ordered<Held>>,
}

impl OAuth {
    pub fn new(site: Arc<SiteSettings>, clock: Box<dyn Fn() -> i64 + Send + Sync>) -> OAuth {
        OAuth { site, clock, pending: Mutex::new(Ordered::new()), held: Mutex::new(Ordered::new()) }
    }

    /// A sign-in with `p` begun for the browser holding `binding`, at the address `peer`; the provider's
    /// authorization URL to send it to.
    pub fn begin(&self, p: &Provider, binding: &str, return_to: &str, peer: &str) -> Uri {
        let state = nonce();
        let verifier = nonce();
        let now = (self.clock)();
        {
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            pending.drop_oldest_while(|x, size| now - x.at_ms >= TTL_MS || size >= MAX_PENDING);
            let mut oldest: Option<String> = None;
            let mut mine = 0;
            for x in pending.values() {
                if x.peer == peer {
                    oldest.get_or_insert_with(|| x.state.clone());
                    mine += 1;
                }
            }
            if mine >= MAX_PENDING_PER_ADDRESS
                && let Some(o) = oldest
            {
                pending.remove(&o);
            }
            pending.put(
                state.clone(),
                Pending {
                    provider: p.id.clone(),
                    state: state.clone(),
                    verifier: verifier.clone(),
                    binding: sha256(binding),
                    return_to: return_to.to_string(),
                    at_ms: now,
                    peer: peer.to_string(),
                },
            );
        }
        let mut q: Vec<(&str, String)> = vec![
            ("response_type", "code".to_string()),
            ("client_id", p.client_id.clone()),
            ("scope", p.scope.clone()),
            ("state", state),
            ("redirect_uri", self.site.redirect_uri(p).to_string()),
        ];
        if p.pkce {
            q.push(("code_challenge", challenge(&verifier)));
            q.push(("code_challenge_method", "S256".to_string()));
        }
        let base = p.authorize_url.to_string();
        let sep = if base.contains('?') { "&" } else { "?" };
        Uri::parse(&format!("{base}{sep}{}", form(&q))).expect("an authorization URL and a form make a URI")
    }

    /// The sign-in `state` names, taken: once, whatever comes of it. None for a state none has (never begun, taken
    /// before, given up, of this process's past), one of another provider, one past [`TTL_MS`], and one another
    /// browser began (`binding` not its own).
    pub fn take(&self, provider: &str, state: Option<&str>, binding: Option<&str>) -> Option<Pending> {
        let state = state.filter(|s| is_nonce(s))?;
        let p = self.pending.lock().unwrap_or_else(PoisonError::into_inner).remove(state)?;
        let binding = binding?;
        if p.provider != provider || (self.clock)() - p.at_ms >= TTL_MS || !same(&p.binding, &sha256(binding)) {
            return None;
        }
        Some(p)
    }

    /// The first sign-in of `id` at `provider`, held for the browser holding `binding` until its code.
    pub fn hold(&self, provider: &str, id: Identity, binding: &str, return_to: &str, peer: &str) {
        let key = held_key(Some(binding)).expect("a binding that is a nonce");
        let now = (self.clock)();
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.remove(&key);
        held.drop_oldest_while(|x, size| now - x.at_ms >= TTL_MS || size >= MAX_PENDING);
        let mut oldest: Option<String> = None;
        let mut mine = 0;
        for x in held.values() {
            if x.peer == peer {
                oldest.get_or_insert_with(|| x.binding.clone());
                mine += 1;
            }
        }
        if mine >= MAX_PENDING_PER_ADDRESS
            && let Some(o) = oldest
        {
            held.remove(&o);
        }
        held.put(
            key.clone(),
            Held {
                provider: provider.to_string(),
                identity: id,
                binding: key,
                return_to: return_to.to_string(),
                at_ms: now,
                peer: peer.to_string(),
                wrong: 0,
            },
        );
    }

    /// The sign-in held for the browser holding `binding`, taken: once, by the right code. None for none held for it
    /// within [`TTL_MS`].
    pub fn take_held(&self, binding: Option<&str>) -> Option<Held> {
        let key = held_key(binding)?;
        let h = self.held.lock().unwrap_or_else(PoisonError::into_inner).remove(&key)?;
        if (self.clock)() - h.at_ms >= TTL_MS { None } else { Some(h) }
    }

    /// A wrong invite code given for the sign-in held for the browser holding `binding`, which is given up at the
    /// [`MAX_WRONG`]th; false for none held for it.
    pub fn wrong_code(&self, binding: Option<&str>) -> bool {
        let Some(key) = held_key(binding) else { return false };
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(h) = held.get(&key).cloned() else {
            held.remove(&key);
            return false;
        };
        if (self.clock)() - h.at_ms >= TTL_MS || h.wrong + 1 >= MAX_WRONG {
            held.remove(&key);
            return (self.clock)() - h.at_ms < TTL_MS;
        }
        held.put(key, Held { wrong: h.wrong + 1, ..h });
        true
    }

    pub fn pending(&self) -> usize {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// The code traded for a token at the provider, and the provider's user object read with it.
    pub fn identify(&self, p: &Provider, sign: &Pending, code: &str) -> Result<Identity, Failed> {
        let mut f: Vec<(&str, String)> = vec![
            ("grant_type", "authorization_code".to_string()),
            ("code", code.to_string()),
            ("redirect_uri", self.site.redirect_uri(p).to_string()),
        ];
        if p.pkce {
            f.push(("code_verifier", sign.verifier.clone()));
        }
        let basic =
            STANDARD.encode(format!("{}:{}", url_encoder::encode(&p.client_id), url_encoder::encode(&p.client_secret)));
        let token = call(
            &Request {
                method: "POST",
                uri: &p.token_url,
                headers: vec![
                    ("Authorization", format!("Basic {basic}")),
                    ("Content-Type", "application/x-www-form-urlencoded".to_string()),
                    ("Accept", "application/json".to_string()),
                ],
                body: Some(form(&f).into_bytes()),
                timeout: CALL_TIMEOUT,
            },
            "token",
        )?;
        let access = token.path("access_token").as_string_or("");
        if access.is_empty() || !token.path("token_type").as_string_or("").eq_ignore_ascii_case("bearer") {
            return Err(Failed("the token answer holds no bearer token".to_string()));
        }
        let user = call(
            &Request {
                method: "GET",
                uri: &p.user_url,
                headers: vec![
                    ("Authorization", format!("Bearer {access}")),
                    ("Accept", "application/json".to_string()),
                ],
                body: None,
                timeout: CALL_TIMEOUT,
            },
            "user",
        )?;
        let subject = text(&user, &p.subject_field);
        if subject.is_empty() || subject.encode_utf16().count() > 128 {
            return Err(Failed(format!("the user object has no {}", p.subject_field)));
        }
        Ok(Identity {
            subject,
            username: text(&user, &p.username_field),
            display_name: text(&user, &p.display_field),
            avatar: text(&user, &p.avatar_field),
        })
    }
}

fn call(r: &Request<'_>, what: &str) -> Result<Node, Failed> {
    let a = http_client::send(r, MAX_BODY)
        .map_err(|e| Failed(format!("the provider's {what} endpoint could not be reached: {e}")))?;
    if a.status != 200 {
        return Err(Failed(format!("the provider's {what} endpoint answered {}", a.status)));
    }
    if a.body.len() > MAX_BODY {
        return Err(Failed(format!("the provider's {what} answer is too long")));
    }
    let n = Node::parse_bytes(&a.body).map_err(|_| Failed(format!("the provider's {what} answer is not JSON")))?;
    if !n.is_object() {
        return Err(Failed(format!("the provider's {what} answer is not an object")));
    }
    Ok(n)
}

fn text(n: &Node, field: &str) -> String {
    if field.is_empty() {
        return String::new();
    }
    let v = n.path(field);
    match v {
        Node::Str(_) | Node::Int(_) | Node::Long(_) | Node::Big(_) | Node::Double(_) => v.as_string_or(""),
        _ => String::new(),
    }
}

/// 256 random bits, URL-safe base64: a state, a verifier, a binding.
pub fn nonce() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the system's random source");
    URL_SAFE_NO_PAD.encode(b)
}

/// `NONCE`: `[A-Za-z0-9_-]{43}`.
pub fn is_nonce(s: &str) -> bool {
    s.len() == 43 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// RFC 7636 §4.2: BASE64URL(SHA256(ASCII(verifier))).
pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(sha256(verifier))
}

fn held_key(binding: Option<&str>) -> Option<String> {
    binding.filter(|b| is_nonce(b)).map(|b| URL_SAFE_NO_PAD.encode(sha256(b)))
}

/// The SHA-256 of `s` in US-ASCII, each character outside it a `?`.
fn sha256(s: &str) -> [u8; 32] {
    let ascii: Vec<u8> = s.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' }).collect();
    Sha256::digest(&ascii).into()
}

/// `MessageDigest.isEqual`: in time independent of where they differ.
fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

fn form(q: &[(&str, String)]) -> String {
    let mut b = String::new();
    for (k, v) in q {
        if !b.is_empty() {
            b.push('&');
        }
        b.push_str(&url_encoder::encode(k));
        b.push('=');
        b.push_str(&url_encoder::encode(v));
    }
    b
}
