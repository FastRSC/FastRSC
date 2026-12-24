//! The canonical bytes of one digest entity.

use super::fields::Fields;
use super::xxh64;

/// The canonical bytes of one digest entity (record/replay §10.6), in a buffer reused from entity to entity: every
/// integer a zigzag LEB128 varint, a boolean one byte, a string its UTF-8 length and bytes as
/// `String.getBytes(UTF_8)` gives them, a nullable string a "present" boolean first, a list its count then its
/// elements.
#[derive(Default)]
pub struct Canon {
    buf: Vec<u8>,
}

impl Canon {
    pub fn new() -> Canon {
        Canon { buf: Vec::with_capacity(512) }
    }

    pub fn reset(&mut self) -> &mut Canon {
        self.buf.clear();
        self
    }

    pub fn hash(&self, seed: u64) -> u64 {
        xxh64::hash(&self.buf, seed)
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.buf.clone()
    }

    pub fn write_varint(&mut self, v: i64) {
        let mut z = ((v << 1) ^ (v >> 63)) as u64;
        while z & !0x7F != 0 {
            self.buf.push((z & 0x7F) as u8 | 0x80);
            z >>= 7;
        }
        self.buf.push(z as u8);
    }

    pub fn write_bool(&mut self, b: bool) {
        self.buf.push(u8::from(b));
    }

    /// A string of whole characters: `String.getBytes(UTF_8)` writes a lone surrogate as `?`, which a Rust string
    /// never holds.
    pub fn write_string(&mut self, s: &str) {
        self.write_varint(s.len() as i64);
        self.buf.extend_from_slice(s.as_bytes());
    }
}

impl Fields for Canon {
    fn num(&mut self, _name: Option<&str>, v: i64) {
        self.write_varint(v);
    }

    fn bool(&mut self, _name: &str, v: bool) {
        self.write_bool(v);
    }

    fn str(&mut self, _name: &str, v: &str) {
        self.write_string(v);
    }

    fn opt_str(&mut self, _name: Option<&str>, v: Option<&str>) {
        self.write_bool(v.is_some());
        if let Some(v) = v {
            self.write_string(v);
        }
    }

    fn list(&mut self, _name: &str, count: i32) {
        self.write_varint(i64::from(count));
    }

    fn item(&mut self) {}

    fn close(&mut self) {}
}
