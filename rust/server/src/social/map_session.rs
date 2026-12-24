//! `fastrsc.server.social.MapSession`: news of a website session for the map links its tokens signed in
//! (docs/2026-11-24-world-map.md §7.2), on the bus to every world: the session ended, or what its tokens name
//! changed (its group, its reads, its characters). Each process ends the session's links at once, ERROR 11, so the
//! page asks the website for a token as the session stands now, and refuses a token of the session the website
//! answered for before `at_ms`. A deliberate deviation (design §2, D-map-link).

use crate::login::message_digest::sha256;

/// `key`: the session's key ([`key`]); `ended`: whether the session ended, else its scope changed; `at_ms`: when,
/// epoch ms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapSession {
    pub key: String,
    pub ended: bool,
    pub at_ms: i64,
}

const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The key a map token and the bus name the website session `id` by: the first 12 bytes of the id's SHA-256,
/// base64url, so the session's id stays the website's.
pub fn key(id: &str) -> String {
    let d = sha256(id.as_bytes());
    let mut out = String::with_capacity(16);
    for c in d[..12].chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
        for shift in [18, 12, 6, 0] {
            out.push(URL[(n >> shift & 63) as usize] as char);
        }
    }
    out
}
