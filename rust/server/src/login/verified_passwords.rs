//! A login's password check that spares bcrypt for a password this process already found right.

use super::bcrypt;
use super::message_digest::HmacSha256;
use super::passwords;
use crate::fault::Fault;
use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

/// After a match it keeps, under the stored bcrypt hash, only an HMAC-SHA256 of the password under a key the host
/// draws at start, held in memory alone and never written or logged; a later check of the same text against the
/// same stored hash matches it in constant time instead. Anything else (no entry, an old one, another text) is
/// bcrypt's to answer, and only bcrypt's match is kept, so every answer is [`passwords::check_password`]'s. A new
/// password is a new stored hash, which no entry is under.
///
/// A match from the entry still takes as long as the bcrypt check that made it, by the host's pause, which uses no
/// CPU: a login's answer comes when it came, so one right after the account's logout finds it gone or not as before
/// (a login tests the account's being online after its password, LoginRequest.java:244), and a storm queues on the
/// host's bcrypt threads as it did.
pub struct VerifiedPasswords {
    mac: HmacSha256,
    ttl_nanos: i64,
    nanos: Box<dyn Fn() -> i64 + Send + Sync>,
    pause: Box<dyn Fn(i64) + Send + Sync>,
    entries: Mutex<Entries>,
}

/// A match kept: its MAC, when bcrypt made it and how long bcrypt took.
#[derive(Clone, Copy)]
struct Kept {
    mac: [u8; 32],
    at: i64,
    took: i64,
}

/// The entries by stored hash, eldest lookup first: an access-ordered `LinkedHashMap` that drops its eldest entry
/// when a new one takes it past `capacity`.
struct Entries {
    capacity: i32,
    by_stored: HashMap<String, (u64, Kept)>,
    by_age: BTreeMap<u64, String>,
    next_age: u64,
    bcrypts: i64,
}

impl Entries {
    /// Makes `stored` the youngest.
    fn touch(&mut self, stored: &str) {
        if let Some((age, _)) = self.by_stored.get_mut(stored) {
            self.by_age.remove(age);
            *age = self.next_age;
            self.by_age.insert(self.next_age, stored.to_string());
            self.next_age += 1;
        }
    }

    /// A lookup, which makes the entry the youngest whatever comes of it.
    fn get(&mut self, stored: &str) -> Option<Kept> {
        self.touch(stored);
        self.by_stored.get(stored).map(|(_, kept)| *kept)
    }

    fn put(&mut self, stored: &str, kept: Kept) {
        if let Some((_, old)) = self.by_stored.get_mut(stored) {
            *old = kept;
            self.touch(stored);
            return;
        }
        self.by_stored.insert(stored.to_string(), (self.next_age, kept));
        self.by_age.insert(self.next_age, stored.to_string());
        self.next_age += 1;
        // One entry at most goes for one that came, the new one itself where there is room for none.
        if self.by_stored.len() as i64 > i64::from(self.capacity)
            && let Some((_, eldest)) = self.by_age.pop_first()
        {
            self.by_stored.remove(&eldest);
        }
    }

    fn remove(&mut self, stored: &str) {
        if let Some((age, _)) = self.by_stored.remove(stored) {
            self.by_age.remove(&age);
        }
    }
}

impl VerifiedPasswords {
    /// The process's capacity: as many accounts as a busy host logs in.
    pub const CAPACITY: i32 = 16_384;
    /// The process's ttl: each kept a day.
    pub const TTL_NANOS: i64 = 24 * 60 * 60 * 1_000_000_000;

