//! A zip archive's entries by name, as `java.util.zip.ZipFile` of JDK 27 opens an archive and reads an entry's first
//! bytes: its checks of the end header and the central directory with their messages, an entry found by its last
//! header of that name, its data read from where the local header puts it. The Zip64 end record is not looked for,
//! so an archive that needs one is read by its plain end header.

use std::collections::BTreeMap;

use super::inflate::{End, Feed, inflate};
use crate::error::WorldError;

const ENDHDR: usize = 22;
const CENHDR: usize = 46;
const LOCHDR: usize = 30;
const ZIP64_MAGICVAL: u64 = 0xFFFF_FFFF;
const ZIP64_MAGICCOUNT: usize = 0xFFFF;

pub struct ZipFile {
    bytes: Vec<u8>,
    /// Where the archive's first local header is: past any stub before it.
    locpos: u64,
    cen: Vec<u8>,
    /// Each name's header in the central directory: the last of that name.
    entries: BTreeMap<Vec<u8>, usize>,
}

fn zerror(message: impl Into<String>) -> WorldError {
    WorldError::new("java.util.zip.ZipException", message)
}

fn eof() -> WorldError {
    WorldError { exception: "java.io.EOFException", message: None }
}

fn get16(bytes: &[u8], at: usize) -> usize {
    u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize
}

fn get32(bytes: &[u8], at: usize) -> u64 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as u64
}

fn get64s(bytes: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"))
}

/// `Source.End`.
struct End22 {
    cenlen: u64,
    cenoff: u64,
    endpos: u64,
}

impl ZipFile {
    /// `new ZipFile(file)` of a file that holds `bytes`.
    pub fn open(bytes: Vec<u8>) -> Result<ZipFile, WorldError> {
        let mut zip = ZipFile { bytes, locpos: 0, cen: Vec::new(), entries: BTreeMap::new() };
        zip.init_cen()?;
        Ok(zip)
    }

    fn signature_at(&self, at: u64, signature: u64) -> bool {
        at.checked_add(4).is_some_and(|end| end <= self.bytes.len() as u64)
            && get32(&self.bytes, at as usize) == signature
    }

    /// `Source.findEND`: the last end header whose comment ends the file, or whose directory and first entry are
    /// where it says.
    fn find_end(&self) -> Result<End22, WorldError> {
        let ziplen = self.bytes.len();
        if ziplen == 0 {
            return Err(zerror("zip file is empty"));
        }
        // The search goes back over the longest comment an end header can have, a block of 8192 bytes at a time.
        const READBLOCKSZ: i64 = 8192;
        const END_MAXLEN: i64 = 0xFFFF + ENDHDR as i64;
        let step = READBLOCKSZ - ENDHDR as i64;
        let min_hdr = (ziplen as i64 - END_MAXLEN).max(0);
        let min_pos = min_hdr - step;
        let mut lowest = ziplen as i64 - READBLOCKSZ;
        while lowest - step >= min_pos {
            lowest -= step;
        }
        let Some(last) = ziplen.checked_sub(ENDHDR) else { return Err(zerror("zip END header not found")) };
        for i in (lowest.max(0) as usize..=last).rev() {
            if get32(&self.bytes, i) != 0x0605_4b50 {
                continue;
            }
            let end =
                End22 { cenlen: get32(&self.bytes, i + 12), cenoff: get32(&self.bytes, i + 16), endpos: i as u64 };
            let comlen = get16(&self.bytes, i + 20);
            if i + ENDHDR + comlen != ziplen {
                // An end header whose comment does not end the file counts only when a directory header and a local
                // header are where it puts them.
                let Some(cenpos) = end.endpos.checked_sub(end.cenlen) else { continue };
                let Some(locpos) = cenpos.checked_sub(end.cenoff) else { continue };
                if !self.signature_at(cenpos, 0x0201_4b50) || !self.signature_at(locpos, 0x0403_4b50) {
                    continue;
                }
                // RandomAccessFile.readFully of a comment the file does not hold.
                if i + ENDHDR + comlen > ziplen {
                    return Err(eof());
                }
            }
            return Ok(end);
        }
        Err(zerror("zip END header not found"))
    }

