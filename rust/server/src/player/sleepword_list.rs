//! An operator's sleep word list (`sleepword_words`, `fastrsc.server.player.SleepwordList`): UTF-8 text, one word a
//! line, each of 3 to 12 letters a to z, either case; no blank line and no word twice; at least one word and at most
//! 100,000. Words are kept in lower case, in the file's order. The letters bound what a word becomes: the answer is
//! compared ignoring case (SleepHandler.java:64), and a word names its prerendered and cached files, whose loader
//! reads the word up to the next underscore (CaptchaGenerator.java:101-118).

use fastrsc_java::string;
use fastrsc_world::config::ConfigException;
use std::collections::HashMap;

pub const MIN: usize = 3;
pub const MAX: usize = 12;
pub const MOST: usize = 100_000;

/// The list in `file`; a [`ConfigException`] naming the file, and the line, that is not a word list.
#[cfg(feature = "host")]
pub fn read_file(file: &std::path::Path) -> Result<Vec<String>, ConfigException> {
    let name = file.display().to_string();
    let bytes = std::fs::read(file)
        .map_err(|e| ConfigException::new(format!("sleepword_words {name}: not a file that can be read ({e})")))?;
    read(&name, &bytes)
}

/// The list `bytes` hold, the file named `file`'s.
pub fn read(file: &str, bytes: &[u8]) -> Result<Vec<String>, ConfigException> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Err(ConfigException::new(format!("sleepword_words {file}: not UTF-8 text")));
    };
    // `text.split("\r?\n", -1)`, less a last line that is empty.
    let mut lines: Vec<&str> = text.split('\n').collect();
    let last = lines.len() - 1;
    for line in &mut lines[..last] {
        *line = line.strip_suffix('\r').unwrap_or(line);
    }
    if lines[last].is_empty() {
        lines.pop();
    }
    let mut words: Vec<String> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (i, line) in lines.into_iter().enumerate() {
        let number = i + 1;
        if !(MIN..=MAX).contains(&line.len()) || !line.bytes().all(|b| b.is_ascii_alphabetic()) {
            let what = if string::is_blank(line) { "blank".to_string() } else { format!("\"{}\"", shown(line)) };
            return Err(ConfigException::new(format!(
                "sleepword_words {file}: line {number} is {what}, not a word of {MIN} to {MAX} letters a to z"
            )));
        }
        let word = line.to_ascii_lowercase();
        if let Some(before) = seen.get(&word) {
            return Err(ConfigException::new(format!(
                "sleepword_words {file}: line {number} repeats \"{word}\" of line {before}"
            )));
        }
        seen.insert(word.clone(), number);
        words.push(word);
        if words.len() > MOST {
            return Err(ConfigException::new(format!("sleepword_words {file}: more than {MOST} words")));
        }
    }
    if words.is_empty() {
        return Err(ConfigException::new(format!("sleepword_words {file}: no words")));
    }
    Ok(words)
}

/// A line for a message: its first 40 UTF-16 units, a control character as its hex.
fn shown(line: &str) -> String {
    let units: Vec<u16> = line.encode_utf16().collect();
    let cut =
        if units.len() > 40 { format!("{}...", String::from_utf16_lossy(&units[..40])) } else { line.to_string() };
    let mut b = String::new();
    for c in cut.chars() {
        if (c as u32) < 0x20 || c as u32 == 0x7f {
            b.push_str(&format!("\\x{:02x}", c as u32));
        } else {
            b.push(c);
        }
    }
    b
}
