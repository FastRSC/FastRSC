//! How a world makes the sleep words it generates (`fastrsc.server.player.SleepwordSettings`), which it does when
//! no prerendered word is loaded (CaptchaGenerator.java:49-88). Every key unset is upstream's: the custom client's
//! colourful picture of a word of `words.list`, an authentic client's fixed "asleep", no answer checked, nothing
//! kept.

use super::sleepword_strategy::{COLOURFUL, NAMES, NOISY, PLAIN};
use fastrsc_java::string;
use fastrsc_world::config::{ConfSettings, ConfigException};

pub const ASLEEP: &str = "asleep";
pub const MAX_VARIANTS: i32 = 64;
/// `sleepword_interval_ticks`' default: a client that waits for its word before it answers again never meets it.
pub const INTERVAL_TICKS: i32 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SleepwordSettings {
    /// `sleepword_strategy`: the custom client's strategy; none for `colourful`, upstream's and the default.
    pub custom_strategy: Option<String>,
    /// `sleepword_authentic_strategy`: an authentic client's, `plain` or `noisy`; none for `asleep`, upstream's
    /// fixed picture and the default.
    pub authentic_strategy: Option<String>,
    /// `sleepword_words`: the word list, relative to the data root or absolute
    /// ([`super::sleepword_list`]); none for upstream's `conf/server/words.list`.
    pub words: Option<String>,
    /// `sleepword_check_generated`: a generated word's answer is checked against it; upstream takes any answer
    /// (SleepHandler.java:46-50, :64). Off unless set.
    pub check_generated: bool,
    /// `sleepword_cache`: the directory generated pictures are kept in and taken again from, relative to the data
    /// root or absolute, never under its `conf/` ([`super::sleepword_cache`]); none, the default, for none.
    pub cache: Option<String>,
    /// `sleepword_cache_variants`: the pictures kept of each word, 1 to 64, 8 unless set.
    pub cache_variants: i32,
    /// `sleepword_cache_files`: the most files the cache holds, 1 or more, 100,000 unless set.
    pub cache_files: i32,
    /// `sleepword_interval_ticks`: the fewest ticks between two words a sleeping player is sent for "-null-" or a
    /// wrong answer, 2 unless set, 0 for none; and never a second such word waiting.
    /// A deliberate deviation (design §2, D-sleepword-rate), unset too.
    pub interval_ticks: i32,
}

impl SleepwordSettings {
    /// Every key unset: the default words and pictures, and [`INTERVAL_TICKS`].
    pub fn upstream() -> SleepwordSettings {
        SleepwordSettings {
            custom_strategy: None,
            authentic_strategy: None,
            words: None,
            check_generated: false,
            cache: None,
            cache_variants: 8,
            cache_files: 100_000,
            interval_ticks: INTERVAL_TICKS,
        }
    }

    /// A [`ConfigException`] for a strategy that is not one, or a bound out of range.
    pub fn read(raw: &ConfSettings) -> Result<SleepwordSettings, ConfigException> {
        let custom = string::to_lower_case(text(raw, "sleepword_strategy").unwrap_or(COLOURFUL));
        if !NAMES.contains(&custom.as_str()) {
            return Err(ConfigException::new(format!(
                "sleepword_strategy is one of {}, not {custom}",
                NAMES.join(", ")
            )));
        }
        let authentic = string::to_lower_case(text(raw, "sleepword_authentic_strategy").unwrap_or(ASLEEP));
        let authentics = [ASLEEP, PLAIN, NOISY];
        if !authentics.contains(&authentic.as_str()) {
            return Err(ConfigException::new(format!(
                "sleepword_authentic_strategy is one of {}, not {authentic}{}",
                authentics.join(", "),
                if authentic == COLOURFUL {
                    ": an authentic client is shown only a colourful picture's white letters"
                } else {
                    ""
                }
            )));
        }
        let upstream = SleepwordSettings::upstream();
        let variants = integer(raw, "sleepword_cache_variants", upstream.cache_variants)?;
        if !(1..=MAX_VARIANTS).contains(&variants) {
            return Err(ConfigException::new(format!(
                "sleepword_cache_variants is 1 to {MAX_VARIANTS}, not {variants}"
            )));
        }
        let files = integer(raw, "sleepword_cache_files", upstream.cache_files)?;
        if files < 1 {
            return Err(ConfigException::new(format!("sleepword_cache_files is 1 or more, not {files}")));
        }
        let interval = integer(raw, "sleepword_interval_ticks", INTERVAL_TICKS)?;
        if interval < 0 {
            return Err(ConfigException::new(format!("sleepword_interval_ticks is 0 or more, not {interval}")));
        }
        Ok(SleepwordSettings {
            custom_strategy: Some(custom).filter(|n| n != COLOURFUL),
            authentic_strategy: Some(authentic).filter(|n| n != ASLEEP),
            words: text(raw, "sleepword_words").map(str::to_string),
            check_generated: bool(raw, "sleepword_check_generated")?,
            cache: text(raw, "sleepword_cache").map(str::to_string),
            cache_variants: variants,
            cache_files: files,
            interval_ticks: interval,
        })
    }

    /// The word list's file: `sleepword_words`'s, else upstream's.
    #[cfg(feature = "host")]
    pub fn words_file(&self, data_root: &std::path::Path) -> std::path::PathBuf {
        match &self.words {
            Some(words) => data_root.join(words),
            None => data_root.join("conf").join("server").join("words.list"),
        }
    }

    /// The cache's directory; `cache` must be set.
    #[cfg(feature = "host")]
    pub fn cache_dir(&self, data_root: &std::path::Path) -> Option<std::path::PathBuf> {
        self.cache.as_ref().map(|cache| data_root.join(cache))
    }

    /// What a boot of a world on `data_root` would refuse, a [`ConfigException`] naming the key and why: an
    /// operator's word list that is not one; a cache on a world with the test capability, whose replays need the
    /// same bytes from the same inbound log whatever is on disk. This server writes nothing to a cache, so where
    /// one may be is not checked here.
    #[cfg(feature = "host")]
    pub fn check(&self, data_root: &std::path::Path, test_capability: bool) -> Result<(), ConfigException> {
        if self.words.is_some() {
            super::sleepword_list::read_file(&self.words_file(data_root))?;
        }
        if self.cache.is_some() && test_capability {
            return Err(ConfigException::new(
                "sleepword_cache needs a world without test_capability: what it sends depends on what is on disk",
            ));
        }
        Ok(())
    }
}

fn bool(raw: &ConfSettings, key: &str) -> Result<bool, ConfigException> {
    let v = string::to_lower_case(text(raw, key).unwrap_or("false"));
    if v != "true" && v != "false" {
        return Err(ConfigException::new(format!("{key} is true or false, not {v}")));
    }
    Ok(v == "true")
}

fn text<'a>(raw: &'a ConfSettings, key: &str) -> Option<&'a str> {
    raw.get(key).map(string::trim).filter(|v| !v.is_empty())
}

/// `Integer.parseInt` of the key's text.
fn integer(raw: &ConfSettings, key: &str, otherwise: i32) -> Result<i32, ConfigException> {
    match text(raw, key) {
        None => Ok(otherwise),
        Some(v) => v.parse().map_err(|_| ConfigException::new(format!("{key} is a number, not {v}"))),
    }
}
