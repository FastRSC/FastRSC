//! `java.util.Properties`: `load(Reader)`'s line format, and `stringPropertyNames`' order.

use crate::map::HashMap;

/// A properties file's keys and values, as `Properties.load` reads them; a key given twice keeps its last value.
#[derive(Clone, Debug, Default)]
pub struct Properties {
    entries: Vec<(String, String)>,
}

impl Properties {
    pub fn new() -> Properties {
        Properties::default()
    }

    /// `load(Reader)` over `text`: natural lines joined at an odd count of trailing backslashes, `#` and `!` comment
    /// lines, the key ended by an unescaped `=`, `:` or white space, and `\t`, `\n`, `\r`, `\f` and `\uXXXX` escapes.
    pub fn load(text: &str) -> Result<Properties, String> {
        let mut p = Properties::new();
        let mut lines = text.split_inclusive(['\n', '\r']).peekable();
        let mut logical = String::new();
        let mut continuing = false;
        while let Some(raw) = lines.next() {
            let mut line = raw.trim_end_matches(['\n', '\r']);
            // "\r\n" ends one line, not two.
            if raw.ends_with('\r')
                && let Some(next) = lines.peek()
                && *next == "\n"
            {
                lines.next();
            }
            line = line.trim_start_matches([' ', '\t', '\u{c}']);
            if !continuing {
                if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
                    continue;
                }
                logical.clear();
            }
            let trailing = line.chars().rev().take_while(|&c| c == '\\').count();
            if trailing % 2 == 1 {
                logical.push_str(&line[..line.len() - 1]);
                continuing = true;
                continue;
            }
            logical.push_str(line);
            continuing = false;
            let (key, value) = split(&logical)?;
            p.put(key, value);
        }
        if continuing {
            let (key, value) = split(&logical)?;
            p.put(key, value);
        }
        Ok(p)
    }

    pub fn put(&mut self, key: String, value: String) {
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 = value,
            None => self.entries.push((key, value)),
        }
    }

    /// `remove(key)`.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        let at = self.entries.iter().position(|(k, _)| k == key)?;
        Some(self.entries.remove(at).1)
    }

    /// `getProperty(key)`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// `getProperty(key, otherwise)`.
    pub fn get_or<'a>(&'a self, key: &str, otherwise: &'a str) -> &'a str {
        self.get(key).unwrap_or(otherwise)
    }

    /// `stringPropertyNames()`, in its order: a `HashMap`'s keys.
    pub fn string_property_names(&self) -> Vec<String> {
        let mut h: HashMap<String, ()> = HashMap::new();
        for (k, _) in &self.entries {
            h.put(k.clone(), ());
        }
        h.keys().cloned().collect()
    }
}

/// A logical line's key and value, each unescaped.
fn split(line: &str) -> Result<(String, String), String> {
    let chars: Vec<char> = line.chars().collect();
    let mut at = 0;
    let mut escaped = false;
    while at < chars.len() {
        let c = chars[at];
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '=' || c == ':' || c == ' ' || c == '\t' || c == '\u{c}' {
            break;
        }
        at += 1;
    }
    let key_end = at;
    let mut value_start = at;
    let mut separator = false;
    while value_start < chars.len() {
        let c = chars[value_start];
        if c == ' ' || c == '\t' || c == '\u{c}' {
            value_start += 1;
        } else if !separator && (c == '=' || c == ':') {
            separator = true;
            value_start += 1;
        } else {
            break;
        }
    }
    Ok((unescape(&chars[..key_end])?, unescape(&chars[value_start..])?))
}

/// `loadConvert`.
fn unescape(chars: &[char]) -> Result<String, String> {
    let mut out = String::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(&e) = chars.get(i) else {
            break;
        };
        i += 1;
        match e {
            'u' => {
                if i + 4 > chars.len() {
                    return Err("Malformed \\uxxxx encoding.".to_string());
                }
                let mut v: u32 = 0;
                for &h in &chars[i..i + 4] {
                    v = (v << 4) | h.to_digit(16).ok_or_else(|| "Malformed \\uxxxx encoding.".to_string())?;
                }
                i += 4;
                out.push(char::from_u32(v).unwrap_or('\u{fffd}'));
            }
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'n' => out.push('\n'),
            'f' => out.push('\u{c}'),
            other => out.push(other),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::Properties;

    #[test]
    fn loads_as_java_does() {
        let p = Properties::load(
            "# c\n! c\n  a = 1\nb:2\nc 3\nd=x\\\n    y\ne\\ f = g\\u0041\\t\nempty\nk = 1\r\nk = 2\r\n",
        )
        .unwrap();
        assert_eq!(p.get("a"), Some("1"));
        assert_eq!(p.get("b"), Some("2"));
        assert_eq!(p.get("c"), Some("3"));
        assert_eq!(p.get("d"), Some("xy"));
        assert_eq!(p.get("e f"), Some("gA\t"));
        assert_eq!(p.get("empty"), Some(""));
        assert_eq!(p.get("k"), Some("2"));
    }
}
