//! The WebSocket port's TLS context: `SslContextBuilder.forServer(cert, key)` over a PEM X.509 chain and a PKCS#8
//! key, its first certificate within its validity (Server.java:1375-1391). Checked hourly, here as a connection
//! arrives, and loaded again when the later of the two files' modification times has moved (Server.java:477-490,
//! :1342-1352); a load that fails keeps the context in use (:1354-1372).

use crate::Locked;
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CHECK: Duration = Duration::from_secs(60 * 60);

/// Why a chain and its key did not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A file could not be read.
    Io(String),
    /// The files do not read as a chain and its key. A chain that does not parse fails so, as
    /// `SslContextBuilder.keyManager(File, File, String)` fails on it, wrapped (netty-all 4.1.33, called at
    /// Server.java:1376): no certificate's own failure reaches `::reloadsslcert`, which then answers its generic lines
    /// (Moderator.java:1513-1517).
    Security(String),
    /// The first certificate is outside its validity: tested after the parse, as upstream tests it
    /// (Server.java:1384).
    Validity(String),
}

/// `checkValidity`'s "not yet valid".
const NOT_YET_VALID: &str = "the certificate is not yet valid";

impl Error {
    /// Whether the first certificate's validity is yet to start (`CertificateNotYetValidException`), not over.
    pub fn not_yet_valid(&self) -> bool {
        matches!(self, Error::Validity(m) if m == NOT_YET_VALID)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(m) | Error::Security(m) | Error::Validity(m) => f.write_str(m),
        }
    }
}

struct State {
    context: Arc<ServerConfig>,
    modified: Option<SystemTime>,
    checked: SystemTime,
}

pub struct Tls {
    cert: PathBuf,
    key: PathBuf,
    state: Mutex<State>,
}

fn read(path: &Path) -> Result<Vec<u8>, Error> {
    std::fs::read(path).map_err(|e| Error::Io(format!("{}: {}", path.display(), e)))
}

impl Tls {
    /// The context of the two files; fails when they do not read as a chain and its key.
    pub fn load(cert: &Path, key: &Path) -> Result<Tls, Error> {
        let (context, modified, _) = Tls::read(cert, key)?;
        Ok(Tls {
            cert: cert.to_path_buf(),
            key: key.to_path_buf(),
            state: Mutex::new(State { context, modified, checked: SystemTime::now() }),
        })
    }

    fn read(cert: &Path, key: &Path) -> Result<(Arc<ServerConfig>, Option<SystemTime>, SystemTime), Error> {
        let modified = last_modified(cert, key)?;
        let (context, not_after) = context(&read(cert)?, &read(key)?)?;
        Ok((context, Some(modified), not_after))
    }

    /// `refreshWebsocketSSLContext` for a player (Server.java:1342-1398): the files loaded again whether or not they
    /// changed, the context in use replaced; the first certificate's end of validity. A load that fails keeps the
    /// context in use.
    pub fn reload_now(&self) -> Result<SystemTime, Error> {
        let mut st = self.state.locked();
        let (context, modified, not_after) = Tls::read(&self.cert, &self.key)?;
        *st = State { context, modified, checked: SystemTime::now() };
        Ok(not_after)
    }

    /// The context for a connection arriving now.
    pub fn get(&self) -> Arc<ServerConfig> {
        let mut st = self.state.locked();
        let now = SystemTime::now();
        if now.duration_since(st.checked).map_or(true, |d| d >= CHECK) {
            st.checked = now;
            // A check or a load that fails keeps the context in use.
            if let Ok(m) = last_modified(&self.cert, &self.key)
                && Some(m) != st.modified
                && let Ok((context, modified, _)) = Tls::read(&self.cert, &self.key)
            {
                st.context = context;
                st.modified = modified;
            }
        }
        st.context.clone()
    }
}

fn last_modified(cert: &Path, key: &Path) -> Result<SystemTime, Error> {
    let of = |p: &Path| {
        std::fs::metadata(p).and_then(|m| m.modified()).map_err(|e| Error::Io(format!("{}: {}", p.display(), e)))
    };
    Ok(std::cmp::max(of(cert)?, of(key)?))
}

