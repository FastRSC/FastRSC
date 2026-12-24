//! The protocol's encoding: big-endian integers, one-byte bools, length-prefixed bytes, UTF-8 strings,
//! maps in the order of their keys' bytes, and frames of a `u32` length and that many bytes.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Read, Write};

/// The longest request or answer either side takes.
pub const MAX_FRAME: u32 = 1 << 30;

/// Bytes that are not what the protocol says comes next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed(pub String);

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A request's or an answer's bytes after its length, being read.
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes, at: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], Malformed> {
        if self.bytes.len() - self.at < n {
            return Err(Malformed(format!("needs {n} more bytes at {} of {}", self.at, self.bytes.len())));
        }
        let out = &self.bytes[self.at..self.at + n];
        self.at += n;
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }

    pub fn bool(&mut self) -> Result<bool, Malformed> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(Malformed(format!("a bool of {v}"))),
        }
    }

    pub fn u32(&mut self) -> Result<u32, Malformed> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Result<i32, Malformed> {
        Ok(self.u32()? as i32)
    }

    pub fn i64(&mut self) -> Result<i64, Malformed> {
        let b = self.take(8)?;
        Ok(i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    pub fn bytes(&mut self) -> Result<&'a [u8], Malformed> {
        let n = self.u32()?;
        self.take(n as usize)
    }

    pub fn string(&mut self) -> Result<String, Malformed> {
        let at = self.at;
        let b = self.bytes()?;
        String::from_utf8(b.to_vec()).map_err(|_| Malformed(format!("a string at {at} that is not UTF-8")))
    }

    /// A map, whose keys must come in ascending order of their bytes, none twice.
    pub fn map(&mut self) -> Result<BTreeMap<String, String>, Malformed> {
        let n = self.u32()?;
        let mut out = BTreeMap::new();
        let mut last: Option<String> = None;
        for _ in 0..n {
            let k = self.string()?;
            if let Some(l) = &last
                && l.as_bytes() >= k.as_bytes()
            {
                return Err(Malformed(format!("the map's key {k} after {l}")));
            }
            let v = self.string()?;
            last = Some(k.clone());
            out.insert(k, v);
        }
        Ok(out)
    }

    /// Refuses bytes left over.
    pub fn end(&self) -> Result<(), Malformed> {
        match self.bytes.len() - self.at {
            0 => Ok(()),
            n => Err(Malformed(format!("{n} bytes too many"))),
        }
    }
}

/// A request's or an answer's bytes after its length, being written.
#[derive(Default)]
pub struct Writer {
    body: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Writer::default()
    }

    pub fn u8(mut self, v: u8) -> Self {
        self.body.push(v);
        self
    }

    pub fn bool(self, v: bool) -> Self {
        self.u8(v as u8)
    }

    pub fn u32(mut self, v: u32) -> Self {
        self.body.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn i32(self, v: i32) -> Self {
        self.u32(v as u32)
    }

    pub fn i64(mut self, v: i64) -> Self {
        self.body.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn bytes(mut self, v: &[u8]) -> Self {
        self = self.u32(v.len() as u32);
        self.body.extend_from_slice(v);
        self
    }

    pub fn string(self, v: &str) -> Self {
        self.bytes(v.as_bytes())
    }

    /// `BTreeMap<String, _>` iterates in the order of its keys' bytes, the order the protocol writes.
    pub fn map(mut self, v: &BTreeMap<String, String>) -> Self {
        self = self.u32(v.len() as u32);
        for (k, x) in v {
            self = self.string(k).string(x);
        }
        self
    }

    /// The bytes after the length.
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// Writes the length and the bytes, and flushes.
    pub fn frame(&self, to: &mut impl Write) -> io::Result<()> {
        let mut all = Vec::with_capacity(4 + self.body.len());
        all.extend_from_slice(&(self.body.len() as u32).to_be_bytes());
        all.extend_from_slice(&self.body);
        to.write_all(&all)?;
        to.flush()
    }
}

/// Reads until `buf` is full or the stream ends; how many bytes came.
fn read_up_to(from: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match from.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(r) => n += r,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// Four bytes of a handshake; fewer when the stream ends first.
pub fn read_greeting(from: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut b = [0u8; 4];
    let n = read_up_to(from, &mut b)?;
    Ok(b[..n].to_vec())
}

/// One frame's bytes after its length; `None` when the stream ends before a frame starts. A length of 0
/// or over [`MAX_FRAME`], and a stream that ends inside a frame, are errors: the two sides are out of
/// step for good.
pub fn read_frame(from: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut head = [0u8; 4];
    match read_up_to(from, &mut head)? {
        0 => return Ok(None),
        4 => {}
        _ => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the stream ended inside a frame's length")),
    }
    let n = u32::from_be_bytes(head);
    if !(1..=MAX_FRAME).contains(&n) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("a frame of {n} bytes")));
    }
    let mut body = vec![0u8; n as usize];
    let got = read_up_to(from, &mut body)?;
    if got < body.len() {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, format!("the stream ended after {got} of {n} bytes")));
    }
    Ok(Some(body))
}
