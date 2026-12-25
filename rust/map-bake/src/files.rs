//! The file walks the bake hashes and copies with: `Files.walk` following links, and Java's orders of paths.

use std::cmp::Ordering;
use std::io;
use std::path::{Path, PathBuf};

/// Every regular file under `dir`, links followed, with its path relative to `dir` (`/` between names).
pub fn regular_files(dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    walk(dir, "", &mut out)?;
    Ok(out)
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if meta.is_dir() {
            walk(&path, &rel, out)?;
        } else if meta.is_file() {
            out.push((rel, path));
        }
    }
    Ok(())
}

/// `String.compareTo`: by UTF-16 units.
pub fn compare_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `Path.compareTo` of two paths under one directory, as the JDK compares a Unix path: by its bytes.
pub fn compare_path_bytes(a: &str, b: &str) -> Ordering {
    a.as_bytes().cmp(b.as_bytes())
}

/// Deletes `dir` and everything under it, links not followed.
pub fn delete_tree(dir: &Path) -> io::Result<()> {
    std::fs::remove_dir_all(dir)
}
