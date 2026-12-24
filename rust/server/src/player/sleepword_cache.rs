//! Generated sleep word pictures kept on disk (`sleepword_cache`, `fastrsc.server.player.SleepwordCache`) and sent
//! again, so a word is painted at most `variants` times. A deliberate deviation (design §2, D-sleepword-cache).
//!
//! Which picture of a word is sent is drawn on the player's stream for every word, kept or not, so the draws a sleep
//! takes never depend on the disk. This server paints no picture and keeps none: it sends a word whose every
//! variant is on disk, as the Java does from then on, and a world whose words are not all there does not boot
//! ([`super::captcha::sleep_words`]).

use super::captcha::{Painter, Reader};
use super::sleep_image;
use super::sleep_words::Ready;
use super::sleepword_strategy::Drawn;
use crate::fault::Fault;
use crate::protocol::outbox::Pending;
use crate::rng::{StreamId, Streams};
use std::collections::HashMap;

pub struct SleepwordCache {
    variants: i32,
    /// The directory and what reads its pictures; none for a cache with no pictures.
    disk: Option<(std::path::PathBuf, Box<dyn Reader>)>,
    /// Per strategy and word, the variants on disk.
    slots: HashMap<String, HashMap<String, Slots>>,
}

impl SleepwordCache {
    /// A cache with no directory: every word's variant is drawn and none is sent.
    pub fn new(variants: i32) -> SleepwordCache {
        SleepwordCache { variants, disk: None, slots: HashMap::new() }
    }

    /// The cache in `dir` as it stands, with the line the Java's opening logs: each strategy's directory of
    /// `sleep_<word>_<k>.png`, k below `variants`. Nothing is made, deleted or written.
    #[cfg(feature = "host")]
    pub fn open(
        dir: &std::path::Path,
        variants: i32,
        max_files: i32,
        reader: Box<dyn Reader>,
    ) -> Result<(SleepwordCache, String), fastrsc_world::config::ConfigException> {
        let refused = |e: std::io::Error| {
            fastrsc_world::config::ConfigException::new(format!(
                "sleepword_cache {}: cannot be read ({e})",
                dir.display()
            ))
        };
        let mut slots: HashMap<String, HashMap<String, Slots>> = HashMap::new();
        let (mut all, mut kept) = (0, 0);
        for strategy in std::fs::read_dir(dir).map_err(refused)? {
            let strategy = strategy.map_err(refused)?;
            let name = strategy.file_name().to_string_lossy().into_owned();
            if !strategy.file_type().map_err(refused)?.is_dir() || name == ".partial" {
                continue;
            }
            for picture in std::fs::read_dir(strategy.path()).map_err(refused)? {
                let picture = picture.map_err(refused)?;
                all += 1;
                let file = picture.file_name().to_string_lossy().into_owned();
                if let Some((word, k)) = named(&file)
                    && picture.file_type().map_err(refused)?.is_file()
                    && k < variants
                {
                    slots.entry(name.clone()).or_default().entry(word.to_string()).or_default().written(k as u32);
                    kept += 1;
                }
            }
        }
        let found = format!(
            "sleepword cache {}: {kept} pictures of {all} files, up to {variants} a word and {max_files} files",
            dir.display()
        );
        Ok((SleepwordCache { variants, disk: Some((dir.to_path_buf(), reader)), slots }, found))
    }

    /// Whether every variant of the strategy's picture of `word` is on disk, so that it is sent and never painted.
    pub fn full(&self, strategy: &str, word: &str) -> bool {
        kept_word(word)
            && self.slots.get(strategy).and_then(|s| s.get(word)).is_some_and(|s| s.full(self.variants as u32))
    }

    /// A generated word's bytes for the client: the variant drawn on `rng`, the custom client the file and an
    /// authentic client its run-length image. The variant's draw is made here, on the game thread, whether or not
    /// it is used.
    #[allow(clippy::too_many_arguments)]
    pub fn serve(
        &self,
        strategy: &str,
        word: &str,
        _picture: &Drawn,
        streams: &mut Streams,
        rng: StreamId,
        custom: bool,
        _painter: &dyn Painter,
    ) -> Result<Box<dyn Pending>, Fault> {
        let variant = streams.next_int_below(rng, self.variants)?;
        let Some((dir, reader)) = &self.disk else {
            return Err(Fault::not_built("SleepwordCache.serve: the pictures kept on disk are not built"));
        };
        if !self.full(strategy, word) {
            return Err(Fault::not_built(format!(
                "SleepwordCache.serve: painting the {strategy} picture of {word}, which is not on disk, is not built"
            )));
        }
        let file = dir.join(strategy).join(format!("sleep_{word}_{variant}.png"));
        let unread = || {
            Fault::not_built(format!(
                "SleepwordCache.serve: painting again {}, which does not read as a picture, is not built",
                file.display()
            ))
        };
        let png = read(&file).ok_or_else(unread)?;
        let picture = reader.read(&png)?.ok_or_else(unread)?;
        Ok(Box::new(Ready(if custom { png } else { sleep_image::run_length(&picture)? })))
    }
}

#[cfg(feature = "host")]
fn read(file: &std::path::Path) -> Option<Vec<u8>> {
    std::fs::read(file).ok()
}

#[cfg(not(feature = "host"))]
fn read(_file: &std::path::Path) -> Option<Vec<u8>> {
    None
}

/// A word the cache keeps: letters a to z alone, 64 at most.
fn kept_word(word: &str) -> bool {
    (1..=64).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_lowercase())
}

/// A kept picture's word and variant: `sleep_<letters a to z>_<one or two digits>.png`.
#[cfg(feature = "host")]
fn named(file: &str) -> Option<(&str, i32)> {
    let (word, k) = file.strip_prefix("sleep_")?.strip_suffix(".png")?.rsplit_once('_')?;
    let letters = !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase());
    let digits = (1..=2).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_digit());
    if letters && digits { Some((word, k.parse().ok()?)) } else { None }
}

/// One word's variants: those on disk and those claimed for a write, a bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slots {
    written: u64,
    claimed: u64,
}

impl Slots {
    pub fn full(&self, variants: u32) -> bool {
        self.written.count_ones() >= variants
    }

    /// A variant neither on disk nor being written, now claimed; none for none.
    pub fn claim(&mut self, variants: u32) -> Option<u32> {
        let free = !(self.written | self.claimed) & if variants == 64 { u64::MAX } else { (1 << variants) - 1 };
        if free == 0 {
            return None;
        }
        let k = free.trailing_zeros();
        self.claimed |= 1 << k;
        Some(k)
    }

    pub fn written(&mut self, k: u32) {
        self.written |= 1 << k;
        self.claimed &= !(1 << k);
    }

    pub fn release(&mut self, k: u32) {
        self.claimed &= !(1 << k);
    }
}