    /// `Source.initCEN`.
    fn init_cen(&mut self) -> Result<(), WorldError> {
        let end = self.find_end()?;
        if end.endpos == 0 {
            return Ok(());
        }
        if end.cenlen > end.endpos {
            return Err(zerror("invalid END header (bad central directory size)"));
        }
        let cenpos = end.endpos - end.cenlen;
        let Some(locpos) = cenpos.checked_sub(end.cenoff) else {
            return Err(zerror("invalid END header (bad central directory offset)"));
        };
        self.locpos = locpos;
        let centot = get16(&self.bytes, end.endpos as usize + 10) as u64;
        if centot > end.cenlen / CENHDR as u64 {
            return Err(zerror("invalid END header (total entries count too large)"));
        }
        self.cen = self.bytes[cenpos as usize..end.endpos as usize].to_vec();
        let cen = &self.cen;

        // A directory with more headers than the end header counts is walked again with their real count
        // (Source.countCENHeaders), so the count bounds nothing.
        let mut pos = 0;
        while pos + CENHDR <= cen.len() {
            let nlen = check_entry(cen, pos)?;
            let name = cen[pos + CENHDR..pos + CENHDR + nlen].to_vec();
            self.entries.insert(name, pos);
            pos += CENHDR + nlen + get16(cen, pos + 32) + get16(cen, pos + 30);
        }
        if pos != cen.len() {
            return Err(zerror("invalid CEN header (bad header size)"));
        }
        Ok(())
    }

    /// `Source.getEntryPos` as `ZipFile.getEntry` asks: the entry of that name, else the directory `name/`.
    fn entry_pos(&self, name: &str) -> Option<usize> {
        self.entries.get(name.as_bytes()).or_else(|| self.entries.get(format!("{name}/").as_bytes())).copied()
    }

    /// `ZipFile.entries()`: every header's name, in the central directory's order.
    pub fn names(&self) -> Vec<String> {
        let cen = &self.cen;
        let mut names = Vec::new();
        let mut pos = 0;
        while pos + CENHDR <= cen.len() {
            let nlen = get16(cen, pos + 28);
            names.push(String::from_utf8_lossy(&cen[pos + CENHDR..pos + CENHDR + nlen]).into_owned());
            pos += CENHDR + nlen + get16(cen, pos + 32) + get16(cen, pos + 30);
        }
        names
    }

    /// `ZipFile.getEntry`.
    pub fn has_entry(&self, name: &str) -> bool {
        self.entry_pos(name).is_some()
    }

    /// `getInputStream(getEntry(name)).readNBytes(wanted)`: the first `wanted` bytes of an entry's contents, or as
    /// many as it has. `None` for no such entry.
    pub fn read(&self, name: &str, wanted: usize) -> Result<Option<Vec<u8>>, WorldError> {
        let Some(pos) = self.entry_pos(name) else { return Ok(None) };
        let cen = &self.cen;
        let method = get16(cen, pos + 10);
        let csize = get32(cen, pos + 20);
        // ZipFileInputStream.initDataOffset: the local header says where the data starts.
        let loc = self.locpos + get32(cen, pos + 42);
        if loc + LOCHDR as u64 > self.bytes.len() as u64 {
            return Err(eof());
        }
        let loc = loc as usize;
        if get32(&self.bytes, loc) != 0x0403_4b50 {
            return Err(zerror("ZipFile invalid LOC header (bad signature)"));
        }
        let from = loc + LOCHDR + get16(&self.bytes, loc + 26) + get16(&self.bytes, loc + 28);
        // The entry's bytes, as many of them as the file holds.
        let from = from.min(self.bytes.len());
        let to = (from as u64 + csize).min(self.bytes.len() as u64) as usize;
        let data = &self.bytes[from..to];
        if method == 0 {
            return Ok(Some(data[..wanted.min(data.len())].to_vec()));
        }
        // ZipFile.getInputStream: the inflater's input buffer is the entry's size, or 8192 bytes for a large entry.
        let buffer = if csize == 0 || csize > 65536 { 8192 } else { csize as usize };
        let stream = inflate(data, Some(wanted), Some(Feed { buffer }));
        match stream.end {
            End::Finished | End::Full => Ok(Some(stream.out)),
            End::Truncated => Err(WorldError::new("java.io.EOFException", "Unexpected end of ZLIB input stream")),
            End::Damaged(message) => Err(zerror(message)),
        }
    }
}

