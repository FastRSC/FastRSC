//! The recorder's file format. A file is frames, one after another: `FREC`, a type byte (`Z` a zstd-compressed chunk,
//! `U` an uncompressed one), the payload's length (u64 little-endian), the payload. A chunk is everything one flush or
//! dump took, self-described:
//!
//! ```text
//! u32 version (1)
//! u64 stamp, i64 monotonic ns, i64 wall ns, f64 stamps a nanosecond     the clock (crate::clock)
//! u32 pid
//! str note                                                                flush, dump, fatal
//! str event table                                                         crate::schema::text
//! str modules                                                             crate::symbols::modules_text
//! u32 threads, each: i32 tid, str name, str class, u8 tier (0 always, 1 detail), u64 lost, u32 words, words (u64)
//! ```
//!
//! Integers little-endian; a `str` is a u32 length and UTF-8.

use crate::clock::Calibration;
use std::io::{Read, Write};

pub const MAGIC: &[u8; 4] = b"FREC";
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub calibration: Calibration,
    pub pid: u32,
    pub note: String,
    pub schema: String,
    pub modules: String,
    pub threads: Vec<ThreadWords>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadWords {
    pub tid: i32,
    pub name: String,
    pub class: String,
    pub detail: bool,
    pub lost: u64,
    pub words: Vec<u64>,
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

impl Chunk {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&self.calibration.stamp.to_le_bytes());
        out.extend_from_slice(&self.calibration.mono_ns.to_le_bytes());
        out.extend_from_slice(&self.calibration.real_ns.to_le_bytes());
        out.extend_from_slice(&self.calibration.per_ns.to_bits().to_le_bytes());
        out.extend_from_slice(&self.pid.to_le_bytes());
        put_str(&mut out, &self.note);
        put_str(&mut out, &self.schema);
        put_str(&mut out, &self.modules);
        out.extend_from_slice(&(self.threads.len() as u32).to_le_bytes());
        for t in &self.threads {
            out.extend_from_slice(&t.tid.to_le_bytes());
            put_str(&mut out, &t.name);
            put_str(&mut out, &t.class);
            out.push(u8::from(t.detail));
            out.extend_from_slice(&t.lost.to_le_bytes());
            out.extend_from_slice(&(t.words.len() as u32).to_le_bytes());
            for w in &t.words {
                out.extend_from_slice(&w.to_le_bytes());
            }
        }
        out
    }

    pub fn decode(b: &[u8]) -> Result<Chunk, String> {
        let mut r = Reader { b, at: 0 };
        let version = r.u32()?;
        if version != VERSION {
            return Err(format!("a chunk of version {version}; this reads {VERSION}"));
        }
        let calibration = Calibration {
            stamp: r.u64()?,
            mono_ns: r.u64()? as i64,
            real_ns: r.u64()? as i64,
            per_ns: f64::from_bits(r.u64()?),
        };
        let pid = r.u32()?;
        let note = r.str()?;
        let schema = r.str()?;
        let modules = r.str()?;
        let n = r.u32()?;
        let mut threads = Vec::new();
        for _ in 0..n {
            let tid = r.u32()? as i32;
            let name = r.str()?;
            let class = r.str()?;
            let detail = r.take(1)?[0] != 0;
            let lost = r.u64()?;
            let words = r.u32()? as usize;
            let mut w = Vec::with_capacity(words);
            for _ in 0..words {
                w.push(r.u64()?);
            }
            threads.push(ThreadWords { tid, name, class, detail, lost, words: w });
        }
        Ok(Chunk { calibration, pid, note, schema, modules, threads })
    }

    /// The chunk as a compressed frame.
    pub fn frame(&self) -> std::io::Result<Vec<u8>> {
        let payload = zstd::bulk::compress(&self.encode(), 3)?;
        let mut out = Vec::with_capacity(payload.len() + 13);
        out.extend_from_slice(MAGIC);
        out.push(b'Z');
        out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        out.extend_from_slice(&payload);
        Ok(out)
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let s = self.b.get(self.at..self.at + n).ok_or("a chunk cut short")?;
        self.at += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "a chunk's text not UTF-8".to_string())
    }
}

/// The chunks of a file of frames; a frame cut short at the end (a write the process did not finish) is left out.
pub fn read(mut input: impl Read) -> Result<Vec<Chunk>, String> {
    let mut all = Vec::new();
    input.read_to_end(&mut all).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut at = 0;
    while at + 13 <= all.len() {
        if &all[at..at + 4] != MAGIC {
            return Err(format!("no frame at byte {at}"));
        }
        let kind = all[at + 4];
        let len = u64::from_le_bytes(all[at + 5..at + 13].try_into().unwrap()) as usize;
        let Some(payload) = all.get(at + 13..at + 13 + len) else { break };
        let bytes = match kind {
            b'Z' => zstd::bulk::decompress(payload, 1 << 31).map_err(|e| format!("frame at byte {at}: {e}"))?,
            b'U' => payload.to_vec(),
            k => return Err(format!("frame at byte {at}: type {k}")),
        };
        out.push(Chunk::decode(&bytes).map_err(|e| format!("frame at byte {at}: {e}"))?);
        at += 13 + len;
    }
    Ok(out)
}

/// Appends a frame to `w`, as one write.
pub fn append(w: &mut impl Write, frame: &[u8]) -> std::io::Result<()> {
    w.write_all(frame)?;
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_reads_back_from_its_frame_and_a_cut_frame_is_left_out() {
        let c = Chunk {
            calibration: Calibration { stamp: 5, mono_ns: 6, real_ns: 7, per_ns: 2.5 },
            pid: 42,
            note: "flush".into(),
            schema: crate::schema::text(),
            modules: "m".into(),
            threads: vec![ThreadWords {
                tid: 9,
                name: "1".into(),
                class: "world".into(),
                detail: false,
                lost: 3,
                words: vec![1, 2, u64::MAX],
            }],
        };
        let mut file = c.frame().unwrap();
        file.extend_from_slice(&c.frame().unwrap()[..20]);
        assert_eq!(read(&file[..]).unwrap(), vec![c]);
    }
}
