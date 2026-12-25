//! `fastrsc.server.net.BotNotes`: a hosted bot's notes as the engine sends them ([`super::engine_frames::NOTES`], bot_lang's notes.rs):
//! its status and its log's entries, each line a template's index and its values, read into the JSON a page reads
//! (docs/hosted-engine.md §13.1). A line is `{"t", "v"}`, the template's index in its program's `templates` and the
//! values between its fixed parts, `{"parts", "v"}` with the parts given in its place, or `{"text"}` for a text given
//! whole; a value a number, `true` or `false`, a text, or a def `{"def", "id", "name"}`. A status is `{"md", "lines"}`,
//! an entry `{"tick", "md", "line"}`. Bytes that do not read are [`Malformed`]. Written by hand, as Java's is. A
//! deliberate deviation (design §2, D-hosted-engine).

use super::engine_frames::{In, Malformed};

/// A line given as a text, whole.
pub const TEXT_LINE: i64 = 0xFFFF_FFFF;

pub const MARKDOWN: i32 = 1;

const DEF_KINDS: [&str; 6] = ["item", "npc", "scenery", "wall", "prayer", "spell"];

const HEX: &[u8; 16] = b"0123456789abcdef";

/// A def's name, by its kind's number (bot_lang's api.rs `DEF_KINDS`) and its id; None for none.
pub type Names<'a> = &'a dyn Fn(i32, i32) -> Option<String>;

/// Names no def.
pub fn no_names(_: i32, _: i32) -> Option<String> {
    None
}

/// A status's bytes as a page reads it, each def given its name where `names` has one; `null` for no bytes.
pub fn status(b: &[u8], names: Names) -> Result<String, Malformed> {
    status_with(b, names, None)
}

/// As [`status`], each template's line given its fixed parts from `templates` ([`parts`]) in place of its index: a
/// status that needs no program, as a bot's row keeps it once it stopped. A template it does not have is its values
/// alone, between empty parts.
pub fn status_with(b: &[u8], names: Names, templates: Option<&[Vec<String>]>) -> Result<String, Malformed> {
    if b.is_empty() {
        return Ok("null".to_string());
    }
    let mut r = In::new(b);
    let mut o = String::from("{\"md\":");
    o.push_str(if r.u8()? & MARKDOWN != 0 { "true" } else { "false" });
    o.push_str(",\"lines\":[");
    let n = r.u8()?;
    for i in 0..n {
        if i > 0 {
            o.push(',');
        }
        line(&mut o, &mut r, names, templates)?;
    }
    done(&r)?;
    o.push_str("]}");
    Ok(o)
}

/// A log entry's bytes as a page reads it, each def given its name where `names` has one.
pub fn entry(b: &[u8], names: Names) -> Result<String, Malformed> {
    let mut r = In::new(b);
    let mut o = format!("{{\"tick\":{}", r.u32()?);
    o.push_str(",\"md\":");
    o.push_str(if r.u8()? & MARKDOWN != 0 { "true" } else { "false" });
    o.push_str(",\"line\":");
    line(&mut o, &mut r, names, None)?;
    done(&r)?;
    o.push('}');
    Ok(o)
}

fn line(o: &mut String, r: &mut In, names: Names, templates: Option<&[Vec<String>]>) -> Result<(), Malformed> {
    let t = r.u32()?;
    let n = r.u8()?;
    if t == TEXT_LINE {
        if n != 1 {
            return Err(Malformed(format!("a note's text line of {n} values")));
        }
        o.push_str("{\"text\":");
        value(o, r, names)?;
        o.push('}');
        return Ok(());
    }
    match templates {
        None => {
            o.push_str("{\"t\":");
            o.push_str(&t.to_string());
        }
        Some(templates) => {
            let parts = usize::try_from(t).ok().and_then(|t| templates.get(t));
            o.push_str("{\"parts\":[");
            for i in 0..=n as usize {
                if i > 0 {
                    o.push(',');
                }
                quote(o, parts.filter(|p| p.len() == n as usize + 1).map_or("", |p| p[i].as_str()));
            }
            o.push(']');
        }
    }
    o.push_str(",\"v\":[");
    for i in 0..n {
        if i > 0 {
            o.push(',');
        }
        value(o, r, names)?;
    }
    o.push_str("]}");
    Ok(())
}

