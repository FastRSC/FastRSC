//! The login RSA pair (prelogin `RsaKeys`): textbook RSA, `c^d mod n`, the block read as a signed number and the answer
//! as `BigInteger.toByteArray` gives it.

use num_bigint::{BigInt, BigUint, Sign};
use rsa::BoxedUint;
use rsa::traits::PublicKeyParts;
use std::sync::Arc;

const KNOWN: [(&str, &str); 2] = [
    (
        concat!(
            "6894757675796196761125870832410526399746506818022581736410098621443603647622087021708033746370346527270891",
            "442784487359673772598845164118972387417695194437"
        ),
        "the reference's committed dev-keys pair (fastrsc-reference server/dev-keys), whose private half is public",
    ),
    (
        concat!(
            "7112866275597968156550007489163685737528267584779959617759901583041864787078477876689003422509099353805015",
            "177703670715380710894892460637136582066351659813"
        ),
        "OpenRSC's own live key, committed in upstream's launcher (ConfigCreator.java:35, ClientLauncher.java:244)",
    ),
];

#[derive(Clone)]
pub struct RsaKeys {
    pub exponent: BigUint,
    pub modulus: BigUint,
    private_exponent: BigUint,
    /// The pair as the vetted implementation holds it, which decrypts in constant time behind blinding; None for a
    /// pair it refuses (a toy pair of the tests, smaller than any client's), which is worked as a plain `modpow`.
    private: Option<Arc<rsa::PrivateKey>>,
}

fn boxed(n: &BigUint) -> BoxedUint {
    BoxedUint::from_be_slice_vartime(&n.to_bytes_be())
}

impl RsaKeys {
    /// The pair from its public exponent, modulus and private exponent, its primes recovered from them.
    pub fn new(exponent: BigUint, modulus: BigUint, private_exponent: BigUint) -> RsaKeys {
        let private =
            rsa::PrivateKey::from_components(boxed(&modulus), boxed(&exponent), boxed(&private_exponent), vec![])
                .ok()
                .map(Arc::new);
        RsaKeys { exponent, modulus, private_exponent, private }
    }

    /// The pair with its primes, which the vetted implementation must take.
    fn with_primes(
        exponent: BigUint,
        modulus: BigUint,
        d: BigUint,
        p: &BigUint,
        q: &BigUint,
    ) -> Result<RsaKeys, String> {
        let private =
            rsa::PrivateKey::from_components(boxed(&modulus), boxed(&exponent), boxed(&d), vec![boxed(p), boxed(q)])
                .map_err(|e| format!("not an RSA private key: {e}"))?;
        Ok(RsaKeys { exponent, modulus, private_exponent: d, private: Some(Arc::new(private)) })
    }

    /// Whether the private operation is the vetted implementation's.
    pub fn constant_time(&self) -> bool {
        self.private.is_some()
    }

    /// `Crypto.decryptRSA`; Err where `new BigInteger(block)` throws, an empty block. The block, reduced by the
    /// modulus, is decrypted blinded, in time that does not depend on it.
    pub fn decrypt(&self, block: &[u8]) -> Result<Vec<u8>, String> {
        if block.is_empty() {
            return Err("Zero length BigInteger".into());
        }
        let c = BigInt::from_signed_bytes_be(block);
        let n = BigInt::from_biguint(Sign::Plus, self.modulus.clone());
        let mut m = c % &n;
        if m.sign() == Sign::Minus {
            m += &n;
        }
        let m = m.to_biguint().expect("non-negative");
        let r = match &self.private {
            Some(key) => {
                let c = BoxedUint::from_be_slice(&m.to_bytes_be(), key.n_bits_precision())
                    .map_err(|e| format!("the block does not fit the modulus: {e}"))?;
                #[cfg(not(target_arch = "wasm32"))]
                let blinding = Some(&mut getrandom::SysRng);
                #[cfg(target_arch = "wasm32")]
                let blinding: Option<
                    &mut dyn rsa::rand_core::TryCryptoRng<Error = core::convert::Infallible>,
                > = None;
                let plain = rsa::hazmat::rsa_decrypt_and_check(&**key, blinding, &c)
                    .map_err(|e| format!("the RSA private operation failed: {e}"))?;
                BigUint::from_bytes_be(&plain.to_be_bytes())
            }
            None => m.modpow(&self.private_exponent, &self.modulus),
        };
        Ok(BigInt::from_biguint(Sign::Plus, r).to_signed_bytes_be())
    }

    /// `c^e mod n` as a client encrypts its block, for tests.
    pub fn encrypt(&self, plain: &[u8]) -> Vec<u8> {
        let c = BigInt::from_signed_bytes_be(plain);
        let n = BigInt::from_biguint(Sign::Plus, self.modulus.clone());
        let mut m = c % &n;
        if m.sign() == Sign::Minus {
            m += &n;
        }
        let r = m.to_biguint().expect("non-negative").modpow(&self.exponent, &self.modulus);
        BigInt::from_biguint(Sign::Plus, r).to_signed_bytes_be()
    }

