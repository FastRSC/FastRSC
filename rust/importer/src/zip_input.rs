//! `java.util.zip.ZipInputStream` as `WebsiteExport.entries` reads a zip: entry after entry by their local headers
//! from the start, the central directory never read; a stored entry's bytes as its header sizes them, a deflated
//! one's until its stream ends, its sizes and CRC then checked against the header or the data descriptor after it.

use flate2::{Decompress, FlushDecompress, Status};

/// What reading fails with: `ZipException`, another `IOException` (`EOFException`), or an entry past the limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZipError {
    Zip(String),
    Io(String),
    /// The entry's name.
    TooLarge(String),
}

const LOCSIG: u32 = 0x0403_4b50;
const EXTSIG: u32 = 0x0807_4b50;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(data);
    crc.sum()
}

/// `Long.toHexString` of a CRC.
fn hex(v: u32) -> String {
    format!("{v:x}")
}

/// The zip's entries but its directories, by name in the order first met, a later entry of a name replacing the
/// earlier's bytes (`LinkedHashMap.put`); an entry whose bytes pass `limit` refused.
pub fn entries(zip: &[u8], limit: usize) -> Result<Vec<(String, Vec<u8>)>, ZipError> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut at = 0usize;
    loop {
        // A header that is not there, or not whole, ends the entries (ZipInputStream.readLOC).
        if zip.len() < at + 30 || u32_at(zip, at) != LOCSIG {
            break;
        }
        let flag = u16_at(zip, at + 6);
        let method = u16_at(zip, at + 8);
        let header_crc = u32_at(zip, at + 14);
        let header_csize = u32_at(zip, at + 18);
        let header_size = u32_at(zip, at + 22);
        let name_len = usize::from(u16_at(zip, at + 26));
        let extra_len = usize::from(u16_at(zip, at + 28));
        let name_at = at + 30;
        let Some(name) = zip.get(name_at..name_at + name_len) else {
            return Err(ZipError::Io("Unexpected end of ZLIB input stream".to_string()));
        };
        let name = String::from_utf8_lossy(name).into_owned();
        let data_at = name_at + name_len + extra_len;
        if data_at > zip.len() {
            return Err(ZipError::Io("Unexpected end of ZLIB input stream".to_string()));
        }
        if flag & 1 == 1 {
            return Err(ZipError::Zip("encrypted ZIP entry not supported".to_string()));
        }
        if flag & 8 == 8 && method != DEFLATED {
            return Err(ZipError::Zip("only DEFLATED entries can have EXT descriptor".to_string()));
        }
        let data = match method {
            STORED => {
                let size = header_size as usize;
                if size > limit {
                    return Err(ZipError::TooLarge(name));
                }
                let Some(bytes) = zip.get(data_at..data_at + size) else {
                    return Err(ZipError::Zip("unexpected EOF".to_string()));
                };
                let crc = crc32(bytes);
                if size > 0 && crc != header_crc {
                    return Err(ZipError::Zip(format!(
                        "invalid entry CRC (expected 0x{} but got 0x{})",
                        hex(header_crc),
                        hex(crc)
                    )));
                }
                at = data_at + size;
                bytes.to_vec()
            }
            DEFLATED => {
                let input = &zip[data_at..];
                let mut d = Decompress::new(false);
                let mut bytes: Vec<u8> = Vec::new();
                loop {
                    if bytes.len() == bytes.capacity() {
                        bytes.reserve(64 * 1024);
                    }
                    let read = d.total_in() as usize;
                    let written = bytes.len();
                    let status = d
                        .decompress_vec(&input[read..], &mut bytes, FlushDecompress::None)
                        .map_err(|e| ZipError::Zip(e.message().unwrap_or("Invalid ZLIB data format").to_string()))?;
                    if bytes.len() > limit {
                        return Err(ZipError::TooLarge(name));
                    }
                    if status == Status::StreamEnd {
                        break;
                    }
                    let moved = d.total_in() as usize != read || bytes.len() != written;
                    if !moved && d.total_in() as usize >= input.len() {
                        return Err(ZipError::Io("Unexpected end of ZLIB input stream".to_string()));
                    }
                }
                let read = d.total_in();
                let mut end = data_at + read as usize;
                let (crc, csize, size) = if flag & 8 == 8 {
                    let Some(tail) = zip.get(end..end + 12) else {
                        return Err(ZipError::Io("Unexpected end of ZLIB input stream".to_string()));
                    };
                    if u32_at(tail, 0) == EXTSIG {
                        let Some(tail) = zip.get(end..end + 16) else {
                            return Err(ZipError::Io("Unexpected end of ZLIB input stream".to_string()));
                        };
                        end += 16;
                        (u32_at(tail, 4), u32_at(tail, 8), u32_at(tail, 12))
                    } else {
                        end += 12;
                        (u32_at(tail, 0), u32_at(tail, 4), u32_at(tail, 8))
                    }
                } else {
                    (header_crc, header_csize, header_size)
                };
                if u64::from(size) != d.total_out() {
                    return Err(ZipError::Zip(format!(
                        "invalid entry size (expected {size} but got {} bytes)",
                        d.total_out()
                    )));
                }
                if u64::from(csize) != read {
                    return Err(ZipError::Zip(format!(
                        "invalid entry compressed size (expected {csize} but got {read} bytes)"
                    )));
                }
                let got = crc32(&bytes);
                if got != crc {
                    return Err(ZipError::Zip(format!(
                        "invalid entry CRC (expected 0x{} but got 0x{})",
                        hex(crc),
                        hex(got)
                    )));
                }
                at = end;
                bytes
            }
            _ => return Err(ZipError::Zip("invalid compression method".to_string())),
        };
        if name.ends_with('/') {
            continue;
        }
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(e) => e.1 = data,
            None => out.push((name, data)),
        }
    }
    Ok(out)
}
