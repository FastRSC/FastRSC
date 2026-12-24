//! A Jagex archive, read as `io/JContent.java` reads one: a six-byte header of uncompressed and compressed length,
//! then the archive, compressed whole unless the two lengths match; inside, an entry table of name hash, uncompressed
//! and compressed length.
//!
//! In bzip2 mode, decompressing an entry ignores the entry: upstream writes a `BZh1` header over bytes 2 to 5 of the
//! archive, which are the first entry's hash, and decompresses from byte 2 (`JContent.java:19-30`). So a compressed
//! entry reads as missing, and the first entry can no longer be found afterwards. Kept, though latent: map archives
//! 28 and up store their entries uncompressed inside an archive compressed whole.
//!
//! The old mode (maps before 28) decodes with upstream's `util/BZLib.java`, a bzip2 decoder for a stream without its
//! four-byte header; here a stream decoder is fed `BZh1` and the stream, which gives the same bytes for a well-formed
//! stream. Upstream would also start that decoder at byte 0 of a whole-compressed archive, the header, rather than
//! byte 6 (`JContent.java:50`); no map archive in the old mode is compressed whole, and that case here leaves the
//! archive zeroed rather than guessing what `BZLib` makes of a header.
//!
//! A file too short for what its header says is refused where Java's array index fails.

use std::path::Path;

use fastrsc_java::string;

use crate::error::WorldError;
use crate::io::bzip2;

pub struct JagArchive {
    data: Vec<u8>,
    bzip2: bool,
}

fn out_of_bounds(index: usize, length: usize) -> WorldError {
    WorldError::array_index_out_of_bounds(format!("Index {index} out of bounds for length {length}"))
}

fn byte(data: &[u8], index: usize) -> Result<i32, WorldError> {
    data.get(index).map(|&b| b as i32).ok_or_else(|| out_of_bounds(index, data.len()))
}

fn medium(data: &[u8], index: usize) -> Result<i32, WorldError> {
    Ok(byte(data, index)? << 16 | byte(data, index + 1)? << 8 | byte(data, index + 2)?)
}

impl JagArchive {
    /// `JContent.open`: `None` where upstream's open fails.
    pub fn open(file: &Path, bzip2: bool) -> Result<Option<JagArchive>, WorldError> {
        let Ok(raw) = std::fs::read(file) else { return Ok(None) };
        let mut a = JagArchive { data: Vec::new(), bzip2 };
        let uncompressed = medium(&raw, 0)? as usize;
        let compressed = medium(&raw, 3)?;
        if uncompressed as i32 == compressed {
            match raw.get(6..6 + uncompressed) {
                Some(stored) => a.data = stored.to_vec(),
                None => {
                    return Err(WorldError::array_index_out_of_bounds(format!(
                        "arraycopy: last source index {} out of bounds for byte[{}]",
                        6 + uncompressed,
                        raw.len()
                    )));
                }
            }
        } else {
            a.data = raw;
            let src = a.data.clone();
            match a.decompress(vec![0; uncompressed], &src, compressed, 0)? {
                Some(out) => a.data = out,
                None => return Ok(None),
            }
        }
        Ok(Some(a))
    }

    fn decompress(
        &mut self,
        dest: Vec<u8>,
        src: &[u8],
        compressed_length: i32,
        offset: usize,
    ) -> Result<Option<Vec<u8>>, WorldError> {
        if !self.bzip2 {
            return headerless(dest, src, offset, compressed_length).map(Some);
        }
        for (i, b) in [0x42, 0x5A, 0x68, 0x31].into_iter().enumerate() {
            match self.data.get_mut(2 + i) {
                Some(slot) => *slot = b,
                None => return Err(out_of_bounds(2 + i, self.data.len())),
            }
        }
        let length = compressed_length as usize + 4 + 4;
        // A ByteArrayInputStream over a range past the array's end reads to the array's end.
        let end = (2 + length).min(self.data.len());
        Ok(stream(&self.data[2..end], dest))
    }

    /// `JContent.unpack`: an entry by name, case-insensitively; `None` when absent or unreadable.
    pub fn unpack(&mut self, name: &str) -> Result<Option<Reader>, WorldError> {
        let entry_count = (byte(&self.data, 0)? << 8 | byte(&self.data, 1)?) as usize;
        let name = string::to_upper_case(name);
        let mut hash = 0i32;
        for unit in name.encode_utf16() {
            hash = hash.wrapping_mul(61).wrapping_add(unit as i32 - 32);
        }
        let mut offset = 2 + 10 * entry_count;
        for i in 0..entry_count {
            let e = i * 10;
            let entry_hash = byte(&self.data, 2 + e)? << 24 | medium(&self.data, 3 + e)?;
            let uncompressed = medium(&self.data, 6 + e)? as usize;
            let compressed = medium(&self.data, 9 + e)?;
            if hash == entry_hash {
                let mut out = vec![0u8; uncompressed];
                if uncompressed as i32 == compressed {
                    match self.data.get(offset..offset + uncompressed) {
                        Some(stored) => out.copy_from_slice(stored),
                        None => {
                            return Err(WorldError::array_index_out_of_bounds(format!(
                                "arraycopy: last source index {} out of bounds for byte[{}]",
                                offset + uncompressed,
                                self.data.len()
                            )));
                        }
                    }
                } else {
                    let src = self.data.clone();
                    match self.decompress(out, &src, compressed, offset)? {
                        Some(decompressed) => out = decompressed,
                        None => return Ok(None),
                    }
                }
                return Ok(Some(Reader::new(out)));
            }
            offset += compressed as usize;
        }
        Ok(None)
    }
}

/// `BZLib.decompress`: a bzip2 stream with its four-byte header left off.
fn headerless(mut dest: Vec<u8>, src: &[u8], offset: usize, length: i32) -> Result<Vec<u8>, WorldError> {
    let available = src.len() as i64 - offset as i64;
    let take = (length as i64).min(available).max(0) as usize;
    let mut with_header = vec![0x42, 0x5A, 0x68, 0x31];
    match src.get(offset..offset + take) {
        Some(stream) => with_header.extend_from_slice(stream),
        None => {
            return Err(WorldError::array_index_out_of_bounds(format!(
                "arraycopy: source index {offset} out of bounds for byte[{}]",
                src.len()
            )));
        }
    }
    // What a failed read had written stays.
    let _ = bzip2::read(&with_header, &mut dest);
    Ok(dest)
}

/// `util/BZip2.java`: one `read` of the whole output; `None` on any failure.
fn stream(src: &[u8], mut dest: Vec<u8>) -> Option<Vec<u8>> {
    bzip2::read(src, &mut dest).ok()?;
    Some(dest)
}

/// `io/JContentFile.java`: a cursor over one entry. Reading past the end fails, as upstream's does.
pub struct Reader {
    data: Vec<u8>,
    position: usize,
}

impl Reader {
    pub fn new(data: Vec<u8>) -> Reader {
        Reader { data, position: 0 }
    }

    pub fn read_byte(&mut self) -> Result<i8, WorldError> {
        Ok(self.read_unsigned_byte()? as i8)
    }

    pub fn read_unsigned_byte(&mut self) -> Result<i32, WorldError> {
        let b = byte(&self.data, self.position)?;
        self.position += 1;
        Ok(b)
    }
}
