//! The password hash every login checks: bcrypt at upstream's work factor over the text under the account's legacy
//! salt (DataConversions.java:133-163).

use super::bcrypt;
use super::message_digest;
use crate::fault::Fault;
use crate::protocol::names::username_to_hash;
use crate::rng::{Streams, purpose};

/// `bcryptTest`: the stored format's prefix at the work factor hashes are made with (DataConversions.java:41-42).
const BCRYPT_PREFIX: &str = "$2y$10$";
pub const BCRYPT_WORK_FACTOR: i32 = 10;

/// `DataConversions.checkPassword` (DataConversions.java:150-163): the plain text under the account's legacy salt
/// ([`compatible`]); a stored password outside the bcrypt format of work factor 10 is compared as that text.
pub fn check_password(plain: Option<&str>, salt: Option<&str>, stored: Option<&str>) -> Result<bool, Fault> {
    let (Some(plain), Some(stored)) = (plain, stored) else {
        return Ok(false);
    };
    if plain.is_empty() || stored.is_empty() {
        return Ok(false);
    }
    let compatible = compatible(plain, salt);
    if !is_bcrypt(stored) {
        return Ok(same_text(&compatible, stored));
    }
    bcrypt::checkpw(&compatible, stored)
}

/// `a == b` in time that depends on the texts' lengths alone, not on where they first differ.
pub fn same_text(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = (a.len() ^ b.len()) as u64;
    for i in 0..a.len().max(b.len()) {
        diff |= u64::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0));
    }
    std::hint::black_box(diff) == 0
}

/// `bcryptTest` (DataConversions.java:41-42): whether a stored password is a bcrypt hash.
pub fn is_bcrypt(stored: &str) -> bool {
    stored.starts_with(BCRYPT_PREFIX)
}

/// `DataConversions.hashPassword` (DataConversions.java:142-148): bcrypt over the salted text, its salt drawn. None
/// for no password.
pub fn hash_password(plain: Option<&str>, salt: Option<&str>, bcrypt_salt: &str) -> Result<Option<String>, Fault> {
    match plain {
        Some(plain) if !plain.is_empty() => bcrypt::hashpw(&compatible(plain, salt), bcrypt_salt).map(Some),
        _ => Ok(None),
    }
}

/// `hashPasswordCompatibility` (DataConversions.java:133-136): an account from before bcrypt keeps a salt, and its
/// passwords are `sha512(salt + md5(password))`, each digest lower-case hex of the text's UTF-8, the JDK's default
/// charset (DataConversions.java:85-110, :165-168); with no salt the password itself.
pub fn compatible(password: &str, salt: Option<&str>) -> String {
    match salt {
        Some(salt) if !salt.is_empty() => {
            let inner = hex(&message_digest::md5(password.as_bytes()));
            hex(&message_digest::sha512(format!("{salt}{inner}").as_bytes()))
        }
        _ => password.to_string(),
    }
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// `plain` hashed as a password change hashes it for an account with `legacy_salt` ("" for none), for what writes
/// an identity's password outside a world (the operator's tools): the bcrypt salt is drawn from streams under
/// `key`, which the caller draws fresh from the host's entropy.
pub fn hash(username: &str, plain: &str, legacy_salt: &str, key: [u8; 16]) -> Result<Option<String>, Fault> {
    let mut streams = Streams::secret(key);
    let random = streams.stream(purpose::BCRYPT_SALT, username_to_hash(username));
    let salt = bcrypt::gensalt(BCRYPT_WORK_FACTOR, &mut streams, random)?;
    hash_password(Some(plain), Some(legacy_salt), &salt)
}

/// Whether `plain` is the password stored as `stored`, as a login checks it.
pub fn check(plain: &str, legacy_salt: &str, stored: &str) -> Result<bool, Fault> {
    check_password(Some(plain), Some(legacy_salt), Some(stored))
}

#[cfg(test)]
mod tests {
    use super::{check_password, compatible, same_text};

    /// A stored password from before bcrypt is compared with every byte read, whatever the first difference.
    #[test]
    fn a_legacy_password_is_compared_as_text_in_full() {
        let compat = compatible("secret", Some("S@lt`x"));
        let n = compat.len();
        for other in
            [&compat[1..], &format!("{compat}0"), &format!("x{}", &compat[1..]), &format!("{}x", &compat[..n - 1]), ""]
        {
            assert!(!same_text(other, &compat), "{other}");
            assert!(!same_text(&compat, other), "{other}");
        }
        assert!(same_text(&compat, &compat.clone()));
        assert!(same_text("", ""));
        assert!(!same_text("a\0", "a"), "a zero byte is not the text's end");
        assert_eq!(check_password(Some("plain"), Some(""), Some("plain")), Ok(true), "stored as its text");
        assert_eq!(check_password(Some("plain"), Some(""), Some("plaim")), Ok(false));
    }
}
