//! The password code against the Java server's own classes: tests/vectors/PasswordVectors.java wrote passwords.txt
//! from them, and each line here is made again from its inputs and compared.

use fastrsc_server::fault::Fault;
use fastrsc_server::login::verified_passwords::VerifiedPasswords;
use fastrsc_server::login::{bcrypt, message_digest, passwords};
use fastrsc_server::rng::Streams;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const VECTORS: &str = include_str!("vectors/passwords.txt");

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

/// An input: `\uXXXX` a UTF-16 unit, `~` null.
fn unescape(s: &str) -> Option<String> {
    if s == "~" {
        return None;
    }
    let mut units = Vec::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if let Some(hex) = rest.strip_prefix("\\u") {
            units.push(u16::from_str_radix(&hex[..4], 16).expect("four hex digits"));
            rest = &hex[4..];
        } else {
            units.push(c as u16);
            rest = &rest[1..];
        }
    }
    Some(String::from_utf16(&units).expect("well-formed text"))
}

fn text(s: &str) -> String {
    unescape(s).expect("a text")
}

/// A result's text: every unit outside `!`..`}` but the space, and the backslash, as `\uXXXX`.
fn escape(s: &str) -> String {
    let mut out = String::new();
    for unit in s.encode_utf16() {
        if unit == 0x20 || (0x21..=0x7d).contains(&unit) && unit != 0x5c {
            out.push(unit as u8 as char);
        } else {
            out.push_str(&format!("\\u{unit:04x}"));
        }
    }
    out
}

fn thrown(fault: &Fault) -> String {
    format!("throws {}", escape(&fault.to_string()))
}

fn string(result: Result<String, Fault>) -> String {
    match result {
        Ok(s) => format!("ok {}", escape(&s)),
        Err(fault) => thrown(&fault),
    }
}

fn optional(result: Result<Option<String>, Fault>) -> String {
    match result {
        Ok(None) => "null".to_string(),
        Ok(Some(s)) => string(Ok(s)),
        Err(fault) => thrown(&fault),
    }
}

fn boolean(result: Result<bool, Fault>) -> String {
    match result {
        Ok(b) => b.to_string(),
        Err(fault) => thrown(&fault),
    }
}

/// The generator's clock: a reading is `now`, which then moves on by `step`.
#[derive(Default)]
struct Clock {
    now: i64,
    step: i64,
    pauses: Vec<i64>,
}

struct Cache {
    cache: VerifiedPasswords,
    clock: Arc<Mutex<Clock>>,
}

impl Cache {
    fn state(&self) -> String {
        let mut clock = self.clock.lock().expect("the clock");
        let pauses: Vec<String> = clock.pauses.drain(..).map(|p| p.to_string()).collect();
        format!(
            " pauses=[{}] size={} bcrypts={} now={}",
            pauses.join(", "),
            self.cache.size(),
            self.cache.bcrypts(),
            clock.now
        )
    }
}

/// What makes each line again, in the file's order: the streams and the caches live from one line to the next.
#[derive(Default)]
struct Ours {
    streams: HashMap<i64, Streams>,
    caches: HashMap<String, Cache>,
}

