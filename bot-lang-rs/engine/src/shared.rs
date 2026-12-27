//! Answers of the host's that no bot's own state changes, kept for a world's tick and shared by the bots one thread
//! runs on it (`runner::Shard`): a `bot.seenBy` question's sight walks, by its watchers and its tiles, and a walk on the
//! static map, by its two tiles (`bot.reachable`). A bot is charged what the answer took to work out either way, so
//! that what it is charged is its own question's, not whether another bot asked it first. Within a tick's caps; past
//! them an answer is worked out and not kept.

use std::collections::HashMap;

/// The most a tick keeps: answers, the words of their questions, and the tiles answered.
pub const MAX_KEPT: usize = 1 << 12;
pub const MAX_WORDS: usize = 1 << 16;
pub const MAX_TILES: usize = 1 << 18;

/// A tick's shared answers.
#[derive(Default)]
pub struct Shared {
    tick: Option<u32>,
    sight: HashMap<u64, Sight>,
    words: Vec<u64>,
    answers: Vec<bool>,
    reachable: HashMap<(u32, u32), (bool, u64)>,
    /// The question asked last, as `sight_key` wrote it.
    key: Vec<u64>,
    hash: u64,
    /// Answers found kept, and answers worked out.
    pub hits: u64,
    pub misses: u64,
    /// Keeps nothing: each answer worked out, as a bench compares.
    pub off: bool,
}

/// A `bot.seenBy` question's answers: where its question's words are, where its answers are, and the units the
/// sight walks took beside the range tests before them.
struct Sight {
    key: (u32, u32),
    answers: (u32, u32),
    units: u32,
}

impl Shared {
    /// The tick's answers: those of another tick dropped.
    pub fn at(&mut self, tick: u32) {
        if self.tick != Some(tick) {
            self.tick = Some(tick);
            self.sight.clear();
            self.words.clear();
            self.answers.clear();
            self.reachable.clear();
        }
    }

    fn full(&self, words: usize, tiles: usize) -> bool {
        self.sight.len() + self.reachable.len() >= MAX_KEPT
            || self.words.len() + words > MAX_WORDS
            || self.answers.len() + tiles > MAX_TILES
    }

    /// The question of `watchers` (each its tile and range, in the view's order) and `tiles`, written for `sight` and `keep_sight`.
    pub fn sight_key(&mut self, watchers: &[(i32, i32, f64)], tiles: &[Option<(i32, i32)>]) {
        self.key.clear();
        self.key.push(watchers.len() as u64);
        for &(x, y, range) in watchers {
            self.key.push((x as u32 as u64) << 32 | y as u32 as u64);
            self.key.push(range.to_bits());
        }
        for t in tiles {
            self.key.push(t.map_or(u64::MAX, |(x, y)| (x as u32 as u64) << 32 | y as u32 as u64));
        }
        let mut h = 0u64;
        for &w in &self.key {
            h = (h.rotate_left(5) ^ w).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
        self.hash = h;
    }

    /// The answers kept of the question `sight_key` wrote, and the units their walks took, where kept.
    pub fn sight(&mut self) -> Option<(&[bool], u32)> {
        if self.off {
            return None;
        }
        let s = self.sight.get(&self.hash)?;
        let key = &self.words[s.key.0 as usize..s.key.1 as usize];
        if key != self.key.as_slice() {
            self.misses += 1;
            return None;
        }
        self.hits += 1;
        Some((&self.answers[s.answers.0 as usize..s.answers.1 as usize], s.units))
    }

    /// The question `sight_key` wrote answered `answers`, its walks taking `units`: kept, within the tick's caps.
    pub fn keep_sight(&mut self, answers: &[bool], units: u32) {
        self.misses += 1;
        if self.off || self.full(self.key.len(), answers.len()) || self.sight.contains_key(&self.hash) {
            return;
        }
        let k0 = self.words.len() as u32;
        self.words.extend_from_slice(&self.key);
        let a0 = self.answers.len() as u32;
        self.answers.extend_from_slice(answers);
        let s = Sight { key: (k0, self.words.len() as u32), answers: (a0, self.answers.len() as u32), units };
        self.sight.insert(self.hash, s);
    }

    /// Whether a walk from tile `from` reaches tile `to`, and the work its search took, where kept.
    pub fn reachable(&mut self, from: u32, to: u32) -> Option<(bool, u64)> {
        let r = self.reachable.get(&(from, to)).copied().filter(|_| !self.off);
        if r.is_some() {
            self.hits += 1;
        }
        r
    }

    /// A walk from `from` to `to` found or not, its search taking `work`: kept, within the tick's caps.
    pub fn keep_reachable(&mut self, from: u32, to: u32, found: bool, work: u64) {
        self.misses += 1;
        if !self.off && !self.full(0, 0) {
            self.reachable.insert((from, to), (found, work));
        }
    }

    /// What it keeps, in bytes.
    pub fn bytes(&self) -> usize {
        self.words.capacity() * 8
            + self.answers.capacity()
            + self.key.capacity() * 8
            + self.sight.capacity() * (8 + std::mem::size_of::<Sight>())
            + self.reachable.capacity() * 16
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_KEPT, MAX_TILES, MAX_WORDS, Shared};

    /// Past its caps it keeps no more, however many questions are asked, each a different one; a tick later it keeps
    /// again.
    #[test]
    fn a_tick_keeps_within_its_caps_whatever_is_asked() {
        let mut s = Shared::default();
        s.at(1);
        let tiles: Vec<Option<(i32, i32)>> = (0..200).map(|i| Some((i, i))).collect();
        let answers = vec![true; 200];
        for i in 0..20_000 {
            let w = [(i, i, 4.0)];
            s.sight_key(&w, &tiles);
            assert!(s.sight().is_none());
            s.keep_sight(&answers, 7);
            s.keep_reachable(i as u32, 0, true, 1);
        }
        assert!(s.words.len() <= MAX_WORDS && s.answers.len() <= MAX_TILES);
        assert!(s.sight.len() + s.reachable.len() <= MAX_KEPT);
        assert!(s.bytes() < 4 << 20, "{} bytes", s.bytes());
        s.at(2);
        let w = [(-1, -1, 4.0)];
        s.sight_key(&w, &tiles);
        s.keep_sight(&answers, 7);
        assert_eq!(s.sight().map(|(a, u)| (a.len(), u)), Some((200, 7)));
    }
}
