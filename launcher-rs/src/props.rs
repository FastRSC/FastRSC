//! `java.util.Properties` as the launcher reads and writes its files: `load`'s lines, escapes and continuations, and
//! `store`'s comment, date and escaped `key=value` lines in key order.

/// A properties file's entries, a key put again replacing its value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props(pub Vec<(String, String)>);

impl Props {
    pub fn new() -> Props {
        Props(Vec::new())
    }
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.iter().find(|e| e.0 == k).map(|e| e.1.as_str())
    }
    pub fn set(&mut self, k: &str, v: &str) {
        for e in self.0.iter_mut() {
            if e.0 == k {
                e.1 = v.to_string();
                return;
            }
        }
        self.0.push((k.to_string(), v.to_string()));
    }
    pub fn keys(&self) -> Vec<String> {
        self.0.iter().map(|e| e.0.clone()).collect()
    }

    /// `Properties.load(Reader)` of `text`; Err for a malformed `\uxxxx`.
    pub fn load(text: &str) -> Result<Props, String> {
        let chars: Vec<char> = text.chars().collect();
        let mut p = Props::new();
        let mut r = LineReader { s: &chars, off: 0 };
        while let Some(line) = r.read_line() {
            let limit = line.len();
            let mut key_len = 0;
            let mut value_start = limit;
            let mut has_sep = false;
            let mut preceding = false;
            while key_len < limit {
                let c = line[key_len];
                if (c == '=' || c == ':') && !preceding {
                    value_start = key_len + 1;
                    has_sep = true;
                    break;
                } else if (c == ' ' || c == '\t' || c == '\u{0C}') && !preceding {
                    value_start = key_len + 1;
                    break;
                }
                preceding = if c == '\\' { !preceding } else { false };
                key_len += 1;
            }
            while value_start < limit {
                let c = line[value_start];
                if c != ' ' && c != '\t' && c != '\u{0C}' {
                    if !has_sep && (c == '=' || c == ':') {
                        has_sep = true;
                    } else {
                        break;
                    }
                }
                value_start += 1;
            }
            let key = load_convert(&line[..key_len])?;
            let value = load_convert(&line[value_start..limit])?;
            p.set(&key, &value);
        }
        Ok(p)
    }

    /// `Properties.store(Writer, comment)`: the comment, the date, each entry in key order; lines end `eol`.
    pub fn store(&self, comment: &str, date: &str, eol: &str) -> String {
        let mut out = String::new();
        out.push('#');
        out.push_str(&comment_text(comment, eol));
        out.push_str(eol);
        out.push('#');
        out.push_str(date);
        out.push_str(eol);
        let mut entries = self.0.clone();
        entries.sort_by(|a, b| crate::jstr::compare_java(&a.0, &b.0));
        for (k, v) in entries {
            out.push_str(&save_convert(&k, true));
            out.push('=');
            out.push_str(&save_convert(&v, false));
            out.push_str(eol);
        }
        out
    }
}

fn comment_text(comment: &str, eol: &str) -> String {
    let c: Vec<char> = comment.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if (ch as u32) > 0xFF {
            for u in ch.encode_utf16(&mut [0u16; 2]).iter() {
                out.push_str(&format!("\\u{:04X}", u));
            }
        } else if ch == '\n' || ch == '\r' {
            out.push_str(eol);
            if ch == '\r' && i != c.len() - 1 && c[i + 1] == '\n' {
                i += 1;
            }
            if i == c.len() - 1 || (c[i + 1] != '#' && c[i + 1] != '!') {
                out.push('#');
            }
        } else {
            out.push(ch);
        }
        i += 1;
    }
    out
}

