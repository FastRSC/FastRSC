//! `fastrsc.server.login.RsaKeyTool`: makes a world's login RSA pair, as upstream makes one when its working directory
//! has none (Crypto.java:94-119): 512 bits, `client.pem` the public half (X.509, `-----BEGIN PUBLIC KEY-----`) and
//! `server.pem` the private (PKCS#8, `-----BEGIN PRIVATE KEY-----`), base64 in lines of 64 (Crypto.java:155-165). The
//! pair is fresh, from the host's entropy; a file already there is never overwritten, and `server.pem` is made readable
//! by its owner only.
//!
//! ```text
//! rsa-key-tool generate <data root> [bits]
//! rsa-key-tool show <data root>
//! ```
//!
//! Both print the public exponent and modulus, which the clients other than the custom one are built with (an rscplus
//! world file, a launcher's config, the 38 to 235 clients' parameters). The custom client is sent them in the server
//! configs. OpenSSL 3 refuses to read keys of 512 bits back, so `show` is how an operator reads them.

use base64::Engine;
use fastrsc_prelogin::rsa::RsaKeys;
use num_bigint::BigUint;
use std::io::{self, Read, Write};
use std::path::Path;

/// Upstream's size (Crypto.java:105), which every legacy client takes.
pub const BITS: u32 = 512;

/// The public exponent the JDK's RSA key pair generator gives by default (RSAKeyGenParameterSpec.F4).
const EXPONENT: u32 = 65_537;

/// The command's exit status: 0 done, 1 refused or failed, 2 a usage error.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let usage = |err: &mut dyn Write| {
        let _ = writeln!(err, "usage: RsaKeyTool generate <data root> [bits] | show <data root>");
        2
    };
    if args.len() >= 2 && args[0] == "generate" && args.len() <= 3 {
        let dir = Path::new(&args[1]);
        let bits = match args.get(2).map(|b| b.parse::<u32>()) {
            None => BITS,
            Some(Ok(b)) => b,
            Some(Err(_)) => {
                let _ = writeln!(err, "not a number of bits: {}", args[2]);
                return 1;
            }
        };
        match generate(dir, bits) {
            Ok(()) => {}
            Err(Generate::Exists(f)) => {
                let _ = writeln!(
                    err,
                    "{} exists already; a pair is never overwritten. Move it away to make another.",
                    f.display()
                );
                return 1;
            }
            Err(Generate::Failed(e)) => {
                let _ = writeln!(err, "{e}");
                return 1;
            }
        }
        let _ = writeln!(
            out,
            "wrote {} and {} ({bits} bits)",
            dir.join("client.pem").display(),
            dir.join("server.pem").display()
        );
        return show(dir, out, err);
    }
    if args.len() == 2 && args[0] == "show" {
        return show(Path::new(&args[1]), out, err);
    }
    usage(err)
}

/// Why no pair was made.
#[derive(Debug)]
pub enum Generate {
    /// A file of the pair is there already.
    Exists(std::path::PathBuf),
    Failed(String),
}

/// A fresh pair of `bits` into `dir`'s `client.pem` and `server.pem`, neither of which may exist.
pub fn generate(dir: &Path, bits: u32) -> Result<(), Generate> {
    // KeyPairGenerator.initialize refuses an RSA key under 512 bits (RSAKeyFactory.MIN_MODLEN).
    if bits < 512 {
        return Err(Generate::Failed(format!(
            "java.security.InvalidParameterException: RSA keys must be at least 512 bits long; not {bits}"
        )));
    }
    let pair = Pair::fresh(bits).map_err(|e| Generate::Failed(format!("the host's entropy: {e}")))?;
    let failed = |e: io::Error| Generate::Failed(e.to_string());
    std::fs::create_dir_all(dir).map_err(failed)?;
    let server = dir.join("server.pem");
    let client = dir.join("client.pem");
    if client.exists() {
        return Err(Generate::Exists(client));
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut s = match options.open(&server) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(Generate::Exists(server)),
        Err(e) => return Err(failed(e)),
    };
    s.write_all(pem(&pair.private_der(), "PRIVATE").as_bytes()).map_err(failed)?;
    let mut c = match std::fs::OpenOptions::new().write(true).create_new(true).open(&client) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(Generate::Exists(client)),
        Err(e) => return Err(failed(e)),
    };
    c.write_all(pem(&pair.public_der(), "PUBLIC").as_bytes()).map_err(failed)?;
    Ok(())
}

/// `Crypto.certToString`: the key's DER in base64, 64 characters a line.
pub fn pem(der: &[u8], kind: &str) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut out = format!("-----BEGIN {kind} KEY-----\n");
    for line in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
        out.push('\n');
    }
    out.push_str(&format!("-----END {kind} KEY-----\n"));
    out
}

fn show(dir: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (exponent, modulus) = match RsaKeys::load(dir) {
        Ok(k) => (k.exponent.clone(), k.modulus.clone()),
        Err(e) => {
            let _ = writeln!(err, "{e}");
            return 1;
        }
    };
    let _ = writeln!(out, "bits     {}", modulus.bits());
    let _ = writeln!(out, "exponent {exponent}");
    let _ = writeln!(out, "modulus  {modulus}");
    let _ = writeln!(out, "modulus (hex) {}", modulus.to_str_radix(16));
    if let Some(known) = RsaKeys::known_public(&modulus) {
        let _ = writeln!(out, "this pair is {known}: a live world refuses it");
    }
    0
}

/// An RSA pair with its CRT parameters, as the JDK's generator makes one (RSAKeyPairGenerator): two primes of half the
/// size each, the larger first, the modulus exactly `bits` long, the private exponent the inverse of the public one
/// modulo lcm(p − 1, q − 1).
pub struct Pair {
    pub n: BigUint,
    pub e: BigUint,
    pub d: BigUint,
    pub p: BigUint,
    pub q: BigUint,
}

