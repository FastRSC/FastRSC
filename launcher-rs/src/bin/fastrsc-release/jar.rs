//! A jar's `Implementation-Version`, as `new JarFile(file).getManifest().getMainAttributes()` reads it: the zip's
//! central directory, its manifest entry (`META-INF/MANIFEST.MF`, else that name in any case), and the manifest's
//! sections as `java.util.jar.Manifest` parses them, its refusals the same.

use crate::{R, Thrown, io, thrown};
use std::path::Path;

const MANIFEST: &str = "META-INF/MANIFEST.MF";

fn zip_error(m: &str) -> Thrown {
    thrown("java.util.zip.ZipException", m)
}

fn manifest_error(m: String) -> Thrown {
    thrown("java.io.IOException", m)
}

fn u16_at(b: &[u8], at: usize) -> Option<usize> {
    b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize)
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    b.get(at..at + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize)
}

/// The `Implementation-Version` of the jar at `path` (`shown` in a refusal); None for a manifest without one.
pub fn implementation_version(path: &Path, shown: &str) -> R<Option<String>> {
    let b = std::fs::read(path).map_err(|e| io(&e, shown))?;
    if b.is_empty() {
        return Err(zip_error("zip file is empty"));
    }
    let entry = manifest_entry(&b)?;
    let Some(bytes) = entry else {
        return Err(thrown(
            "java.lang.NullPointerException",
            "Cannot invoke \"java.util.jar.Manifest.getMainAttributes()\" because the return value of \
             \"java.util.jar.JarFile.getManifest()\" is null",
        ));
    };
    Ok(main_attributes(&bytes)?
        .into_iter()
        .rev()
        .find(|(k, _)| k.eq_ignore_ascii_case("Implementation-Version"))
        .map(|(_, v)| v))
}

/// The manifest entry's bytes; None for a jar without one.
fn manifest_entry(b: &[u8]) -> R<Option<Vec<u8>>> {
    let low = b.len().saturating_sub(22 + 0xFFFF);
    let end = (low..=b.len().saturating_sub(22))
        .rev()
        .find(|&i| u32_at(b, i) == Some(0x06054b50))
        .ok_or_else(|| zip_error("zip END header not found"))?;
    let count = u16_at(b, end + 10).unwrap_or(0);
    let mut at = u32_at(b, end + 16).unwrap_or(usize::MAX);
    let mut entries = Vec::new();
    for _ in 0..count {
        if u32_at(b, at) != Some(0x02014b50) {
            return Err(zip_error("invalid CEN header (bad signature)"));
        }
        let field = |o: usize| u16_at(b, at + o).ok_or_else(|| zip_error("invalid CEN header (bad header size)"));
        let (method, nlen, xlen, clen) = (field(10)?, field(28)?, field(30)?, field(32)?);
        let csize = u32_at(b, at + 20).unwrap_or(0);
        let offset = u32_at(b, at + 42).unwrap_or(0);
        let name = b.get(at + 46..at + 46 + nlen).ok_or_else(|| zip_error("invalid CEN header (bad header size)"))?;
        entries.push((String::from_utf8_lossy(name).into_owned(), method, csize, offset));
        at += 46 + nlen + xlen + clen;
    }
    let found = entries.iter().find(|e| e.0 == MANIFEST).or_else(|| {
        entries.iter().find(|e| {
            e.0.len() >= 9 && e.0[..9].eq_ignore_ascii_case("META-INF/") && e.0.eq_ignore_ascii_case(MANIFEST)
        })
    });
    let Some(&(_, method, csize, offset)) = found else { return Ok(None) };
    if u32_at(b, offset) != Some(0x04034b50) {
        return Err(zip_error("invalid LOC header (bad signature)"));
    }
    let start = offset + 30 + u16_at(b, offset + 26).unwrap_or(0) + u16_at(b, offset + 28).unwrap_or(0);
    let data = b.get(start..start + csize).ok_or_else(|| zip_error("invalid LOC header (bad header size)"))?;
    match method {
        0 => Ok(Some(data.to_vec())),
        8 => miniz_oxide::inflate::decompress_to_vec(data)
            .map(Some)
            .map_err(|_| zip_error("invalid stored block lengths")),
        _ => Err(zip_error("invalid compression method")),
    }
}

