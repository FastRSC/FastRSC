//! The machine token (docs/launcher-tunnel.md §5): 20 characters of `[a-z0-9]`, the password of every game login on the
//! launcher's ports and the key of its HTTP API, in `FASTRSC_TOKEN_FILE`, by default `~/FastRSC/.token`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

pub const ENV: &str = "FASTRSC_TOKEN_FILE";
pub const LENGTH: usize = 20;
const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

pub struct MachineToken {
    file: PathBuf,
    state: Mutex<(Option<String>, Option<SystemTime>)>,
}

/// The token file `env` names, else `folders/.token`.
pub fn file(env: Option<String>, folders: &Path) -> PathBuf {
    match env {
        Some(f) if !crate::jstr::is_blank(&f) => PathBuf::from(f),
        _ => folders.join(".token"),
    }
}

pub fn shaped(t: &str) -> bool {
    t.chars().count() == LENGTH && t.bytes().all(|b| ALPHABET.contains(&b))
}

pub fn generate() -> String {
    let mut out = String::with_capacity(LENGTH);
    while out.len() < LENGTH {
        let mut b = [0u8; 1];
        crate::files::random_bytes(&mut b);
        // 252 is the largest multiple of 36 below 256: an unbiased pick.
        if b[0] < 252 {
            out.push(ALPHABET[(b[0] % 36) as usize] as char);
        }
    }
    out
}

/// `a` and `b` compared in a time that does not depend on where they differ.
pub fn equal(a: Option<&str>, b: Option<&str>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    for i in 0..a.len() {
        d |= a[i] ^ b[i];
    }
    d == 0
}

impl MachineToken {
    /// The token in `file`, made and written there when the file holds none of the token's form.
    pub fn load(file: &Path) -> Result<MachineToken, String> {
        let mut t = None;
        if file.is_file() {
            let s = crate::files::read_string(file).map_err(|e| crate::files::message(&e, file))?;
            t = Some(crate::jstr::strip(&s).to_string());
        }
        let m = MachineToken { file: file.to_path_buf(), state: Mutex::new((t.clone(), None)) };
        if t.as_deref().map(|t| !shaped(t)).unwrap_or(true) {
            m.regenerate()?;
        }
        Ok(m)
    }

    /// The token, read again when its file changed.
    pub fn token(&self) -> String {
        let mut s = self.state.lock().expect("token");
        if let Ok(meta) = std::fs::metadata(&self.file) {
            if let Ok(t) = meta.modified() {
                if s.1 != Some(t) {
                    if let Ok(now) = crate::files::read_string(&self.file) {
                        let now = crate::jstr::strip(&now).to_string();
                        if shaped(&now) {
                            s.0 = Some(now);
                        }
                        s.1 = Some(t);
                    }
                }
            }
        }
        s.0.clone().unwrap_or_default()
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// A new token, written over the file.
    pub fn regenerate(&self) -> Result<String, String> {
        let t = generate();
        crate::files::replace(&self.file, format!("{}\n", t).as_bytes(), ".token", true)
            .map_err(|e| crate::files::message(&e, &self.file))?;
        self.state.lock().expect("token").0 = Some(t.clone());
        Ok(t)
    }

    pub fn matches(&self, offered: &str) -> bool {
        equal(Some(&self.token()), Some(offered))
    }
}