    /// What a pair whose modulus is public is, which no live world may serve: one whose private half is published
    /// decrypts every player's password, and one that is another server's lets its clients log in here as there. None
    /// for a modulus this list does not hold.
    pub fn known_public(modulus: &BigUint) -> Option<&'static str> {
        KNOWN
            .iter()
            .find(|(m, _)| BigUint::parse_bytes(m.as_bytes(), 10).as_ref() == Some(modulus))
            .map(|(_, what)| *what)
    }

    /// The pair from the data root: `client.pem` (public, X.509) and `server.pem` (private, PKCS#8), as upstream reads
    /// them (Crypto.java:121-150). Upstream makes a 512-bit pair in its working directory when either file is missing
    /// (Crypto.java:94-119); fastrsc refuses to boot instead, as a data root names the pair its clients were built for.
    pub fn load(data_root: &std::path::Path) -> Result<RsaKeys, String> {
        for f in ["client.pem", "server.pem"] {
            if !data_root.join(f).is_file() {
                return Err(format!(
                    "the data root {} has no {}: a world needs the login RSA pair, client.pem (public, X.509) and \
                     server.pem (private, PKCS#8)",
                    data_root.display(),
                    f
                ));
            }
        }
        let read = |f: &str| std::fs::read_to_string(data_root.join(f)).map_err(|e| format!("{}: {}", f, e));
        RsaKeys::from_pem(&read("server.pem")?, &read("client.pem")?)
            .map_err(|e| format!("unreadable RSA key pair in {}: {}", data_root.display(), e))
    }

    /// `client.pem` alone: the exponent and modulus of the public half every client but the custom one is built with.
    pub fn load_public(data_root: &std::path::Path) -> Result<(BigUint, BigUint), String> {
        let client = data_root.join("client.pem");
        if !client.is_file() {
            return Err(format!(
                "the data root {} has no client.pem, the login pair's public half (X.509)",
                data_root.display()
            ));
        }
        let unreadable = |e: String| format!("unreadable RSA public key {}: {}", client.display(), e);
        let text = std::fs::read_to_string(&client).map_err(|e| unreadable(e.to_string()))?;
        let (n, e) = der::public_key(&der::pem(&text).map_err(unreadable)?).map_err(unreadable)?;
        Ok((e, n))
    }

    /// The pair from a PKCS#8 private key and an X.509 public key, PEM.
    pub fn from_pem(private: &str, public: &str) -> Result<RsaKeys, String> {
        let p = der::pem(private)?;
        let (n, e) = der::public_key(&der::pem(public)?)?;
        let (d, primes) = der::private_parts(&p)?;
        match primes {
            Some((p, q)) => RsaKeys::with_primes(e, n, d, &p, &q),
            None => {
                let keys = RsaKeys::new(e, n, d);
                if keys.private.is_none() {
                    return Err("not an RSA private key the private operation takes".into());
                }
                Ok(keys)
            }
        }
    }
}

/// Just enough DER for an RSA key.
mod der {
    use base64::Engine;
    use num_bigint::BigUint;

    pub fn pem(text: &str) -> Result<Vec<u8>, String> {
        let body: String = text
            .lines()
            .filter(|l| !l.starts_with("-----"))
            .flat_map(|l| l.chars())
            .filter(|c| !c.is_whitespace())
            .collect();
        base64::engine::general_purpose::STANDARD.decode(body).map_err(|e| e.to_string())
    }

    struct Tlv<'a> {
        tag: u8,
        body: &'a [u8],
    }

    fn read(b: &[u8]) -> Result<(Tlv<'_>, &[u8]), String> {
        if b.len() < 2 {
            return Err("DER ends early".into());
        }
        let tag = b[0];
        let (len, at) = if b[1] < 0x80 {
            (b[1] as usize, 2)
        } else {
            let k = (b[1] & 0x7F) as usize;
            if k == 0 || k > 4 || b.len() < 2 + k {
                return Err("DER length".into());
            }
            let mut l = 0usize;
            for i in 0..k {
                l = l << 8 | b[2 + i] as usize;
            }
            (l, 2 + k)
        };
        if b.len() < at + len {
            return Err("DER ends early".into());
        }
        Ok((Tlv { tag, body: &b[at..at + len] }, &b[at + len..]))
    }

    fn integers(seq: &[u8]) -> Result<Vec<BigUint>, String> {
        let mut out = Vec::new();
        let mut rest = seq;
        while !rest.is_empty() {
            let (t, r) = read(rest)?;
            if t.tag == 0x02 {
                out.push(BigUint::from_bytes_be(t.body));
            }
            rest = r;
        }
        Ok(out)
    }

    pub fn public_key(der: &[u8]) -> Result<(BigUint, BigUint), String> {
        let (spki, _) = read(der)?;
        let (_alg, rest) = read(spki.body)?;
        let (bits, _) = read(rest)?;
        if bits.tag != 0x03 || bits.body.is_empty() {
            return Err("no public key".into());
        }
        let (seq, _) = read(&bits.body[1..])?;
        let ints = integers(seq.body)?;
        if ints.len() != 2 {
            return Err("not an RSA public key".into());
        }
        Ok((ints[0].clone(), ints[1].clone()))
    }

    /// The private exponent, and the primes where the key holds them (not zero).
    pub fn private_parts(der: &[u8]) -> Result<(BigUint, Option<(BigUint, BigUint)>), String> {
        let (outer, _) = read(der)?;
        let (_version, rest) = read(outer.body)?;
        let (_alg, rest) = read(rest)?;
        let (octets, _) = read(rest)?;
        if octets.tag != 0x04 {
            return Err("not PKCS#8".into());
        }
        let (key, _) = read(octets.body)?;
        let ints = integers(key.body)?;
        if ints.len() < 4 {
            return Err("not an RSA private key".into());
        }
        let primes = match (ints.get(4), ints.get(5)) {
            (Some(p), Some(q)) if p.bits() > 1 && q.bits() > 1 => Some((p.clone(), q.clone())),
            _ => None,
        };
        Ok((ints[3].clone(), primes))
    }
}
