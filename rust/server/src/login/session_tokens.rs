//! Session tokens (`fastrsc.server.login.SessionTokens`; docs/bot-transport.md §4,
//! docs/2026-11-27-users-and-accounts.md, Login tokens; docs/launcher.md §4): a random secret that opens game
//! sessions in place of the game password, stored as its SHA-256 alone, in `session_tokens`. The browser kind, which
//! the website mints for its signed-in user's browser client, travels in the login's password field, so its text is
//! what that field carries: [`LENGTH`] characters of `[A-Za-z0-9]`, the 20-character block the clients send (the
//! custom client's `DataOperations.addCharacters(password, 20)`, LoginPacketHandler.java:486-494), every other
//! character sent as `_`. 20 base-62 characters are 119 bits.

use crate::login::message_digest;

/// A browser token's length: the whole password block.
pub const LENGTH: usize = 20;

/// What a token opens now, as a bot link's HELLO is told (docs/bot-transport.md §12.2): nothing; a sign-in's, every
/// account of its user (a launcher's or a runner's session, or a token the operator minted); or the website's
/// browser client's, one account in one realm, minted for a website session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    None,
    Session,
    Browser,
}

const ALPHABET: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// A new browser token: `next_int` is the host's `SecureRandom.nextInt(bound)`.
pub fn mint(next_int: &mut dyn FnMut(i32) -> i32) -> String {
    (0..LENGTH).map(|_| ALPHABET[next_int(ALPHABET.len() as i32) as usize] as char).collect()
}

/// Whether `password` has a browser token's shape, which a game password may have too.
pub fn shaped(password: &str) -> bool {
    password.len() == LENGTH && password.bytes().all(|c| c.is_ascii_alphanumeric())
}

/// The SHA-256 a token is stored and looked up by, of its US-ASCII bytes: `?` for a character outside them.
pub fn digest(token: &str) -> [u8; 32] {
    let bytes: Vec<u8> = token.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' }).collect();
    message_digest::sha256(&bytes)
}

/// The digest of `password` when it has a token's shape, else none: what a login looks a token up by.
pub fn lookup(password: &str) -> Option<[u8; 32]> {
    shaped(password).then(|| digest(password))
}
