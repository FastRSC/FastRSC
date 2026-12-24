//! The message bundles of `conf/server/languages` (util/languages/I18NService.java): read as
//! `java.util.PropertyResourceBundle` reads a properties file and chained as `ResourceBundle.getBundle` chains a
//! locale's candidates.

use std::collections::HashMap;
use std::path::Path;

use crate::error::WorldError;

/// The variants I18NService asks for of each base name (I18NService.java:39-64), the bare `en_UK` first.
const AUTHENTIC: [&str; 5] = ["", "male", "female", "female_no_misgender", "gender_neutral"];
const CUSTOM: [&str; 4] = ["", "male", "female", "gender_neutral"];

/// A player's language as `I18NService.resolveBundle` tells them apart (I18NService.java:117-146).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Male,
    Female,
    FemaleFixed,
    GenderNeutral,
    /// The `_proper` locales, which take the default arm.
    Other,
}

/// One `ResourceBundle` with its parents: the files of the locale's candidates that exist, the most specific first.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bundle {
    chain: Vec<HashMap<String, String>>,
}

impl Bundle {
    /// `ResourceBundle.getString`: `None` where Java throws `MissingResourceException`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.chain.iter().find_map(|file| file.get(key)).map(String::as_str)
    }
}

/// I18NService's nine bundles.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Languages {
    authentic: [Bundle; 5],
    custom: [Bundle; 4],
}

impl Languages {
    /// `new I18NService(dataRoot)` (I18NService.java:39-64) over `config_dir/languages`.
    ///
    /// `ResourceBundle.getBundle` tries the JVM's default locale too when none of the asked locale's files exist;
    /// here a base name with no file for `en_UK` or its parents is refused as one with no file at all.
    pub fn load(config_dir: &Path) -> Result<Languages, WorldError> {
        let dir = config_dir.join("languages");
        let mut authentic: [Bundle; 5] = Default::default();
        for (bundle, variant) in authentic.iter_mut().zip(AUTHENTIC) {
            *bundle = bundle_of(&dir, "AuthenticMessages", variant)?;
        }
        let mut custom: [Bundle; 4] = Default::default();
        for (bundle, variant) in custom.iter_mut().zip(CUSTOM) {
            *bundle = bundle_of(&dir, "CustomMessages", variant)?;
        }
        Ok(Languages { authentic, custom })
    }

    /// `I18NService.getMez` (I18NService.java:89-103): the language's custom bundle, then its authentic one, then
    /// the base; `language` is `None` for a null player.
    pub fn mez(&self, key: &str, language: Option<Language>) -> String {
        if let Some(language) = language {
            let custom = match language {
                Language::Male => 1,
                Language::Female | Language::FemaleFixed => 2,
                Language::GenderNeutral | Language::Other => 3,
            };
            if let Some(text) = self.custom[custom].get(key) {
                return text.to_string();
            }
            let authentic = match language {
                Language::Male => 1,
                Language::Female => 2,
                Language::FemaleFixed => 3,
                Language::GenderNeutral | Language::Other => 4,
            };
            if let Some(text) = self.authentic[authentic].get(key) {
                return text.to_string();
            }
        }
        self.mez_from_base(key)
    }

    /// `I18NService.getMezFromBase` (I18NService.java:105-115).
    pub fn mez_from_base(&self, key: &str) -> String {
        match self.authentic[0].get(key).or_else(|| self.custom[0].get(key)) {
            Some(text) => text.to_string(),
            None => format!("0;Cabbage: {key}"),
        }
    }
}

/// `ResourceBundle.getBundle(base, Locale.of("en", "UK", variant), loader)`: the candidates are the locale with its
/// variant cut back one `_` part at a time, then `en_UK`, `en` and the root (`ResourceBundle.Control
/// .getCandidateLocales`); the first that has a file is the bundle and the rest that have one are its parents.
fn bundle_of(dir: &Path, base: &str, variant: &str) -> Result<Bundle, WorldError> {
    let mut names = Vec::new();
    let mut cut = variant;
    while !cut.is_empty() {
        names.push(format!("{base}_en_UK_{cut}"));
        cut = cut.rfind('_').map_or("", |at| &cut[..at]);
    }
    names.push(format!("{base}_en_UK"));
    names.push(format!("{base}_en"));
    names.push(base.to_string());
    let mut chain = Vec::new();
    for name in names {
        if let Ok(bytes) = std::fs::read(dir.join(format!("{name}.properties"))) {
            chain.push(properties(&bytes)?);
        }
    }
    if chain.is_empty() {
        let locale = if variant.is_empty() { "en_UK".to_string() } else { format!("en_UK_{variant}") };
        return Err(WorldError::new(
            "java.util.MissingResourceException",
            format!("Can't find bundle for base name {base}, locale {locale}"),
        ));
    }
    Ok(Bundle { chain })
}

