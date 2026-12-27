//! The sleep word a hosted bot answers its sleep screen with, as the bot (hbj's `HashDictResolver`) answers it: the
//! word whose image has the screen's image's 32-bit FNV-1 hash in a dictionary of the world's prerendered images, or
//! "unknown" for one not in it. A prerendered image the world marks as having no word takes any answer, and so does a
//! generated one unless the world checks them (`sleepword_check_generated`), so the dictionary's misses are answered
//! as a client that cannot read them would be. Nothing is read from the image but its hash.

use std::collections::HashMap;

/// The answer to an image the dictionary has no word for.
pub const UNKNOWN: &str = "unknown";

/// A dictionary of sleep words by their images' hashes.
#[derive(Clone, Debug, Default)]
pub struct SleepWords {
    words: HashMap<u32, String>,
}

/// The 32-bit FNV-1 hash of `b`: multiply, then XOR each byte in.
pub fn fnv1_32(b: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &x in b {
        h = h.wrapping_mul(16_777_619);
        h ^= x as u32;
    }
    h
}

impl SleepWords {
    /// A dictionary as the bot keeps one: a JSON object of `"hash": "word"` (the bot's `sleep/words.json`), or
    /// `hash=word` lines (`SleepwordBake hashes`), each hash an unsigned or a signed 32-bit decimal.
    pub fn parse(text: &str) -> Result<SleepWords, String> {
        let hash = |k: &str| -> Result<u32, String> {
            let k = k.trim();
            k.parse::<u32>().or_else(|_| k.parse::<i32>().map(|v| v as u32)).map_err(|_| format!("a hash, not {k:?}"))
        };
        let mut words = HashMap::new();
        if text.trim_start().starts_with('{') {
            let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
            let o = v.as_object().ok_or("a JSON object of hashes")?;
            for (k, w) in o {
                words.insert(hash(k)?, w.as_str().ok_or("each word a string")?.to_owned());
            }
        } else {
            for line in
                text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
            {
                let (k, w) = line.split_once(['=', ':']).ok_or_else(|| format!("hash=word, not {line:?}"))?;
                words.insert(hash(k)?, w.trim().to_owned());
            }
        }
        Ok(SleepWords { words })
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The word of `image`, or `UNKNOWN`.
    pub fn answer(&self, image: &[u8]) -> &str {
        self.words.get(&fnv1_32(image)).map_or(UNKNOWN, String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_the_bots_and_a_word_is_found_by_it() {
        // HashDictResolver.fnv1_32 of nothing, and of "a": its start, then one multiply and XOR.
        assert_eq!(fnv1_32(&[]), 0x811c_9dc5);
        assert_eq!(fnv1_32(b"a"), 0x811c_9dc5u32.wrapping_mul(16_777_619) ^ 0x61);
        let image = [9u8, 8, 7];
        let h = fnv1_32(&image);
        let json = SleepWords::parse(&format!("{{\n  \"{h}\": \"bench\",\n  \"1\": \"other\"\n}}")).expect("json");
        assert_eq!(json.answer(&image), "bench");
        assert_eq!(json.answer(&[1]), UNKNOWN);
        let props = SleepWords::parse(&format!("# words\n{}=bench\n", h as i32)).expect("properties");
        assert_eq!((props.len(), props.answer(&image)), (1, "bench"));
        assert!(SleepWords::parse("{\"x\": \"y\"}").is_err());
    }
}
