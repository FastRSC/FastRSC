//! A gzip file's contents, as `java.util.zip.GZIPInputStream` reads them: every member, one after another.

use super::inflate::{End, inflate};

/// Why a gzip file's contents end early, by what a reader of `GZIPInputStream` gets there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The `EOFException` of a file that ends inside its first header.
    HeaderCutShort,
    /// A `ZipException` with this message.
    Format(&'static str),
    /// The `EOFException` of a file that ends inside a member's stream or trailer.
    CutShort,
}

/// A gzip file read to its end, or to where reading it fails.
pub struct Contents {
    /// What a reader gets before the refusal, or all of it.
    pub bytes: Vec<u8>,
    pub refusal: Option<Refusal>,
}

/// The contents; `Err` says what is wrong with the file.
pub fn read(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let contents = contents(bytes);
    match contents.refusal {
        None => Ok(contents.bytes),
        Some(Refusal::Format(message)) => Err(message.to_string()),
        Some(Refusal::HeaderCutShort | Refusal::CutShort) => Err("Unexpected end of ZLIB input stream".to_string()),
    }
}

/// `new GZIPInputStream(bytes)` read to its end.
pub fn contents(bytes: &[u8]) -> Contents {
    let mut out = Vec::new();
    let mut at = 0;
    let mut first = true;
    loop {
        let body = match header(&bytes[at..]) {
            Ok(body) => body,
            Err(refusal) if first => return Contents { bytes: out, refusal: Some(refusal) },
            // What follows a member and is no member is ignored (GZIPInputStream.readTrailer).
            Err(_) => return Contents { bytes: out, refusal: None },
        };
        let stream = inflate(&bytes[at + body..], None, None);
        out.extend_from_slice(&stream.out);
        match stream.end {
            End::Finished => {}
            End::Truncated | End::Full => return Contents { bytes: out, refusal: Some(Refusal::CutShort) },
            End::Damaged(message) => return Contents { bytes: out, refusal: Some(Refusal::Format(message)) },
        }
        let trailer = at + body + stream.consumed;
        let Some(t) = bytes.get(trailer..trailer + 8) else {
            return Contents { bytes: out, refusal: Some(Refusal::CutShort) };
        };
        let crc = u32::from_le_bytes([t[0], t[1], t[2], t[3]]);
        let size = u32::from_le_bytes([t[4], t[5], t[6], t[7]]);
        if crc != crc32(&stream.out) || size != stream.out.len() as u32 {
            return Contents { bytes: out, refusal: Some(Refusal::Format("Corrupt GZIP trailer")) };
        }
        at = trailer + 8;
        first = false;
        if at == bytes.len() {
            return Contents { bytes: out, refusal: None };
        }
    }
}

/// `GZIPInputStream.readHeader`: where a member's deflate stream starts, past its header.
fn header(bytes: &[u8]) -> Result<usize, Refusal> {
    let byte = |at: usize| bytes.get(at).copied().ok_or(Refusal::HeaderCutShort);
    if byte(0)? != 0x1f || byte(1)? != 0x8b {
        return Err(Refusal::Format("Not in GZIP format"));
    }
    if byte(2)? != 8 {
        return Err(Refusal::Format("Unsupported compression method"));
    }
    let flags = byte(3)?;
    // MTIME, XFL and OS.
    byte(9)?;
    let mut at = 10;
    if flags & 4 != 0 {
        let extra = byte(at)? as usize | (byte(at + 1)? as usize) << 8;
        at += 2 + extra;
        if at > bytes.len() {
            return Err(Refusal::HeaderCutShort);
        }
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            while byte(at)? != 0 {
                at += 1;
            }
            at += 1;
        }
    }
    if flags & 2 != 0 {
        let expected = crc32(&bytes[..at]) & 0xffff;
        if (byte(at)? as u32 | (byte(at + 1)? as u32) << 8) != expected {
            return Err(Refusal::Format("Corrupt GZIP header"));
        }
        at += 2;
    }
    Ok(at)
}

/// The CRC-32 of gzip and zip.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
