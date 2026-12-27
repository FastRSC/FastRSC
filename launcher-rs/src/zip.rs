//! A zip's entries read by its central directory, in the order their data lies in the file: stored or deflated, Zip64
//! sizes and offsets, each one's Unix mode where the zip was made on Unix, its CRC-32 checked.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};

pub struct Entry {
    pub name: String,
    /// The mode bits of a zip made on Unix, file type included; None for another system's.
    pub mode: Option<u32>,
    method: u16,
    encrypted: bool,
    crc: u32,
    compressed: u64,
    size: u64,
    local: u64,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.name.ends_with('/')
    }
}

pub struct Zip<R = File> {
    file: R,
    pub len: u64,
    pub entries: Vec<Entry>,
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().expect("8 bytes"))
}

fn read_at(f: &mut (impl Read + Seek), at: u64, n: usize) -> io::Result<Vec<u8>> {
    let mut b = vec![0; n];
    f.seek(SeekFrom::Start(at))?;
    f.read_exact(&mut b)?;
    Ok(b)
}

impl<R: Read + Seek> Zip<R> {
    /// The zip of `file`: a file, or bytes in memory (`io::Cursor`).
    pub fn open(mut file: R) -> io::Result<Zip<R>> {
        let len = file.seek(SeekFrom::End(0))?;
        let tail_len = len.min(22 + 65535) as usize;
        let tail = read_at(&mut file, len - tail_len as u64, tail_len)?;
        let end = (0..=tail_len.saturating_sub(22))
            .rev()
            .find(|&i| u32_at(&tail, i) == 0x0605_4b50)
            .ok_or_else(|| bad("not a zip"))?;
        let end_at = len - tail_len as u64 + end as u64;
        let mut count = u16_at(&tail, end + 10) as u64;
        let mut cd_size = u32_at(&tail, end + 12) as u64;
        let mut cd_at = u32_at(&tail, end + 16) as u64;
        if (count == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_at == 0xFFFF_FFFF) && end_at >= 20 {
            let locator = read_at(&mut file, end_at - 20, 20)?;
            if u32_at(&locator, 0) == 0x0706_4b50 {
                let z = read_at(&mut file, u64_at(&locator, 8), 56)?;
                if u32_at(&z, 0) != 0x0606_4b50 {
                    return Err(bad("a Zip64 end of no Zip64 record"));
                }
                count = u64_at(&z, 32);
                cd_size = u64_at(&z, 40);
                cd_at = u64_at(&z, 48);
            }
        }
        if cd_at.checked_add(cd_size).is_none_or(|e| e > len) {
            return Err(bad("the zip's directory lies outside it"));
        }
        let cd = read_at(&mut file, cd_at, cd_size as usize)?;
        let mut entries = Vec::new();
        let mut i = 0;
        for _ in 0..count {
            if i + 46 > cd.len() || u32_at(&cd, i) != 0x0201_4b50 {
                return Err(bad("the zip's directory is cut short"));
            }
            let made_by = u16_at(&cd, i + 4);
            let flags = u16_at(&cd, i + 8);
            let (n, x, c) = (u16_at(&cd, i + 28) as usize, u16_at(&cd, i + 30) as usize, u16_at(&cd, i + 32) as usize);
            if i + 46 + n + x + c > cd.len() {
                return Err(bad("the zip's directory is cut short"));
            }
            let external = u32_at(&cd, i + 38);
            let mut e = Entry {
                name: String::from_utf8_lossy(&cd[i + 46..i + 46 + n]).into_owned(),
                mode: if made_by >> 8 == 3 && external >> 16 != 0 { Some(external >> 16) } else { None },
                method: u16_at(&cd, i + 10),
                encrypted: flags & 1 != 0,
                crc: u32_at(&cd, i + 16),
                compressed: u32_at(&cd, i + 20) as u64,
                size: u32_at(&cd, i + 24) as u64,
                local: u32_at(&cd, i + 42) as u64,
            };
            let mut extra = &cd[i + 46 + n..i + 46 + n + x];
            while extra.len() >= 4 {
                let (id, l) = (u16_at(extra, 0), u16_at(extra, 2) as usize);
                let data = &extra[4..(4 + l).min(extra.len())];
                if id == 1 {
                    let mut at = 0;
                    for v in [&mut e.size, &mut e.compressed, &mut e.local] {
                        if *v == 0xFFFF_FFFF && at + 8 <= data.len() {
                            *v = u64_at(data, at);
                            at += 8;
                        }
                    }
                }
                extra = &extra[(4 + l).min(extra.len())..];
            }
            entries.push(e);
            i += 46 + n + x + c;
        }
        entries.sort_by_key(|e| e.local);
        Ok(Zip { file, len, entries })
    }

    /// Entry `i`'s content written to `out`; `read` told where in the zip its reading is, in bytes, as it goes.
    pub fn extract(&mut self, i: usize, out: &mut dyn Write, read: &mut dyn FnMut(u64)) -> io::Result<()> {
        let e = &self.entries[i];
        if e.encrypted {
            return Err(bad(&format!("the archive's entry {} is encrypted", e.name)));
        }
        let head = read_at(&mut self.file, e.local, 30)?;
        if u32_at(&head, 0) != 0x0403_4b50 {
            return Err(bad(&format!("the archive's entry {} has no header", e.name)));
        }
        let start = e.local + 30 + u16_at(&head, 26) as u64 + u16_at(&head, 28) as u64;
        if start.checked_add(e.compressed).is_none_or(|end| end > self.len) {
            return Err(bad(&format!("the archive's entry {} lies outside it", e.name)));
        }
        self.file.seek(SeekFrom::Start(start))?;
        let counted = Counted { inner: (&mut self.file).take(e.compressed), at: start, read };
        let mut source: Box<dyn Read + '_> = match e.method {
            0 => Box::new(counted),
            8 => Box::new(flate2::read::DeflateDecoder::new(BufReader::with_capacity(64 * 1024, counted))),
            m => return Err(bad(&format!("the archive's entry {} is compressed by method {}", e.name, m))),
        };
        let mut crc = crc32fast::Hasher::new();
        let mut size = 0u64;
        let mut b = vec![0u8; 64 * 1024];
        loop {
            let n = source.read(&mut b)?;
            if n == 0 {
                break;
            }
            crc.update(&b[..n]);
            size += n as u64;
            out.write_all(&b[..n])?;
        }
        if size != e.size || crc.finalize() != e.crc {
            return Err(bad(&format!("the archive's entry {} is not the one its zip names", e.name)));
        }
        Ok(())
    }
}

struct Counted<'a, R> {
    inner: R,
    at: u64,
    read: &'a mut dyn FnMut(u64),
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(b)?;
        if n > 0 {
            self.at += n as u64;
            (self.read)(self.at);
        }
        Ok(n)
    }
}