/// A manifest read line by line as `Manifest.FastInputStream.readLine` reads it into a 512-byte buffer: a line ends
/// after `\n`, `\r\n` or `\r`, or at 512 bytes; a last line with no end is the end of the manifest.
struct Lines<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Lines<'a> {
    fn next(&mut self) -> Option<&'a [u8]> {
        if self.at >= self.b.len() {
            return None;
        }
        let start = self.at;
        let max = (start + 512).min(self.b.len());
        let mut i = start;
        while i < max {
            let c = self.b[i];
            i += 1;
            if c == b'\n' {
                break;
            }
            if c == b'\r' {
                if i < max && self.b[i] == b'\n' {
                    i += 1;
                }
                break;
            }
        }
        self.at = i;
        if i - start < 512 && !matches!(self.b[i - 1], b'\n' | b'\r') {
            return None;
        }
        Some(&self.b[start..i])
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.at).copied()
    }
}

/// A line's content: without its line end; Err where it has none, a line longer than the buffer.
fn content<'a>(line: &'a [u8], what: &str, n: usize) -> R<&'a [u8]> {
    let last = line[line.len() - 1];
    if last != b'\n' && last != b'\r' {
        return Err(manifest_error(format!("{} (line {})", what, n)));
    }
    let mut len = line.len() - 1;
    if len > 0 && line[len - 1] == b'\r' {
        len -= 1;
    }
    Ok(&line[..len])
}

/// `Attributes.Name`'s rule: 1 to 70 of `A-Za-z0-9_-`.
fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 70 && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// `Attributes.read`: one section's attributes, up to a blank line; the line count after it.
fn attributes(lines: &mut Lines, mut n: usize, out: &mut Vec<(String, String)>) -> R<usize> {
    let mut name: Option<String> = None;
    let mut full: Vec<u8> = Vec::new();
    while let Some(raw) = lines.next() {
        n += 1;
        let line = content(raw, "line too long", n)?;
        if line.is_empty() {
            break;
        }
        let value;
        if line[0] == b' ' {
            if name.is_none() {
                return Err(manifest_error(format!("misplaced continuation line (line {})", n)));
            }
            full.extend_from_slice(&line[1..]);
            if lines.peek() == Some(b' ') {
                continue;
            }
            value = String::from_utf8_lossy(&full).into_owned();
            full.clear();
        } else {
            let invalid = || manifest_error(format!("invalid header field (line {})", n));
            let colon = line.iter().position(|&c| c == b':').ok_or_else(invalid)?;
            if line.get(colon + 1) != Some(&b' ') {
                return Err(invalid());
            }
            name = Some(String::from_utf8_lossy(&line[..colon]).into_owned());
            if lines.peek() == Some(b' ') {
                full.clear();
                full.extend_from_slice(&line[colon + 2..]);
                continue;
            }
            value = String::from_utf8_lossy(&line[colon + 2..]).into_owned();
        }
        let key = name.clone().expect("a name");
        if !valid_name(&key) {
            return Err(manifest_error(format!("invalid header field name: {} (line {})", key, n)));
        }
        out.push((key, value));
    }
    Ok(n)
}

/// `Manifest.read`: the main section's attributes, the entries' sections after it read and refused as it refuses them.
fn main_attributes(b: &[u8]) -> R<Vec<(String, String)>> {
    let mut lines = Lines { b, at: 0 };
    let mut main = Vec::new();
    let mut n = attributes(&mut lines, 0, &mut main)?;
    let mut name: Option<Vec<u8>> = None;
    let mut skip_empty = true;
    while let Some(raw) = lines.next() {
        n += 1;
        let line = content(raw, "manifest line too long", n)?;
        if line.is_empty() && skip_empty {
            continue;
        }
        skip_empty = false;
        match name.take() {
            None => {
                if line.len() < 6 || !line[..6].eq_ignore_ascii_case(b"Name: ") {
                    return Err(manifest_error(format!("invalid manifest format (line {})", n)));
                }
                if lines.peek() == Some(b' ') {
                    name = Some(line[6..].to_vec());
                    continue;
                }
            }
            Some(mut wrapped) => {
                wrapped.extend_from_slice(line.get(1..).unwrap_or(&[]));
                if lines.peek() == Some(b' ') {
                    name = Some(wrapped);
                    continue;
                }
            }
        }
        n = attributes(&mut lines, n, &mut Vec::new())?;
        skip_empty = true;
    }
    Ok(main)
}
