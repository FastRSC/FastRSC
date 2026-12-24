//! The dump's JSON.

use super::fields::Fields;
use std::fmt::Write;

/// The dump's JSON (record/replay §10.6, Dump), written field by field as [`Fields`] gives them.
pub struct DumpJson {
    sb: String,
    first: [bool; 32],
    closers: [char; 32],
    depth: usize,
}

impl Default for DumpJson {
    fn default() -> DumpJson {
        DumpJson::new()
    }
}

impl DumpJson {
    pub fn new() -> DumpJson {
        let mut first = [false; 32];
        first[0] = true;
        DumpJson { sb: String::with_capacity(1 << 16), first, closers: ['\0'; 32], depth: 0 }
    }

    pub fn object(&mut self, name: &str) {
        self.open(Some(name), '{', '}');
    }

    pub fn array(&mut self, name: &str) {
        self.open(Some(name), '[', ']');
    }

    pub fn hex(&mut self, name: &str, v: u64) {
        self.name(Some(name));
        let _ = write!(self.sb, "\"{v:016x}\"");
    }

    fn open(&mut self, name: Option<&str>, open: char, close: char) {
        self.name(name);
        self.sb.push(open);
        self.depth += 1;
        self.first[self.depth] = true;
        self.closers[self.depth] = close;
    }

    fn name(&mut self, name: Option<&str>) {
        if !self.first[self.depth] {
            self.sb.push(',');
        }
        self.first[self.depth] = false;
        if let Some(name) = name {
            self.quote(name);
            self.sb.push(':');
        }
    }

    /// Escapes by UTF-16 unit, as the Java does by `char`; a character past the BMP is two units neither of which is
    /// escaped, so it goes as it is.
    fn quote(&mut self, s: &str) {
        self.sb.push('"');
        for c in s.chars() {
            match c {
                '"' => self.sb.push_str("\\\""),
                '\\' => self.sb.push_str("\\\\"),
                '\n' => self.sb.push_str("\\n"),
                '\r' => self.sb.push_str("\\r"),
                '\t' => self.sb.push_str("\\t"),
                _ => {
                    let u = c as u32;
                    if u < 0x20 || (0x7F..=0x9F).contains(&u) || u == 0x2028 || u == 0x2029 {
                        let _ = write!(self.sb, "\\u{u:04x}");
                    } else {
                        self.sb.push(c);
                    }
                }
            }
        }
        self.sb.push('"');
    }

    pub fn into_string(self) -> String {
        self.sb
    }
}

impl Fields for DumpJson {
    fn num(&mut self, name: Option<&str>, v: i64) {
        self.name(name);
        let _ = write!(self.sb, "{v}");
    }

    fn bool(&mut self, name: &str, v: bool) {
        self.name(Some(name));
        self.sb.push_str(if v { "true" } else { "false" });
    }

    fn str(&mut self, name: &str, v: &str) {
        self.name(Some(name));
        self.quote(v);
    }

    fn opt_str(&mut self, name: Option<&str>, v: Option<&str>) {
        self.name(name);
        match v {
            None => self.sb.push_str("null"),
            Some(v) => self.quote(v),
        }
    }

    fn list(&mut self, name: &str, _count: i32) {
        self.open(Some(name), '[', ']');
    }

    fn item(&mut self) {
        self.open(None, '{', '}');
    }

    fn close(&mut self) {
        self.sb.push(self.closers[self.depth]);
        self.depth -= 1;
    }
}
