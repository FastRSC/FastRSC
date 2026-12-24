//! What a script tells its owner (`bot.setStatus`, `bot.log`): a status, the last set, and a ring of the last
//! `LOG_ENTRIES` log entries, each held as its template and values, never as text. A template's fixed parts are the
//! program's (`Program::templates`), written once; a page puts the text together (docs/hosted-engine.md §13). A tick
//! writes into the thread's pending notes (`Pending`), which its end puts in the bot's (`Notes::commit`), so a tick
//! undone leaves them as they were; buffers are reused, so a warm bot's notes allocate nothing.
//!
//! The bytes, big-endian, are what a watched seat's entries carry:
//!
//! - a status: `u8 flags` (1 markdown), `u8 lines`, then each line: `u32 template` (`TEXT_LINE` for a text given
//!   whole, its one value the text), `u8 values`, then each value;
//! - a log entry: `u32 tick`, `u8 flags`, then one line as a status's;
//! - a value: `u8 tag` and its fields: `UNDEFINED`, `NULL`, `FALSE`, `TRUE`, `NUMBER` (`f64`), `TEXT` (`u16` length
//!   and UTF-8, cut to `NOTE_TEXT` UTF-16 units), `DEF` (`u8` kind as api.rs's `DEF_KINDS`, `i32` id), `TICK`
//!   (`f64`).

use crate::api::{DEF_KINDS, LOG_BYTES, LOG_ENTRIES, NOTE_BYTES, NOTE_TEXT};

/// A line given as a text, whole: its one value the text, its markdown the text's own.
pub const TEXT_LINE: u32 = u32::MAX;

pub const UNDEFINED: u8 = 0;
pub const NULL: u8 = 1;
pub const FALSE: u8 = 2;
pub const TRUE: u8 = 3;
pub const NUMBER: u8 = 4;
pub const TEXT: u8 = 5;
pub const DEF: u8 = 6;
pub const TICK: u8 = 7;

/// The flag of a status or an entry whose fixed text is markdown.
pub const MARKDOWN: u8 = 1;

/// A bot's notes between ticks.
#[derive(Clone, Default)]
pub struct Notes {
    /// The status, as written; empty for none.
    status: Vec<u8>,
    /// Bumped at each change of the status.
    status_seq: u32,
    /// The log's entries, `LOG_ENTRIES` places at most, the oldest at `head`.
    ring: Vec<Vec<u8>>,
    head: usize,
    len: usize,
    /// The entries ever put in, and of them those whose tick is written.
    log_seq: u64,
    stamped: u64,
    /// The bot's starts before this one.
    run: u32,
}

impl Notes {
    /// The status as written: empty for none.
    pub fn status(&self) -> &[u8] {
        &self.status
    }

    /// A count that moves at each change of the status.
    pub fn status_seq(&self) -> u32 {
        self.status_seq
    }

    /// The entries ever put in the log.
    pub fn log_seq(&self) -> u64 {
        self.log_seq
    }

    /// The bot's starts before the one these notes are of.
    pub fn run(&self) -> u32 {
        self.run
    }

    /// These notes, a new start's, as following `prev`, its last start's: their counts go on from its own.
    pub fn follow(&mut self, prev: &Notes) {
        self.status_seq = self.status_seq.wrapping_add(prev.status_seq).wrapping_add(1);
        self.log_seq += prev.log_seq;
        self.stamped += prev.log_seq;
        self.run = prev.run.wrapping_add(1);
    }

    /// The log's entries put in after the first `since`, oldest first, the ring's at most.
    pub fn log_since(&self, since: u64) -> impl Iterator<Item = &[u8]> {
        let n = (self.log_seq.saturating_sub(since)).min(self.len as u64) as usize;
        (self.len - n..self.len).map(move |k| self.ring[(self.head + k) % LOG_ENTRIES].as_slice())
    }

    /// The tick its entries put in since the last stamp were written in.
    pub fn stamp(&mut self, tick: u32) {
        let n = (self.log_seq - self.stamped).min(self.len as u64) as usize;
        for k in self.len - n..self.len {
            let e = &mut self.ring[(self.head + k) % LOG_ENTRIES];
            e[..4].copy_from_slice(&tick.to_be_bytes());
        }
        self.stamped = self.log_seq;
    }

