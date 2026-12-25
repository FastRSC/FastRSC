//! `ServerProperties`: the key-value pairs of a server `.conf` file, parsed as the server's `YMLReader` parses them:
//! a line whose `#` comes before its `:` is commented out, a trailing comment is dropped, a value may hold one `:`
//! (`host:port`), section headers are ignored, and the first occurrence of a key wins.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use fastrsc_java::{decimal, number, string as jstr};

pub struct ServerProperties {
    settings: HashMap<String, String>,
}

impl ServerProperties {
    pub fn load(file: &Path) -> io::Result<ServerProperties> {
        let text = std::fs::read_to_string(file)?;
        Ok(ServerProperties::parse(jstr::lines(&text)))
    }

    pub fn parse<S: AsRef<str>>(lines: impl IntoIterator<Item = S>) -> ServerProperties {
        let mut settings = HashMap::new();
        for line in lines {
            let mut line = line.as_ref();
            if line.contains('#') {
                let pieces = jstr::split(line, '#');
                if pieces.len() < 2 {
                    continue;
                }
                if index_of(line, '#') < index_of(line, ':') {
                    continue;
                }
                if let Some(piece) = pieces.iter().find(|p| p.contains(':')) {
                    line = piece;
                }
            }
            let elems: Vec<&str> = jstr::split(line, ':').into_iter().map(jstr::trim).collect();
            if elems.len() == 2 {
                settings.entry(elems[0].to_string()).or_insert_with(|| elems[1].to_string());
            } else if elems.len() == 3 {
                settings.entry(elems[0].to_string()).or_insert_with(|| format!("{}:{}", elems[1], elems[2]));
            }
        }
        ServerProperties { settings }
    }

    pub fn string(&self, key: &str) -> Option<&str> {
        self.settings.get(key).map(String::as_str)
    }

    /// None when the key is absent or its value is not a boolean.
    pub fn bool_of(&self, key: &str) -> Option<bool> {
        let v = self.settings.get(key)?;
        if jstr::equals_ignore_case(v, "true") {
            Some(true)
        } else if jstr::equals_ignore_case(v, "false") {
            Some(false)
        } else {
            None
        }
    }

    /// `fallback` when the key is absent or its value is not a boolean.
    pub fn bool(&self, key: &str, fallback: bool) -> bool {
        self.bool_of(key).unwrap_or(fallback)
    }

    /// None when the key is absent or its value is not an integer.
    pub fn integer_of(&self, key: &str) -> Option<i32> {
        number::parse_int(self.settings.get(key)?, 10).ok()
    }

    pub fn integer(&self, key: &str, fallback: i32) -> i32 {
        self.integer_of(key).unwrap_or(fallback)
    }

    /// `fallback` when the key is absent or its value is not a number.
    pub fn decimal(&self, key: &str, fallback: f64) -> f64 {
        match self.settings.get(key) {
            None => fallback,
            Some(v) => decimal::parse_double(v).unwrap_or(fallback),
        }
    }
}

/// `String.indexOf(char)`, -1 for none, in UTF-16 units.
fn index_of(s: &str, c: char) -> i32 {
    match s.find(c) {
        None => -1,
        Some(at) => s[..at].encode_utf16().count() as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::ServerProperties;

    #[test]
    fn parses_as_the_server_reads_a_conf() {
        let p = ServerProperties::parse([
            "# a comment: with a colon",
            "member_world: false # trailing",
            "member_world: true",
            "host: 127.0.0.1:43594",
            "[section]",
            "x : 3",
            "y#: 4",
        ]);
        assert_eq!(p.string("member_world"), Some("false"));
        assert_eq!(p.string("host"), Some("127.0.0.1:43594"));
        assert_eq!(p.integer("x", 0), 3);
        assert_eq!(p.string("y"), None);
        assert!(!p.bool("member_world", true));
    }
}
