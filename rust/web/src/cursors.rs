//! `Cursors`: the staff pages' page cursors as the browser holds them: the backbone's cursor, which names the last row
//! by its id, sealed (AES-GCM under a key of this process's) so no page or address carries the id. A cursor this
//! process did not seal, one sealed before a restart among them, is refused as one that does not read.

use std::sync::LazyLock;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::Engine;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, URL_SAFE_NO_PAD};
use fastrsc_admin::accounts::{Refusal, Refused};
use fastrsc_java::string;

const NONCE: usize = 12;

static CIPHER: LazyLock<Aes256Gcm> = LazyLock::new(|| {
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).expect("the system's random source");
    Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key))
});

/// `Base64.getUrlDecoder()`: padding optional, the bits past the last whole byte ignored.
const URL_DECODER: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::URL_SAFE,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

/// `cursor` sealed; none for none.
pub fn seal(cursor: Option<&str>) -> Option<String> {
    let cursor = cursor?;
    let mut nonce = [0u8; NONCE];
    getrandom::fill(&mut nonce).expect("the system's random source");
    let sealed = CIPHER.encrypt(Nonce::from_slice(&nonce), cursor.as_bytes()).expect("AES-GCM seals any length");
    let mut all = nonce.to_vec();
    all.extend_from_slice(&sealed);
    Some(URL_SAFE_NO_PAD.encode(all))
}

/// The cursor `sealed` holds; none for none or blank; refused ([`Refusal::Rules`]) for one not sealed here.
pub fn open(sealed: Option<&str>) -> Result<Option<String>, Refused> {
    let Some(sealed) = sealed.filter(|s| !string::is_blank(s)) else { return Ok(None) };
    let refused = || Refused::new(Refusal::Rules, "not a cursor");
    let b = URL_DECODER.decode(string::strip(sealed)).map_err(|_| refused())?;
    if b.len() <= NONCE {
        return Err(refused());
    }
    let plain = CIPHER.decrypt(Nonce::from_slice(&b[..NONCE]), &b[NONCE..]).map_err(|_| refused())?;
    Ok(Some(string::decode_utf8(&plain)))
}