fn value(o: &mut String, r: &mut In, names: Names) -> Result<(), Malformed> {
    let tag = r.u8()?;
    match tag {
        0 => o.push_str("\"undefined\""),
        1 => o.push_str("\"null\""),
        2 => o.push_str("false"),
        3 => o.push_str("true"),
        4 | 7 => {
            let x = f64::from_bits(r.u64()? as u64);
            if x.is_nan() {
                o.push_str("\"NaN\"");
            } else if x.is_infinite() {
                o.push_str(if x > 0.0 { "\"Infinity\"" } else { "\"-Infinity\"" });
            } else if x == fastrsc_java::number::rint(x) && x.abs() < 9_007_199_254_740_992.0 {
                o.push_str(&(x as i64).to_string());
            } else {
                o.push_str(&fastrsc_java::decimal::double_to_string(x));
            }
        }
        5 => {
            let n = r.u16()? as usize;
            quote(o, &fastrsc_java::string::decode_utf8(&r.bytes(n)?));
        }
        6 => {
            let kind = r.u8()?;
            let id = r.u32()? as i32;
            o.push_str("{\"def\":\"");
            o.push_str(DEF_KINDS.get(kind as usize).copied().unwrap_or("item"));
            o.push_str("\",\"id\":");
            o.push_str(&id.to_string());
            if let Some(name) = names(kind, id) {
                o.push_str(",\"name\":");
                quote(o, &name);
            }
            o.push('}');
        }
        _ => return Err(Malformed(format!("a note's value of tag {tag}"))),
    }
    Ok(())
}

fn done(r: &In) -> Result<(), Malformed> {
    if r.left() != 0 {
        return Err(Malformed(format!("{} B past a note", r.left())));
    }
    Ok(())
}

/// `s` as a JSON string onto `o`.
pub fn quote<'a>(o: &'a mut String, s: &str) -> &'a mut String {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let c = c as usize;
                o.push_str("\\u");
                for shift in [12, 8, 4, 0] {
                    o.push(HEX[(c >> shift) & 15] as char);
                }
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// A program's templates, the JSON of its IR's top-level `templates` as it stands there, a list of each one's fixed
/// parts; `[]` for none or for an IR that does not read.
pub fn templates(ir: &str) -> String {
    let units: Vec<u16> = ir.encode_utf16().collect();
    let mut s = Scan { s: &units, at: 0 };
    let found = (|| -> Result<Option<String>, ()> {
        s.space();
        if !s.eat('{') {
            return Ok(None);
        }
        s.space();
        if s.eat('}') {
            return Ok(None);
        }
        loop {
            s.space();
            let key = s.string()?;
            s.space();
            s.expect(':')?;
            s.space();
            let from = s.at;
            s.skip_value()?;
            if key == "templates" {
                // Units of a Rust string, cut at a JSON delimiter: whole characters, which Java's substring keeps.
                return Ok(Some(String::from_utf16_lossy(&units[from..s.at])));
            }
            s.space();
            if !s.eat(',') {
                return Ok(None);
            }
        }
    })();
    found.ok().flatten().unwrap_or_else(|| "[]".to_string())
}

/// Templates' JSON ([`templates`]) read: each one's fixed parts; none for JSON that does not read so.
pub fn parts(templates: &str) -> Vec<Vec<String>> {
    let units: Vec<u16> = templates.encode_utf16().collect();
    let mut s = Scan { s: &units, at: 0 };
    let read = (|| -> Result<Vec<Vec<String>>, ()> {
        let mut out = Vec::new();
        s.space();
        s.expect('[')?;
        s.space();
        if s.eat(']') {
            return Ok(out);
        }
        loop {
            s.space();
            s.expect('[')?;
            let mut parts = Vec::new();
            s.space();
            if !s.eat(']') {
                loop {
                    s.space();
                    parts.push(s.string()?);
                    s.space();
                    if !s.eat(',') {
                        break;
                    }
                }
                s.expect(']')?;
            }
            out.push(parts);
            s.space();
            if !s.eat(',') {
                break;
            }
        }
        s.expect(']')?;
        Ok(out)
    })();
    read.unwrap_or_default()
}

