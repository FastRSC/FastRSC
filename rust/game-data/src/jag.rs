//! `JagArchive` and `JagFile`: the landscape's JAG archives as the map reads them. An entry that is compressed is
//! read from its own offset (the server's loader reads from the body's start, which no map archive exercises, their
//! entries all being stored: JContent.java:29 at df86308af).

use std::io;
use std::path::Path;

use fastrsc_world::io::bzip2;

pub struct JagArchive {
    data: Vec<u8>,
}

const BZIP2_HEADER: [u8; 4] = [0x42, 0x5A, 0x68, 0x31];

impl JagArchive {
    /// The archive at `file`; none for no file, one under 6 bytes, or a body that does not decompress. Only bzip2
    /// archives decompress.
    pub fn open(file: &Path, bzip2: bool) -> io::Result<Option<JagArchive>> {
        if !file.exists() {
            return Ok(None);
        }
        let data = std::fs::read(file)?;
        if data.len() < 6 {
            return Ok(None);
        }
        let uncompressed = medium(&data, 0);
        let compressed = medium(&data, 3);
        if uncompressed == compressed {
            let body = data.get(6..6 + uncompressed).ok_or_else(|| short(file))?;
            return Ok(Some(JagArchive { data: body.to_vec() }));
        }
        if !bzip2 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "non-bzip2 jag archives (based_map_data < 28) not supported",
            ));
        }
        let mut src = data;
        src[2..6].copy_from_slice(&BZIP2_HEADER);
        let end = (2 + compressed + 4).min(src.len());
        Ok(bunzip(&src[2..end], uncompressed).map(|data| JagArchive { data }))
    }

    /// The entry named `filename` (compared upper-cased, by the archive's name hash); none for no entry or one that
    /// does not decompress. An entry past the archive's end is refused.
    pub fn unpack(&self, filename: &str) -> io::Result<Option<JagFile>> {
        let data = &self.data;
        let entry_count = (usize::from(data[0]) << 8) | usize::from(data[1]);
        let mut hash: i32 = 0;
        for c in filename.to_uppercase().encode_utf16() {
            hash = hash.wrapping_mul(61).wrapping_add(i32::from(c) - 32);
        }
        let mut offset = 2 + 10 * entry_count;
        for i in 0..entry_count {
            let eo = 2 + i * 10;
            let entry_hash = i32::from_be_bytes([data[eo], data[eo + 1], data[eo + 2], data[eo + 3]]);
            let uncompressed = medium(data, eo + 4);
            let compressed = medium(data, eo + 7);
            if hash == entry_hash {
                let stored = if uncompressed == compressed { uncompressed } else { compressed };
                let bytes = data
                    .get(offset..offset + stored)
                    .ok_or_else(|| crate::error(format!("entry {filename} runs past the archive's end")))?;
                if uncompressed == compressed {
                    return Ok(Some(JagFile::new(bytes.to_vec())));
                }
                let mut src = BZIP2_HEADER.to_vec();
                src.extend_from_slice(bytes);
                return Ok(bunzip(&src, uncompressed).map(JagFile::new));
            }
            offset += compressed;
        }
        Ok(None)
    }
}

fn medium(data: &[u8], at: usize) -> usize {
    (usize::from(data[at]) << 16) | (usize::from(data[at + 1]) << 8) | usize::from(data[at + 2])
}

fn short(file: &Path) -> io::Error {
    crate::error(format!("{} is shorter than its header says", file.display()))
}

fn bunzip(src: &[u8], uncompressed: usize) -> Option<Vec<u8>> {
    let mut dest = vec![0; uncompressed];
    bzip2::read(src, &mut dest).ok()?;
    Some(dest)
}

/// An entry's bytes, read in order. Reading past the end is remembered, and [`overran`](Self::overran) reports it:
/// the Java throws there, failing the sector.
pub struct JagFile {
    data: Vec<u8>,
    pos: usize,
    overran: bool,
}

impl JagFile {
    pub fn new(data: Vec<u8>) -> JagFile {
        JagFile { data, pos: 0, overran: false }
    }

    pub fn read_byte(&mut self) -> i8 {
        self.read_unsigned_byte() as u8 as i8
    }

    pub fn read_unsigned_byte(&mut self) -> i32 {
        match self.data.get(self.pos) {
            Some(&b) => {
                self.pos += 1;
                i32::from(b)
            }
            None => {
                self.overran = true;
                0
            }
        }
    }

    pub fn overran(&self) -> bool {
        self.overran
    }
}
