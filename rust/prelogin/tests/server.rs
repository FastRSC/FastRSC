//! What a world alone reads of the protocol before a login, held to Java's: `tests/vectors/server.txt`, which
//! `:prelogin`'s `ServerVectorsTest` makes and is held to as well. A line a case, its fields tab-separated, bytes and
//! text in hex.

mod common;

use common::{tohex, unhex};
use fastrsc_prelogin::login::{self, Buf};
use fastrsc_prelogin::rsa::RsaKeys;
use num_bigint::BigUint;

fn text(s: &str) -> String {
    if s.is_empty() { "\"\"".to_string() } else { tohex(s.as_bytes()) }
}

fn bytes(field: &str) -> Vec<u8> {
    if field == "\"\"" { Vec::new() } else { unhex(field) }
}

fn big(s: &str) -> BigUint {
    BigUint::parse_bytes(s.as_bytes(), 10).expect("a decimal number")
}

#[test]
fn what_a_world_reads_is_what_java_reads() {
    let dir = std::env::temp_dir().join(format!("fastrsc-prelogin-server-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory for the pair");
    let resources = concat!(env!("CARGO_MANIFEST_DIR"), "/../../launcher-rs/resources");
    std::fs::copy(format!("{resources}/login-rsa.pub.pem"), dir.join("client.pem")).expect("the public key");
    std::fs::copy(format!("{resources}/login-rsa.pem"), dir.join("server.pem")).expect("the private key");
    let keys = RsaKeys::load(&dir).expect("the pair loads");
    let public = RsaKeys::load_public(&dir).expect("the public key loads");
    std::fs::remove_dir_all(&dir).expect("the directory removed");
    let decrypt = |b: &[u8]| keys.decrypt(b);

    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/server.txt");
    let all = std::fs::read_to_string(path).expect("the vectors");
    let mut seen = std::collections::BTreeMap::new();
    for (at, line) in all.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        *seen.entry(f[0]).or_insert(0) += 1;
        let made: Vec<String> = match f[0] {
            "keys" => vec![keys.exponent.to_string(), keys.modulus.to_string(), public.1.to_string()],
            "known" => vec![f[1].to_string(), RsaKeys::known_public(&big(f[1])).map(text).unwrap_or("-".to_string())],
            "decrypt" => {
                vec![f[1].to_string(), keys.decrypt(&bytes(f[1])).map(|b| tohex(&b)).unwrap_or("throw".to_string())]
            }
            "nonces" => {
                let mut out = vec![f[1].to_string(), f[2].to_string()];
                match login::rev235(&bytes(f[1]), f[2].parse().expect("a length"), &decrypt) {
                    Err(_) => out.push("throw".to_string()),
                    Ok(None) => out.push("null".to_string()),
                    Ok(Some(b)) => {
                        out.push(b.nonces.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(","));
                        out.push(b.nonce_string());
                    }
                }
                out
            }
            "password" => {
                let p = bytes(f[1]);
                let mut input = Buf::new(&p);
                let mut out = vec![f[1].to_string(), f[2].to_string()];
                match login::rev177_password(&mut input, &decrypt, f[2].parse().expect("a session id")) {
                    Err(_) => out.push("throw".to_string()),
                    Ok(pw) => out.extend([
                        text(&pw.text),
                        pw.session_id.to_string(),
                        pw.errored.to_string(),
                        (p.len() - input.remaining()).to_string(),
                    ]),
                }
                out
            }
            "line" => {
                let p = bytes(f[1]);
                let mut input = Buf::new(&p);
                let first = login::line(&mut input);
                let second = login::line(&mut input);
                vec![f[1].to_string(), text(&first), text(&second), input.remaining().to_string()]
            }
            other => panic!("line {}: a case of {}", at + 1, other),
        };
        assert_eq!(f[1..].to_vec(), made, "line {} ({})", at + 1, f[0]);
    }
    assert_eq!(seen.len(), 6, "every kind of case is in the file: {:?}", seen);
}

/// The data root's pair decrypts through the vetted implementation, blinded and in constant time, to the bytes the
/// textbook operation gives for every block: short, long, negative and past the modulus.
#[test]
fn a_pair_decrypts_blinded_to_the_textbook_bytes() {
    use fastrsc_java::SplittableRandom;
    use num_bigint::{BigInt, Sign};
    let resources = concat!(env!("CARGO_MANIFEST_DIR"), "/../../launcher-rs/resources");
    let read = |f: &str| std::fs::read_to_string(format!("{resources}/{f}")).expect("the key");
    let keys = RsaKeys::from_pem(&read("login-rsa.pem"), &read("login-rsa.pub.pem")).expect("the pair");
    assert!(keys.constant_time(), "the pair is the vetted implementation's");
    let toy = RsaKeys::new(BigUint::from(65537u32), BigUint::from(3233u32), BigUint::from(2753u32));
    let mut r = SplittableRandom::new(0x5eed);
    let n = BigInt::from_biguint(Sign::Plus, keys.modulus.clone());
    for i in 0..400 {
        let len = 1 + (r.next_int_bound(80) as usize);
        let block: Vec<u8> = (0..len).map(|_| r.next_int() as u8).collect();
        let mut c = BigInt::from_signed_bytes_be(&block) % &n;
        if c.sign() == Sign::Minus {
            c += &n;
        }
        let plain = keys.decrypt(&block).expect("a block decrypts");
        let back = keys.encrypt(&plain);
        assert_eq!(BigInt::from_signed_bytes_be(&back), c, "block {i} of {len} bytes");
        assert!(BigInt::from_signed_bytes_be(&plain).sign() != Sign::Minus, "block {i}: unsigned");
        assert_eq!(toy.decrypt(&block[..1]), Ok(toy_textbook(block[0])), "the toy pair, block {i}");
    }
}

fn toy_textbook(b: u8) -> Vec<u8> {
    use num_bigint::{BigInt, Sign};
    let n = BigInt::from(3233);
    let mut c = BigInt::from_signed_bytes_be(&[b]) % &n;
    if c.sign() == Sign::Minus {
        c += &n;
    }
    let m = c.to_biguint().expect("non-negative").modpow(&BigUint::from(2753u32), &BigUint::from(3233u32));
    BigInt::from_biguint(Sign::Plus, m).to_signed_bytes_be()
}