    /// A tick's notes, kept: the status where it set one other than this holds, and its log entries put in the ring.
    pub(crate) fn commit(&mut self, p: &mut Pending) {
        if p.set {
            p.set = false;
            if p.status != self.status {
                std::mem::swap(&mut self.status, &mut p.status);
                self.status_seq = self.status_seq.wrapping_add(1);
            }
        }
        let n = p.n.min(LOG_ENTRIES);
        let first = p.n - n;
        if self.ring.len() < LOG_ENTRIES {
            self.ring.resize_with(LOG_ENTRIES, Vec::new);
        }
        for k in first..p.n {
            let at = if self.len < LOG_ENTRIES {
                self.len += 1;
                (self.head + self.len - 1) % LOG_ENTRIES
            } else {
                let at = self.head;
                self.head = (self.head + 1) % LOG_ENTRIES;
                at
            };
            std::mem::swap(&mut self.ring[at], &mut p.ring[k % LOG_ENTRIES]);
        }
        self.log_seq += n as u64;
        self.stamped = self.stamped.max(self.log_seq.saturating_sub(self.len as u64));
        p.n = 0;
    }

    /// The bytes it holds beyond itself.
    pub fn bytes(&self) -> usize {
        self.status.capacity() + self.ring.iter().map(|e| e.capacity() + size_of::<Vec<u8>>()).sum::<usize>()
    }

    /// The status as a page reads it (`json_status`), "null" for none.
    pub fn status_json(&self) -> String {
        json_status(&self.status)
    }

    /// The log's entries put in after the first `since`, as a page reads them: a JSON list of `json_entry`.
    pub fn log_json(&self, since: u64) -> String {
        let mut out = String::from("[");
        for (i, e) in self.log_since(since).enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&json_entry(e));
        }
        out.push(']');
        out
    }
}

/// A thread's notes of the tick under way: the status it set last, and its last `LOG_ENTRIES` log entries.
#[derive(Default)]
pub(crate) struct Pending {
    pub status: Vec<u8>,
    pub set: bool,
    ring: Vec<Vec<u8>>,
    /// The entries the tick wrote, past the ring's places too.
    n: usize,
}

impl Pending {
    pub fn clear(&mut self) {
        self.set = false;
        self.n = 0;
    }

    /// The status begun anew, its lines to come.
    pub fn begin_status(&mut self, markdown: bool) -> Writer<'_> {
        self.set = true;
        self.status.clear();
        self.status.push(if markdown { MARKDOWN } else { 0 });
        self.status.push(0);
        Writer { buf: &mut self.status, most: NOTE_BYTES, values: 0, line: false }
    }

    /// A log entry begun, its tick to be stamped, its one line to come.
    pub fn begin_entry(&mut self, markdown: bool) -> Writer<'_> {
        if self.ring.len() < LOG_ENTRIES {
            self.ring.resize_with(LOG_ENTRIES, Vec::new);
        }
        let e = &mut self.ring[self.n % LOG_ENTRIES];
        self.n += 1;
        e.clear();
        e.extend_from_slice(&[0, 0, 0, 0, if markdown { MARKDOWN } else { 0 }]);
        Writer { buf: e, most: LOG_BYTES, values: 0, line: true }
    }
}

/// Writes a status's lines or an entry's line and their values.
pub(crate) struct Writer<'a> {
    buf: &'a mut Vec<u8>,
    most: usize,
    /// Where the line under way's count of values is.
    values: usize,
    /// An entry's one line, not a status's: no count of lines.
    line: bool,
}

impl Writer<'_> {
    /// A line of template `t` (`TEXT_LINE` for a text whole), its values to follow.
    pub fn line(&mut self, t: u32) {
        if !self.line {
            self.buf[1] += 1;
        }
        self.buf.extend_from_slice(&t.to_be_bytes());
        self.values = self.buf.len();
        self.buf.push(0);
    }

    #[inline]
    fn value(&mut self, tag: u8) {
        self.buf[self.values] += 1;
        self.buf.push(tag);
    }

    pub fn tag(&mut self, tag: u8) {
        self.value(tag);
    }

    pub fn num(&mut self, x: f64) {
        self.value(NUMBER);
        self.buf.extend_from_slice(&x.to_be_bytes());
    }

    pub fn tick(&mut self, x: f64) {
        self.value(TICK);
        self.buf.extend_from_slice(&x.to_be_bytes());
    }

    pub fn def(&mut self, kind: u8, id: i32) {
        self.value(DEF);
        self.buf.push(kind);
        self.buf.extend_from_slice(&id.to_be_bytes());
    }

    /// A text, cut to `NOTE_TEXT` UTF-16 units, and shorter where the notes would be past their bytes, ending in "…"
    /// where cut.
    pub fn text(&mut self, s: &str) {
        self.value(TEXT);
        let at = self.buf.len();
        self.buf.extend_from_slice(&[0, 0]);
        // A unit is 3 bytes at most as UTF-8; "…" is 3.
        let room = self.most.saturating_sub(at + 2) / 3;
        let most = NOTE_TEXT.min(room);
        let mut units = 0;
        let mut end = s.len();
        let mut cut = false;
        if s.len() > most {
            for (i, c) in s.char_indices() {
                if units + c.len_utf16() > most {
                    cut = true;
                    break;
                }
                units += c.len_utf16();
                end = i + c.len_utf8();
            }
        }
        if cut {
            // One unit less, for the "…".
            let mut back = s[..end].chars();
            if most > 0
                && let Some(c) = back.next_back()
            {
                end -= c.len_utf8();
            }
            self.buf.extend_from_slice(&s.as_bytes()[..end]);
            if most > 0 {
                self.buf.extend_from_slice("…".as_bytes());
            }
        } else {
            self.buf.extend_from_slice(s.as_bytes());
        }
        let n = (self.buf.len() - at - 2) as u16;
        self.buf[at..at + 2].copy_from_slice(&n.to_be_bytes());
    }
}