    /// `key` is the host's, 32 bytes of its entropy for the process's; `nanos` is a monotonic clock, and `pause` is
    /// handed the nanoseconds a match from an entry waits. A key of no bytes is refused.
    pub fn new(
        key: &[u8],
        capacity: i32,
        ttl_nanos: i64,
        nanos: Box<dyn Fn() -> i64 + Send + Sync>,
        pause: Box<dyn Fn(i64) + Send + Sync>,
    ) -> Result<VerifiedPasswords, Fault> {
        if key.is_empty() {
            return Err(Fault::illegal_argument("Empty key"));
        }
        Ok(VerifiedPasswords {
            mac: HmacSha256::new(key),
            ttl_nanos,
            nanos,
            pause,
            entries: Mutex::new(Entries {
                capacity,
                by_stored: HashMap::new(),
                by_age: BTreeMap::new(),
                next_age: 0,
                bcrypts: 0,
            }),
        })
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, Entries> {
        self.entries.lock().expect("no holder panics")
    }

    /// [`passwords::check_password`]'s answer.
    pub fn check(&self, plain: Option<&str>, salt: Option<&str>, stored: Option<&str>) -> Result<bool, Fault> {
        let (plain, stored) = match (plain, stored) {
            (Some(plain), Some(stored)) if !plain.is_empty() && passwords::is_bcrypt(stored) => (plain, stored),
            _ => return passwords::check_password(plain, salt, stored),
        };
        let compatible = passwords::compatible(plain, salt);
        let mac = self.mac(stored, &compatible);
        let now = (self.nanos)();
        let e = self.entries().get(stored);
        if let Some(e) = e
            && now.wrapping_sub(e.at) < self.ttl_nanos
            && is_equal(&e.mac, &mac)
        {
            (self.pause)(e.took);
            return Ok(true);
        }
        let matches = bcrypt::checkpw(&compatible, stored)?;
        let took = (self.nanos)().wrapping_sub(now);
        let mut entries = self.entries();
        entries.bcrypts += 1;
        if matches {
            entries.put(stored, Kept { mac, at: now, took });
        }
        Ok(matches)
    }

    /// Forgets the password kept under `stored`, a hash the account no longer has.
    pub fn forget(&self, stored: Option<&str>) {
        if let Some(stored) = stored {
            self.entries().remove(stored);
        }
    }

    pub fn size(&self) -> usize {
        self.entries().by_stored.len()
    }

    /// The checks bcrypt answered.
    pub fn bcrypts(&self) -> i64 {
        self.entries().bcrypts
    }

    /// The stored hash and the text, each UTF-16 unit as its two bytes, so no two pairs give one input.
    fn mac(&self, stored: &str, text: &str) -> [u8; 32] {
        let stored_len = stored.encode_utf16().count();
        let mut input = Vec::with_capacity(4 + 2 * (stored_len + text.encode_utf16().count()));
        input.extend_from_slice(&(stored_len as i32).to_be_bytes());
        for unit in stored.encode_utf16().chain(text.encode_utf16()) {
            input.extend_from_slice(&unit.to_be_bytes());
        }
        let out = self.mac.mac(&input);
        input.fill(0);
        out
    }
}

/// `MessageDigest.isEqual`: every byte compared whatever the others.
fn is_equal(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::VerifiedPasswords;

    /// The MAC an entry holds, against the Java cache's own (tests/vectors/PasswordVectors.java).
    #[test]
    fn mac_matches_the_java() {
        let mut seen = 0;
        for line in include_str!("../../tests/vectors/passwords.txt").lines() {
            let Some(rest) = line.strip_prefix("verified-mac ") else {
                continue;
            };
            let (inputs, theirs) = rest.split_once(" = ").expect("a result");
            let fields: Vec<&str> = inputs.split(' ').collect();
            let key: Vec<u8> = (0..fields[0].len() / 2)
                .map(|i| u8::from_str_radix(&fields[0][2 * i..2 * i + 2], 16).unwrap())
                .collect();
            let cache = VerifiedPasswords::new(&key, 1, 1, Box::new(|| 0), Box::new(|_| ())).expect("a key");
            let ours: String =
                cache.mac(&unescape(fields[1]), &unescape(fields[2])).iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(ours, theirs, "{line}");
            seen += 1;
        }
        assert_eq!(seen, 45);
    }

    fn unescape(s: &str) -> String {
        let mut units = Vec::new();
        let mut rest = s;
        while let Some(c) = rest.chars().next() {
            if let Some(hex) = rest.strip_prefix("\\u") {
                units.push(u16::from_str_radix(&hex[..4], 16).unwrap());
                rest = &hex[4..];
            } else {
                units.push(c as u16);
                rest = &rest[1..];
            }
        }
        String::from_utf16(&units).expect("well-formed text")
    }
}
