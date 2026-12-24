//! The jag word lists the 115 parser decodes chat with and censors it by: `conf/server/wordsJag.txt` and
//! `badwordsJag.txt` under the data root, each line lower-cased and ROT13'd, none when the file is missing
//! (StringUtil.java:402-446).

use fastrsc_java::string as jstr;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JagWords {
    pub good: Vec<String>,
    pub bad: Vec<String>,
}

pub static NONE: JagWords = JagWords { good: Vec::new(), bad: Vec::new() };

impl JagWords {
    /// The lists of the two files' texts, as `Files.readAllLines` splits them; none for a file that is missing.
    pub fn of(words: Option<&str>, bad_words: Option<&str>) -> JagWords {
        JagWords { good: lines(words), bad: lines(bad_words) }
    }

    #[cfg(feature = "host")]
    pub fn load(data_root: &std::path::Path) -> JagWords {
        let dir = data_root.join("conf").join("server");
        // Files.readAllLines throws on bytes that are not UTF-8, an IOException like a missing file's.
        let read = |name: &str| std::fs::read(dir.join(name)).ok().and_then(|b| String::from_utf8(b).ok());
        JagWords::of(read("wordsJag.txt").as_deref(), read("badwordsJag.txt").as_deref())
    }
}

fn lines(text: Option<&str>) -> Vec<String> {
    match text {
        None => Vec::new(),
        Some(t) => jstr::lines(t).into_iter().map(|l| rot13(&jstr::to_lower_case(l))).collect(),
    }
}

/// `StringUtil.rot13` (StringUtil.java:448-459).
pub fn rot13(word: &str) -> String {
    word.chars()
        .map(|c| match c {
            'a'..='m' | 'A'..='M' => (c as u8 + 13) as char,
            'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char,
            _ => c,
        })
        .collect()
}
