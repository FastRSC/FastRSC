//! The login RSA pair (prelogin `RsaKeys`): textbook RSA, `c^d mod n`, the block read as a signed number and the answer
//! as `BigInteger.toByteArray` gives it.

use num_bigint::{BigInt, BigUint, Sign};

#[derive(Clone)]
pub struct RsaKeys {
    pub exponent: BigUint,
    pub modulus: BigUint,
    private_exponent: BigUint,
}

impl RsaKeys {
    pub fn new(exponent: BigUint, modulus: BigUint, private_exponent: BigUint) -> RsaKeys {
        RsaKeys { exponent, modulus, private_exponent }
    }

    /// `Crypto.decryptRSA`; Err where `new BigInteger(block)` throws, an empty block.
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
        let r = m.to_biguint().expect("non-negative").modpow(&self.private_exponent, &self.modulus);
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

    /// The pair from a PKCS#8 private key and an X.509 public key, PEM.
    pub fn from_pem(private: &str, public: &str) -> Result<RsaKeys, String> {
        let p = der::pem(private)?;
        let (n, e) = der::public_key(&der::pem(public)?)?;
        let d = der::private_exponent(&p)?;
        Ok(RsaKeys::new(e, n, d))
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

    pub fn private_exponent(der: &[u8]) -> Result<BigUint, String> {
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
        Ok(ints[3].clone())
    }
}