/// `new PropertyResourceBundle(stream)`: UTF-8, or ISO-8859-1 for a file that is no UTF-8, then `Properties.load`.
fn properties(bytes: &[u8]) -> Result<HashMap<String, String>, WorldError> {
    let text: Vec<char> = match std::str::from_utf8(bytes) {
        Ok(text) => text.chars().collect(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    };
    let mut map = HashMap::new();
    for line in logical_lines(&text) {
        let (key, value) = split(&line)?;
        map.insert(key, value);
    }
    Ok(map)
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\t' || c == '\u{c}'
}

/// `Properties.LineReader.readLine`: the natural lines with blank and comment lines dropped, a line ending in an odd
/// run of backslashes joined to the next with that line's leading white space dropped. The escapes stay in.
fn logical_lines(text: &[char]) -> Vec<Vec<char>> {
    let mut lines = Vec::new();
    let mut line: Vec<char> = Vec::new();
    // Leading white space is being skipped: at a line's start and after a continuation.
    let mut skipping = true;
    // The logical line has had no character yet, so a `#` or `!` makes it a comment.
    let mut fresh = true;
    let mut comment = false;
    let mut backslash = false;
    let mut i = 0;
    while i <= text.len() {
        let c = text.get(i).copied();
        i += 1;
        let end = matches!(c, None | Some('\n') | Some('\r'));
        if !end {
            let c = c.expect("a character before the end");
            if comment {
                continue;
            }
            if skipping {
                if is_space(c) {
                    continue;
                }
                skipping = false;
                if fresh && (c == '#' || c == '!') {
                    comment = true;
                    continue;
                }
            }
            fresh = false;
            line.push(c);
            backslash = c == '\\' && !backslash;
            continue;
        }
        if c == Some('\r') && text.get(i) == Some(&'\n') {
            i += 1;
        }
        if comment {
            comment = false;
            skipping = true;
            fresh = true;
            continue;
        }
        if backslash && c.is_some() {
            line.pop();
            backslash = false;
            skipping = true;
            continue;
        }
        if backslash {
            line.pop();
            backslash = false;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        skipping = true;
        fresh = true;
    }
    lines
}

/// `Properties.load0`: the key ends at the first unescaped `=`, `:` or white space; white space and one `=` or `:`
/// after it are dropped; the rest is the value.
fn split(line: &[char]) -> Result<(String, String), WorldError> {
    let mut key_end = line.len();
    let mut value_start = line.len();
    let mut separated = false;
    let mut backslash = false;
    let mut at = 0;
    while at < line.len() {
        let c = line[at];
        if (c == '=' || c == ':') && !backslash {
            key_end = at;
            value_start = at + 1;
            separated = true;
            break;
        }
        if is_space(c) && !backslash {
            key_end = at;
            value_start = at + 1;
            break;
        }
        backslash = c == '\\' && !backslash;
        at += 1;
    }
    while value_start < line.len() {
        let c = line[value_start];
        if !is_space(c) {
            if !separated && (c == '=' || c == ':') {
                separated = true;
            } else {
                break;
            }
        }
        value_start += 1;
    }
    Ok((unescape(&line[..key_end])?, unescape(&line[value_start..])?))
}

/// `Properties.loadConvert`: `\uXXXX`, `\t`, `\r`, `\n`, `\f`, and any other escaped character as itself.
fn unescape(chars: &[char]) -> Result<String, WorldError> {
    let mut units: Vec<u16> = Vec::with_capacity(chars.len());
    let mut buf = [0u16; 2];
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        at += 1;
        if c != '\\' || at >= chars.len() {
            units.extend_from_slice(c.encode_utf16(&mut buf));
            continue;
        }
        let escaped = chars[at];
        at += 1;
        match escaped {
            'u' => {
                let mut value: u32 = 0;
                for _ in 0..4 {
                    let digit = chars.get(at).and_then(|d| if d.is_ascii() { d.to_digit(16) } else { None });
                    let Some(digit) = digit else {
                        return Err(WorldError::illegal_argument("Malformed \\uxxxx encoding."));
                    };
                    value = (value << 4) + digit;
                    at += 1;
                }
                units.push(value as u16);
            }
            't' => units.push(u16::from(b'\t')),
            'r' => units.push(u16::from(b'\r')),
            'n' => units.push(u16::from(b'\n')),
            'f' => units.push(0xc),
            other => units.extend_from_slice(other.encode_utf16(&mut buf)),
        }
    }
    Ok(String::from_utf16_lossy(&units))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Vec<(String, String)> {
        let mut pairs: Vec<_> = properties(text.as_bytes()).expect("properties").into_iter().collect();
        pairs.sort();
        pairs
    }

    fn pair(k: &str, v: &str) -> (String, String) {
        (k.to_string(), v.to_string())
    }

    #[test]
    fn a_properties_file_reads_as_java_reads_it() {
        let text = "# a comment\n! another\n\na=0;One\n  b : two words \nc\\=d = e\\u0041\\t\nlong = first \\\n    second\nlone\nk=v\\\\\nnext=1\r\ndup=1\ndup=2\n";
        assert_eq!(
            parsed(text),
            vec![
                pair("a", "0;One"),
                pair("b", "two words "),
                pair("c=d", "eA\t"),
                pair("dup", "2"),
                pair("k", "v\\"),
                pair("lone", ""),
                pair("long", "first second"),
                pair("next", "1"),
            ]
        );
    }

    #[test]
    fn a_variant_is_cut_back_one_part_at_a_time() {
        let dir = std::env::temp_dir().join(format!("fastrsc-languages-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("M_en_UK.properties"), "a=base\nb=base\n").expect("write");
        std::fs::write(dir.join("M_en_UK_female.properties"), "b=female\nc=female\n").expect("write");
        std::fs::write(dir.join("M_en_UK_female_no_misgender.properties"), "c=fixed\n").expect("write");
        let bundle = bundle_of(&dir, "M", "female_no_misgender").expect("bundle");
        assert_eq!((bundle.get("a"), bundle.get("b"), bundle.get("c")), (Some("base"), Some("female"), Some("fixed")));
        assert_eq!(bundle.get("d"), None);
        let missing = bundle_of(&dir, "N", "male").expect_err("no file");
        assert_eq!(missing.message.as_deref(), Some("Can't find bundle for base name N, locale en_UK_male"));
        std::fs::remove_dir_all(&dir).expect("remove");
    }
}