impl Pair {
    pub fn fresh(bits: u32) -> io::Result<Pair> {
        let e = BigUint::from(EXPONENT);
        let one = BigUint::from(1u32);
        let p_bits = bits.div_ceil(2);
        let q_bits = bits - p_bits;
        loop {
            let p = prime(p_bits, &e)?;
            let q = prime(q_bits, &e)?;
            if p == q {
                continue;
            }
            let (p, q) = if p < q { (q, p) } else { (p, q) };
            let n = &p * &q;
            if n.bits() != u64::from(bits) {
                continue;
            }
            let (p1, q1) = (&p - &one, &q - &one);
            let lcm = &p1 / gcd(&p1, &q1) * &q1;
            let Some(d) = e.modinv(&lcm) else { continue };
            return Ok(Pair { n, e, d, p, q });
        }
    }

    /// PKCS#8's PrivateKeyInfo holding PKCS#1's RSAPrivateKey, as `RSAPrivateCrtKey.getEncoded` writes it.
    pub fn private_der(&self) -> Vec<u8> {
        let one = BigUint::from(1u32);
        let dp = &self.d % (&self.p - &one);
        let dq = &self.d % (&self.q - &one);
        let qinv = self.q.modinv(&self.p).expect("distinct primes");
        let zero = BigUint::from(0u32);
        let key = sequence(&[
            integer(&zero),
            integer(&self.n),
            integer(&self.e),
            integer(&self.d),
            integer(&self.p),
            integer(&self.q),
            integer(&dp),
            integer(&dq),
            integer(&qinv),
        ]);
        sequence(&[integer(&zero), algorithm(), tagged(0x04, &key)])
    }

    /// X.509's SubjectPublicKeyInfo, as `RSAPublicKey.getEncoded` writes it.
    pub fn public_der(&self) -> Vec<u8> {
        let key = sequence(&[integer(&self.n), integer(&self.e)]);
        let mut bits = vec![0u8];
        bits.extend_from_slice(&key);
        sequence(&[algorithm(), tagged(0x03, &bits)])
    }
}

/// rsaEncryption (1.2.840.113549.1.1.1) with NULL parameters.
fn algorithm() -> Vec<u8> {
    sequence(&[tagged(0x06, &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01]), vec![0x05, 0x00]])
}

fn sequence(parts: &[Vec<u8>]) -> Vec<u8> {
    tagged(0x30, &parts.concat())
}

fn integer(v: &BigUint) -> Vec<u8> {
    let mut b = v.to_bytes_be();
    if b[0] & 0x80 != 0 {
        b.insert(0, 0);
    }
    tagged(0x02, &b)
}

fn tagged(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let n = body.len();
    if n < 0x80 {
        out.push(n as u8);
    } else {
        let len: Vec<u8> = n.to_be_bytes().into_iter().skip_while(|&b| b == 0).collect();
        out.push(0x80 | len.len() as u8);
        out.extend_from_slice(&len);
    }
    out.extend_from_slice(body);
    out
}

fn gcd(a: &BigUint, b: &BigUint) -> BigUint {
    let (mut a, mut b) = (a.clone(), b.clone());
    while b != BigUint::from(0u32) {
        let r = &a % &b;
        a = b;
        b = r;
    }
    a
}

fn random_bytes(n: usize) -> io::Result<Vec<u8>> {
    let mut b = vec![0u8; n];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b)
}

/// A random probable prime of exactly `bits` bits, its top two bits set (so two of them make a modulus of their sum),
/// and `e` prime to it less one.
fn prime(bits: u32, e: &BigUint) -> io::Result<BigUint> {
    let one = BigUint::from(1u32);
    let bytes = (bits as usize).div_ceil(8);
    loop {
        let mut b = random_bytes(bytes)?;
        let extra = bytes as u32 * 8 - bits;
        b[0] &= 0xff >> extra;
        b[0] |= 0xc0 >> extra;
        if extra == 7 {
            b[1] |= 0x80;
        }
        let last = b.len() - 1;
        b[last] |= 1;
        let c = BigUint::from_bytes_be(&b);
        if gcd(&(&c - &one), e) != one {
            continue;
        }
        if probable_prime(&c)? {
            return Ok(c);
        }
    }
}

/// Trial division by the small primes, then 64 rounds of Miller–Rabin with random bases: an error under 2^-128.
fn probable_prime(n: &BigUint) -> io::Result<bool> {
    let zero = BigUint::from(0u32);
    for small in (3u32..2000).step_by(2).filter(|&k| (3..).step_by(2).take_while(|&j| j * j <= k).all(|j| k % j != 0)) {
        let s = BigUint::from(small);
        if n == &s {
            return Ok(true);
        }
        if n % &s == zero {
            return Ok(false);
        }
    }
    let one = BigUint::from(1u32);
    let two = BigUint::from(2u32);
    let n1 = n - &one;
    let r = n1.trailing_zeros().unwrap_or(0);
    let d = &n1 >> r;
    let bytes = (n.bits() as usize).div_ceil(8);
    'rounds: for _ in 0..64 {
        let a = BigUint::from_bytes_be(&random_bytes(bytes)?) % (n - &BigUint::from(3u32)) + &two;
        let mut x = a.modpow(&d, n);
        if x == one || x == n1 {
            continue;
        }
        for _ in 1..r {
            x = x.modpow(&two, n);
            if x == n1 {
                continue 'rounds;
            }
        }
        return Ok(false);
    }
    Ok(true)
}