/// UTF-16 units as Java's `String` holds them, each lone surrogate, which a `\u` escape may give (BotNotes.java:287)
/// and a bot's template may hold (bot_lang's ir.rs), as `?`: what the driver writes of it where a status kept reaches
/// the store (BotNotes.java:93, HostedDesired.java:327).
fn java_text(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied()).map(|c| c.unwrap_or('?')).collect()
}

/// A reader of JSON text, in UTF-16 units as Java's is: its strings read, any other value stepped over. Err where
/// Java's throws.
struct Scan<'a> {
    s: &'a [u16],
    at: usize,
}

impl Scan<'_> {
    fn char_at(&self, i: usize) -> Result<u16, ()> {
        self.s.get(i).copied().ok_or(())
    }

    fn space(&mut self) {
        while self.at < self.s.len() && matches!(self.s[self.at], 0x20 | 0x0A | 0x0D | 0x09) {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        if self.at < self.s.len() && self.s[self.at] == c as u16 {
            self.at += 1;
            return true;
        }
        false
    }

    fn expect(&mut self, c: char) -> Result<(), ()> {
        if self.eat(c) { Ok(()) } else { Err(()) }
    }

    fn string(&mut self) -> Result<String, ()> {
        self.expect('"')?;
        let mut o: Vec<u16> = Vec::new();
        loop {
            let c = self.char_at(self.at)?;
            self.at += 1;
            if c == b'"' as u16 {
                return Ok(java_text(&o));
            }
            if c != b'\\' as u16 {
                o.push(c);
                continue;
            }
            let e = self.char_at(self.at)?;
            self.at += 1;
            match e {
                0x62 => o.push(0x08),
                0x66 => o.push(0x0C),
                0x6E => o.push(0x0A),
                0x72 => o.push(0x0D),
                0x74 => o.push(0x09),
                0x75 => {
                    o.push(self.hex4()?);
                    self.at += 4;
                }
                _ => o.push(e),
            }
        }
    }

    /// `Integer.parseInt(s, at, at + 4, 16)` as a char: a sign allowed first, as Java's is.
    fn hex4(&self) -> Result<u16, ()> {
        if self.at + 4 > self.s.len() {
            return Err(());
        }
        let digits = String::from_utf16(&self.s[self.at..self.at + 4]).map_err(|_| ())?;
        let (negative, rest) = match digits.as_bytes()[0] {
            b'-' => (true, &digits[1..]),
            b'+' => (false, &digits[1..]),
            _ => (false, &digits[..]),
        };
        if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(());
        }
        let v = i32::from_str_radix(rest, 16).map_err(|_| ())?;
        Ok((if negative { -v } else { v }) as u16)
    }

    /// Past the value here: a string, or anything else up to its end at the depth it began.
    fn skip_value(&mut self) -> Result<(), ()> {
        if self.char_at(self.at)? == b'"' as u16 {
            self.string()?;
            return Ok(());
        }
        let mut depth = 0;
        while self.at < self.s.len() {
            let c = self.s[self.at];
            if c == b'"' as u16 {
                self.string()?;
                continue;
            }
            if c == b'[' as u16 || c == b'{' as u16 {
                depth += 1;
            } else if c == b']' as u16 || c == b'}' as u16 {
                if depth == 0 {
                    return Ok(());
                }
                depth -= 1;
                if depth == 0 {
                    self.at += 1;
                    return Ok(());
                }
            } else if c == b',' as u16 && depth == 0 {
                return Ok(());
            }
            self.at += 1;
        }
        Ok(())
    }
}