/// Bytes read in order.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let (a, b) = self.0.split_at(n.min(self.0.len()));
        self.0 = b;
        a
    }
    fn u8(&mut self) -> u8 {
        self.take(1).first().copied().unwrap_or(0)
    }
    fn u32(&mut self) -> u32 {
        self.take(4).try_into().map_or(0, u32::from_be_bytes)
    }
    fn f64(&mut self) -> f64 {
        self.take(8).try_into().map_or(0.0, f64::from_be_bytes)
    }
}

fn json_text(out: &mut String, s: &str) {
    out.push_str(&serde_json::Value::String(s.to_owned()).to_string());
}

fn json_num(out: &mut String, x: f64) {
    if x.is_finite() {
        crate::text::js_num(out, x);
    } else {
        let mut s = String::new();
        crate::text::js_num(&mut s, x);
        json_text(out, &s);
    }
}

/// One line's JSON, `{"t": template, "v": [values]}` or `{"text": …}` for a text whole; a value a number, true or
/// false, a text ("undefined" and "null" as a template writes them; a number JSON has no form for, as its text), a def
/// `{"def": kind, "id": id}`.
fn json_line(r: &mut Reader, out: &mut String) {
    let t = r.u32();
    let n = r.u8();
    if t == TEXT_LINE {
        out.push_str("{\"text\":");
    } else {
        out.push_str(&format!("{{\"t\":{t},\"v\":["));
    }
    for i in 0..n {
        if i > 0 {
            out.push(',');
        }
        match r.u8() {
            UNDEFINED => out.push_str("\"undefined\""),
            NULL => out.push_str("\"null\""),
            FALSE => out.push_str("false"),
            TRUE => out.push_str("true"),
            NUMBER | TICK => json_num(out, r.f64()),
            TEXT => {
                let len = u16::from_be_bytes([r.u8(), r.u8()]) as usize;
                json_text(out, &String::from_utf8_lossy(r.take(len)));
            }
            DEF => {
                let kind = DEF_KINDS.get(r.u8() as usize).copied().unwrap_or("item");
                let id = r.u32() as i32;
                out.push_str(&format!("{{\"def\":\"{kind}\",\"id\":{id}}}"));
            }
            _ => out.push_str("null"),
        }
    }
    out.push_str(if t == TEXT_LINE { "}" } else { "]}" });
}

/// A status's JSON: `{"md": markdown, "lines": [line]}`, or "null" for none.
pub fn json_status(b: &[u8]) -> String {
    if b.is_empty() {
        return "null".to_owned();
    }
    let mut r = Reader(b);
    let md = r.u8() & MARKDOWN != 0;
    let n = r.u8();
    let mut out = format!("{{\"md\":{md},\"lines\":[");
    for i in 0..n {
        if i > 0 {
            out.push(',');
        }
        json_line(&mut r, &mut out);
    }
    out.push_str("]}");
    out
}

/// A log entry's JSON: `{"tick": tick, "md": markdown, "line": line}`.
pub fn json_entry(b: &[u8]) -> String {
    let mut r = Reader(b);
    let tick = r.u32();
    let md = r.u8() & MARKDOWN != 0;
    let mut out = format!("{{\"tick\":{tick},\"md\":{md},\"line\":");
    json_line(&mut r, &mut out);
    out.push('}');
    out
}