/// `Source.checkAndAddEntry`: the header's name length.
fn check_entry(cen: &[u8], pos: usize) -> Result<usize, WorldError> {
    if get32(cen, pos) != 0x0201_4b50 {
        return Err(zerror("invalid CEN header (bad signature)"));
    }
    let method = get16(cen, pos + 10);
    let flag = get16(cen, pos + 8);
    if flag & 1 != 0 {
        return Err(zerror("invalid CEN header (encrypted entry)"));
    }
    if method != 0 && method != 8 {
        return Err(zerror(format!("invalid CEN header (bad compression method: {method})")));
    }
    let entry_pos = pos + CENHDR;
    let nlen = get16(cen, pos + 28);
    let elen = get16(cen, pos + 30);
    let clen = get16(cen, pos + 32);
    let header_size = CENHDR + nlen + clen + elen;
    if header_size > 0xFFFF || pos + header_size > cen.len() {
        return Err(zerror("invalid CEN header (bad header size)"));
    }
    let csize = get32(cen, pos + 20);
    let size = get32(cen, pos + 24);
    let locoff = get32(cen, pos + 42);
    let disk_no = get16(cen, pos + 34);
    if elen > 0 {
        check_extra_fields(cen, pos, entry_pos + nlen, elen, [csize, size, locoff], disk_no)?;
    } else if csize == ZIP64_MAGICVAL
        || size == ZIP64_MAGICVAL
        || locoff == ZIP64_MAGICVAL
        || disk_no == ZIP64_MAGICCOUNT
    {
        return Err(zerror("Invalid CEN header (invalid zip64 extra len size)"));
    }
    // The name, and the comment when there is one, are UTF-8.
    let comment = entry_pos + nlen + elen;
    if std::str::from_utf8(&cen[entry_pos..entry_pos + nlen]).is_err()
        || std::str::from_utf8(&cen[comment..comment + clen]).is_err()
    {
        return Err(zerror("invalid CEN header (bad entry name or comment)"));
    }
    Ok(nlen)
}

/// `Source.checkExtraFields`.
fn check_extra_fields(
    cen: &[u8],
    cen_pos: usize,
    starting_offset: usize,
    extra_field_len: usize,
    [csize, size, locoff]: [u64; 3],
    disk_no: usize,
) -> Result<(), WorldError> {
    let extra_end_offset = starting_offset + extra_field_len;
    if extra_end_offset > cen.len() {
        return Err(zerror("Invalid CEN header (extra data field size too long)"));
    }
    let mut current_offset = starting_offset;
    while current_offset + 4 <= extra_end_offset {
        let tag = get16(cen, current_offset);
        current_offset += 2;
        let tag_block_size = get16(cen, current_offset);
        current_offset += 2;
        if current_offset + tag_block_size > extra_end_offset {
            return Err(zerror(format!(
                "Invalid CEN header (invalid extra data field size for tag: 0x{tag:04x} at {cen_pos})"
            )));
        }
        if tag == 0x0001 {
            check_zip64_extra_field_values(cen, current_offset, tag_block_size, [csize, size, locoff], disk_no)?;
        }
        current_offset += tag_block_size;
    }
    Ok(())
}

/// `Source.checkZip64ExtraFieldValues`.
fn check_zip64_extra_field_values(
    cen: &[u8],
    off: usize,
    block_size: usize,
    [csize, size, locoff]: [u64; 3],
    disk_no: usize,
) -> Result<(), WorldError> {
    let mut off = off;
    let mut block_size = block_size;
    if block_size == 0 {
        if csize == ZIP64_MAGICVAL || size == ZIP64_MAGICVAL || locoff == ZIP64_MAGICVAL || disk_no == ZIP64_MAGICCOUNT
        {
            return Err(zerror("Invalid CEN header (invalid zip64 extra data field size)"));
        }
        return Ok(());
    }
    let expected_block_size = [csize, size, locoff].iter().filter(|&&v| v == ZIP64_MAGICVAL).count() * 8
        + if disk_no == ZIP64_MAGICCOUNT { 4 } else { 0 };
    if expected_block_size != block_size {
        return Err(zerror("Invalid CEN header (invalid zip64 extra data field size)"));
    }
    if size == ZIP64_MAGICVAL {
        if block_size >= 8 {
            if get64s(cen, off) < 0 {
                return Err(zerror("Invalid zip64 extra block size value"));
            }
            off += 8;
            block_size -= 8;
        } else {
            return Err(zerror("Invalid Zip64 extra block, missing size"));
        }
    }
    if csize == ZIP64_MAGICVAL {
        if block_size >= 8 {
            if get64s(cen, off) < 0 {
                return Err(zerror("Invalid zip64 extra block compressed size value"));
            }
            off += 8;
            block_size -= 8;
        } else {
            return Err(zerror("Invalid Zip64 extra block, missing compressed size"));
        }
    }
    if locoff == ZIP64_MAGICVAL {
        if block_size >= 8 {
            if get64s(cen, off) < 0 {
                return Err(zerror("Invalid zip64 extra block LOC OFFSET value"));
            }
        } else {
            return Err(zerror("Invalid Zip64 extra block, missing LOC offset value"));
        }
    }
    Ok(())
}