fn save_convert(s: &str, escape_space: bool) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for (x, c) in s.chars().enumerate() {
        if (c as u32) > 61 && (c as u32) < 127 {
            if c == '\\' {
                out.push_str("\\\\");
            } else {
                out.push(c);
            }
            continue;
        }
        match c {
            ' ' => {
                if x == 0 || escape_space {
                    out.push('\\');
                }
                out.push(' ');
            }
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{0C}' => out.push_str("\\f"),
            '=' | ':' | '#' | '!' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn load_convert(s: &[char]) -> Result<String, String> {
    let mut out: Vec<u16> = Vec::with_capacity(s.len());
    let mut off = 0;
    let push = |out: &mut Vec<u16>, c: char| {
        let mut b = [0u16; 2];
        out.extend_from_slice(c.encode_utf16(&mut b));
    };
    while off < s.len() {
        let mut c = s[off];
        off += 1;
        if c == '\\' {
            c = s[off];
            off += 1;
            if c == 'u' {
                if off + 4 > s.len() {
                    return Err("Malformed \\uxxxx encoding.".into());
                }
                let mut value: u32 = 0;
                for _ in 0..4 {
                    let h = s[off];
                    off += 1;
                    value = (value << 4)
                        + match h.to_digit(16) {
                            Some(d) if h.is_ascii() => d,
                            _ => return Err("Malformed \\uxxxx encoding.".into()),
                        };
                }
                out.push(value as u16);
            } else {
                c = match c {
                    't' => '\t',
                    'r' => '\r',
                    'n' => '\n',
                    'f' => '\u{0C}',
                    other => other,
                };
                push(&mut out, c);
            }
        } else {
            push(&mut out, c);
        }
    }
    Ok(String::from_utf16_lossy(&out))
}

struct LineReader<'a> {
    s: &'a [char],
    off: usize,
}

impl LineReader<'_> {
    fn read_line(&mut self) -> Option<Vec<char>> {
        let mut line: Vec<char> = Vec::new();
        let mut skip_white = true;
        let mut appended_line_begin = false;
        let mut preceding = false;
        loop {
            if self.off >= self.s.len() {
                if line.is_empty() {
                    return None;
                }
                if preceding {
                    line.pop();
                }
                return Some(line);
            }
            let mut c = self.s[self.off];
            self.off += 1;
            if skip_white {
                if c == ' ' || c == '\t' || c == '\u{0C}' {
                    continue;
                }
                if !appended_line_begin && (c == '\r' || c == '\n') {
                    continue;
                }
                skip_white = false;
                appended_line_begin = false;
            }
            if line.is_empty() && (c == '#' || c == '!') {
                loop {
                    if self.off >= self.s.len() {
                        return None;
                    }
                    c = self.s[self.off];
                    self.off += 1;
                    if c == '\r' || c == '\n' {
                        break;
                    }
                }
                skip_white = true;
                continue;
            }
            if c != '\n' && c != '\r' {
                line.push(c);
                preceding = if c == '\\' { !preceding } else { false };
            } else {
                if line.is_empty() {
                    skip_white = true;
                    continue;
                }
                if self.off >= self.s.len() {
                    if preceding {
                        line.pop();
                    }
                    return Some(line);
                }
                if preceding {
                    line.pop();
                    skip_white = true;
                    appended_line_begin = true;
                    preceding = false;
                    if c == '\r' && self.s[self.off] == '\n' {
                        self.off += 1;
                    }
                } else {
                    return Some(line);
                }
            }
        }
    }
}

/// `new Date().toString()`: `EEE MMM dd HH:mm:ss zzz yyyy` in the local time zone.
pub fn java_date_now() -> String {
    let now =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (local, zone) = crate::platform::local_time(now);
    format_date(local, &zone)
}

fn format_date(t: i64, zone: &str) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    let (y, m, d) = civil(days);
    format!(
        "{} {} {:02} {:02}:{:02}:{:02} {} {}",
        DAYS[days.rem_euclid(7) as usize],
        MONTHS[(m - 1) as usize],
        d,
        secs / 3600,
        secs % 3600 / 60,
        secs % 60,
        zone,
        y
    )
}

/// Days since 1970-01-01 as a proleptic Gregorian date.
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_date_reads_as_javas() {
        assert_eq!(super::format_date(1_796_644_800, "UTC"), "Mon Dec 07 12:00:00 UTC 2026");
    }
}
