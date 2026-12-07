//! Files written as the Java launcher writes them: a temporary file beside the target (`Files.createTempFile`, its owner's
//! alone where the system has modes), moved over it.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// `Files.createTempFile(dir, prefix, suffix)`: a new file named `<prefix><random number><suffix>`.
pub fn temp_file(dir: &Path, prefix: &str, suffix: &str) -> io::Result<(PathBuf, File)> {
    for _ in 0..100 {
        let n = random_u64() & 0x7FFF_FFFF_FFFF_FFFF;
        let p = dir.join(format!("{}{}{}", prefix, n, suffix));
        let mut o = OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        match o.open(&p) {
            Ok(f) => return Ok((p, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no temporary file name was free"))
}

/// `bytes` over `target`, by a temporary file of `prefix` beside it moved over; the temporary file made private first
/// when `private`.
pub fn replace(target: &Path, bytes: &[u8], prefix: &str, private: bool) -> io::Result<()> {
    let dir = absolute(target).parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir)?;
    let (tmp, mut f) = temp_file(&dir, prefix, ".tmp")?;
    let r = (|| {
        if private {
            crate::platform::owner_only(&tmp, false)?;
        }
        f.write_all(bytes)?;
        drop(f);
        std::fs::rename(&tmp, target)
    })();
    let _ = std::fs::remove_file(&tmp);
    r
}

/// `Path.toAbsolutePath()`.
pub fn absolute(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf())
    }
}

/// `Path.toAbsolutePath().normalize()`.
pub fn normalized(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in absolute(p).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `Files.readAllLines`: the lines of UTF-8 text, split at `\n`, `\r\n` or `\r`; Err for text that is not UTF-8.
pub fn read_lines(p: &Path) -> io::Result<Vec<String>> {
    let b = std::fs::read(p)?;
    let s = String::from_utf8(b).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Input length = 1"))?;
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            lines.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    Ok(lines)
}

/// `Files.readString`: UTF-8, refused where it is not.
pub fn read_string(p: &Path) -> io::Result<String> {
    String::from_utf8(std::fs::read(p)?).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Input length = 1"))
}

/// Eight bytes from the system's random source.
pub fn random_u64() -> u64 {
    let mut b = [0u8; 8];
    random_bytes(&mut b);
    u64::from_le_bytes(b)
}

#[allow(deprecated)]
pub fn random_bytes(b: &mut [u8]) {
    use rustls::crypto::ring::default_provider;
    default_provider().secure_random.fill(b).expect("the system's random source");
}

/// An I/O error's message as Java's `IOException.getMessage` gives it for a file: the path, or the path and why.
pub fn message(e: &io::Error, p: &Path) -> String {
    match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::AlreadyExists => p.display().to_string(),
        _ => format!("{}: {}", p.display(), e),
    }
}