impl Ours {
    fn result(&mut self, kind: &str, f: &[&str]) -> String {
        match kind {
            "digest" => {
                let data = unhex(f[1]);
                match f[0] {
                    "MD5" => hex(&message_digest::md5(&data)),
                    "SHA-512" => hex(&message_digest::sha512(&data)),
                    "SHA-256" => hex(&message_digest::sha256(&data)),
                    other => panic!("no digest {other}"),
                }
            }
            "hmac" => hex(&message_digest::HmacSha256::new(&unhex(f[0])).mac(&unhex(f[1]))),
            "gensalt" => {
                let seed: i64 = f[0].parse().expect("a seed");
                let streams = self.streams.entry(seed).or_insert_with(|| Streams::seeded(seed));
                let purpose: &'static str = f[1].to_string().leak();
                let stream = streams.stream(purpose, f[2].parse().expect("an owner"));
                let salt = string(bcrypt::gensalt(f[3].parse().expect("rounds"), streams, stream));
                format!("{salt} counter={}", streams.counter(stream))
            }
            "gensalt-draws" => self.streams[&f[0].parse().expect("a seed")].draws().to_string(),
            "hashpw" => string(bcrypt::hashpw(&text(f[0]), &text(f[1]))),
            "checkpw" => boolean(bcrypt::checkpw(&text(f[0]), &text(f[1]))),
            "compatible" => string(Ok(passwords::compatible(&text(f[0]), unescape(f[1]).as_deref()))),
            "is-bcrypt" => passwords::is_bcrypt(&text(f[0])).to_string(),
            "hash-password" => {
                optional(passwords::hash_password(unescape(f[0]).as_deref(), unescape(f[1]).as_deref(), &text(f[2])))
            }
            "check-password" => boolean(passwords::check_password(
                unescape(f[0]).as_deref(),
                unescape(f[1]).as_deref(),
                unescape(f[2]).as_deref(),
            )),
            "passwords-hash" => {
                let key: [u8; 16] = unhex(f[0]).try_into().expect("sixteen bytes");
                let made = passwords::hash(&text(f[1]), &text(f[2]), &text(f[3]), key);
                if let Ok(Some(hash)) = &made {
                    assert_eq!(passwords::check(&text(f[2]), &text(f[3]), hash), Ok(true));
                    assert_eq!(passwords::check(&format!("{}x", text(f[2])), &text(f[3]), hash), Ok(false));
                }
                optional(made)
            }
            "verified-new" => {
                let clock = Arc::new(Mutex::new(Clock {
                    now: f[4].parse().expect("a start"),
                    step: f[5].parse().expect("a step"),
                    pauses: Vec::new(),
                }));
                let (reads, pauses) = (clock.clone(), clock.clone());
                let made = VerifiedPasswords::new(
                    &unhex(f[1]),
                    f[2].parse().expect("a capacity"),
                    f[3].parse().expect("a ttl"),
                    Box::new(move || {
                        let mut clock = reads.lock().expect("the clock");
                        let at = clock.now;
                        clock.now = at.wrapping_add(clock.step);
                        at
                    }),
                    Box::new(move |nanos| pauses.lock().expect("the clock").pauses.push(nanos)),
                );
                match made {
                    Ok(cache) => {
                        self.caches.insert(f[0].to_string(), Cache { cache, clock });
                        "true".to_string()
                    }
                    Err(fault) => thrown(&fault),
                }
            }
            "verified-clock" => {
                let mut clock = self.caches[f[0]].clock.lock().expect("the clock");
                clock.now = clock.now.wrapping_add(f[1].parse().expect("an advance"));
                clock.step = f[2].parse().expect("a step");
                format!("now={}", clock.now)
            }
            "verified-check" => {
                let c = &self.caches[f[0]];
                let got = boolean(c.cache.check(
                    unescape(f[1]).as_deref(),
                    unescape(f[2]).as_deref(),
                    unescape(f[3]).as_deref(),
                ));
                format!("{got}{}", c.state())
            }
            "verified-forget" => {
                let c = &self.caches[f[0]];
                c.cache.forget(unescape(f[1]).as_deref());
                format!("null{}", c.state())
            }
            other => panic!("no kind {other}"),
        }
    }
}

#[test]
fn every_vector_is_made_again() {
    let mut ours = Ours::default();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut wrong = Vec::new();
    for line in VECTORS.lines() {
        let (inputs, theirs) = line.split_once(" = ").expect("a result");
        let mut fields: Vec<&str> = inputs.split(' ').collect();
        let kind = fields.remove(0);
        *seen.entry(kind).or_default() += 1;
        // The cache's MAC is its own module's test: nothing outside it reads one.
        if kind == "verified-mac" {
            continue;
        }
        let made = ours.result(kind, &fields);
        if made != theirs {
            wrong.push(format!("{inputs}\n  theirs {theirs}\n  ours   {made}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} lines differ:\n{}", wrong.len(), VECTORS.lines().count(), wrong.join("\n"));
    let mut counts: Vec<(&str, usize)> = seen.into_iter().collect();
    counts.sort();
    assert_eq!(
        counts,
        [
            ("check-password", 104),
            ("checkpw", 1704),
            ("compatible", 302),
            ("digest", 903),
            ("gensalt", 378),
            ("gensalt-draws", 6),
            ("hash-password", 44),
            ("hashpw", 2376),
            ("hmac", 132),
            ("is-bcrypt", 13),
            ("passwords-hash", 6),
            ("verified-check", 79),
            ("verified-clock", 13),
            ("verified-forget", 7),
            ("verified-mac", 45),
            ("verified-new", 15),
        ]
    );
}
