//! What the transport knows of a session token (the world's `SessionTokens`): its shape, its digest, and what the
//! store says it opens and for whom. The store itself is the world's, asked through [`crate::Hooks::token_kind`].

use sha2::{Digest, Sha256};

/// A token's length.
pub const LENGTH: usize = 20;

/// The world's activity time-out (`PlayerEvents.CLIENT_TIMEOUT_MS`), the most a lost channel's player stays with no
/// packet (GameStateUpdater.java:116-118): WELCOME's hold.
pub const CLIENT_TIMEOUT_MS: u64 = 30_000;

/// What a token opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Nothing: unknown, lapsed or revoked.
    None,
    /// A sign-in's session: the user's characters.
    Session,
    /// A browser token the website minted: one character. A deliberate deviation (design §2, D-browser-link).
    Browser,
}

/// What a token opens, and whose it is: its user's number, 0 where the store keeps none. A hosted-family channel's held
/// OPEN waits as its user's (D-hosted-family).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Opens {
    pub kind: Kind,
    pub user: i64,
}

impl Opens {
    pub fn of(kind: Kind) -> Opens {
        Opens { kind, user: 0 }
    }
}

/// Whether `token` has a token's shape: 20 letters and digits.
pub fn shaped(token: &str) -> bool {
    token.len() == LENGTH && token.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The SHA-256 a token is stored and looked up by, of its ASCII bytes: any other character counts as `?`.
pub fn digest(token: &str) -> Vec<u8> {
    let ascii: Vec<u8> = token.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' }).collect();
    Sha256::digest(&ascii).to_vec()
}