/// The context of a PEM chain and its PKCS#8 key, and the first certificate's end of validity.
pub fn context(cert_pem: &[u8], key_pem: &[u8]) -> Result<(Arc<ServerConfig>, SystemTime), Error> {
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(cert_pem)
        .collect::<Result<_, _>>()
        .map_err(|_| Error::Security("the chain file does not contain valid certificates".to_string()))?;
    let Some(first) = chain.first() else {
        return Err(Error::Security("no certificate in the chain file".to_string()));
    };
    let (not_before, not_after) = validity(first)
        .ok_or_else(|| Error::Security("the chain file does not contain valid certificates".to_string()))?;
    let now = SystemTime::now();
    if now < not_before {
        return Err(Error::Validity(NOT_YET_VALID.to_string()));
    }
    if now > not_after {
        return Err(Error::Validity("the certificate has expired".to_string()));
    }
    let key = PrivatePkcs8KeyDer::from_pem_slice(key_pem)
        .map_err(|_| Error::Security("no PRIVATE KEY block in the key file".to_string()))?;
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| Error::Security(e.to_string()))?
        .with_no_client_auth()
        .with_single_cert(chain, PrivateKeyDer::Pkcs8(key))
        .map_err(|e| Error::Security(e.to_string()))?;
    Ok((Arc::new(config), not_after))
}

/// One DER element at the head of `b`: its tag, its contents, and what follows it.
fn element(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = b.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let n = usize::from(first & 0x7F);
        if n == 0 || n > 4 || rest.len() < n {
            return None;
        }
        (rest[..n].iter().fold(0usize, |l, x| l << 8 | usize::from(*x)), &rest[n..])
    };
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

/// A certificate's `notBefore` and `notAfter` (RFC 5280 §4.1): the fifth field of its TBSCertificate, the fourth
/// where it has no version.
fn validity(cert: &[u8]) -> Option<(SystemTime, SystemTime)> {
    let (0x30, certificate, _) = element(cert)? else { return None };
    let (0x30, mut tbs, _) = element(certificate)? else { return None };
    let (tag, _, rest) = element(tbs)?;
    if tag == 0xA0 {
        tbs = rest;
    }
    for _ in 0..3 {
        tbs = element(tbs)?.2;
    }
    let (0x30, validity, _) = element(tbs)? else { return None };
    let (t1, from, rest) = element(validity)?;
    let (t2, to, _) = element(rest)?;
    Some((time(t1, from)?, time(t2, to)?))
}

/// A UTCTime (`YYMMDDHHMMSSZ`, 50 to 99 in the 1900s) or a GeneralizedTime (`YYYYMMDDHHMMSSZ`).
fn time(tag: u8, b: &[u8]) -> Option<SystemTime> {
    let s = std::str::from_utf8(b).ok().filter(|s| s.is_ascii())?;
    let (year, rest) = match tag {
        0x17 if s.len() == 13 => {
            let y: i64 = s[..2].parse().ok()?;
            (if y >= 50 { 1900 + y } else { 2000 + y }, &s[2..])
        }
        0x18 if s.len() == 15 => (s[..4].parse().ok()?, &s[4..]),
        _ => return None,
    };
    if !rest.ends_with('Z') || !rest[..10].bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n = |at: usize| rest[at..at + 2].parse::<i64>().ok();
    let (month, day, hour, minute, second) = (n(0)?, n(2)?, n(4)?, n(6)?, n(8)?);
    // Days from the civil date (the proleptic Gregorian calendar, years from March).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    let seconds = days * 86400 + hour * 3600 + minute * 60 + second;
    u64::try_from(seconds).ok().map(|s| UNIX_EPOCH + Duration::from_secs(s))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_validity_time_of_other_than_ascii_is_no_time() {
        assert!(super::time(0x17, "€101000000Z".as_bytes()).is_none());
        assert!(super::time(0x18, "20€101000000Z".as_bytes()).is_none());
        assert!(super::time(0x17, b"260101000000Z").is_some());
    }
}
