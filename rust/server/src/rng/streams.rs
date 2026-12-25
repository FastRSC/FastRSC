//! One world's streams.

use super::stream::Stream;
use crate::fault::Fault;
use std::cmp::Ordering;
use std::collections::HashMap;

const GAMMA: u64 = 0x9e3779b97f4a7c15;

/// One stream drawn in a digest's span, with its counter at the digest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub purpose: &'static str,
    pub owner: i64,
    pub counter: i64,
}

impl Row {
    /// By purpose, then owner. `String.compareTo` orders by UTF-16 unit, which is the bytes' order for the ASCII
    /// names every purpose has.
    pub fn order(a: &Row, b: &Row) -> Ordering {
        a.purpose.cmp(b.purpose).then(a.owner.cmp(&b.owner))
    }
}

/// A stream the set keeps, under the key it was asked for with: good until the key is set again
/// ([`Streams::current`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamId {
    index: u32,
    generation: i32,
}

impl StreamId {
    /// The id as one number, for a holder that keeps no struct.
    pub fn bits(self) -> u64 {
        (u64::from(self.generation as u32) << 32) | u64::from(self.index)
    }

    /// The id [`StreamId::bits`] gave.
    pub fn from_bits(bits: u64) -> StreamId {
        StreamId { index: bits as u32, generation: (bits >> 32) as i32 }
    }
}

/// One world's streams: the 128-bit key `K` and every stream drawn under it (rng-streams §1). A stream is made on
/// its first lookup and kept while the key stands, so its counter never restarts; [`Streams::seed`] replaces the key
/// and every stream starts over. Game thread only.
#[derive(Debug)]
pub struct Streams {
    k0: u64,
    k1: u64,
    by_key: HashMap<(&'static str, i64), u32>,
    streams: Vec<Stream>,
    /// The streams drawn since the last take, each as it stood at its last draw.
    drawn_since_taken: Vec<Row>,
    epoch: i32,
    generation: i32,
    draws: i64,
    /// Whether draws are listed for the digest's RNG rows: only a world with the test capability digests.
    tracked: bool,
}

impl Streams {
    fn empty() -> Streams {
        Streams {
            k0: 0,
            k1: 0,
            by_key: HashMap::new(),
            streams: Vec::new(),
            drawn_since_taken: Vec::new(),
            epoch: 0,
            generation: 0,
            draws: 0,
            tracked: true,
        }
    }

    /// Streams keyed from a seed: SplitMix64's first two outputs from it (rng-streams §1).
    pub fn seeded(seed: i64) -> Streams {
        let mut s = Streams::empty();
        s.seed(seed);
        s
    }

    /// Streams under 16 bytes of the host's entropy, never sent to a client; a live host keeps them on its own disk
    /// beside the world's log, for an incident's draws to be worked out again. The little-endian reading of the
    /// bytes, as [`super::sip_hash`] reads a key.
    pub fn secret(key: [u8; 16]) -> Streams {
        let mut s = Streams::empty();
        s.restart(super::sip_hash::le64(&key, 0), super::sip_hash::le64(&key, 8));
        s
    }

    /// Keys the set from `seed`; every stream starts over at counter 0.
    pub fn seed(&mut self, seed: i64) {
        let seed = seed as u64;
        self.restart(mix64(seed.wrapping_add(GAMMA)), mix64(seed.wrapping_add(GAMMA.wrapping_mul(2))));
    }

    fn restart(&mut self, k0: u64, k1: u64) {
        self.k0 = k0;
        self.k1 = k1;
        self.by_key = HashMap::new();
        self.streams = Vec::new();
        self.drawn_since_taken.clear();
        self.draws = 0;
        self.generation += 1;
    }

    /// The stream (`purpose`, `owner`) under the current key.
    pub fn stream(&mut self, purpose: &'static str, owner: i64) -> StreamId {
        let index = match self.by_key.get(&(purpose, owner)) {
            Some(&i) => i,
            None => {
                let i = self.streams.len() as u32;
                self.streams.push(Stream::new(self.generation, purpose, owner, self.k0, self.k1));
                self.by_key.insert((purpose, owner), i);
                i
            }
        };
        StreamId { index, generation: self.generation }
    }

    /// A stream for a key drawn from once and never asked for again under this key, such as (`session-id`, accept
    /// ordinal): it is not kept, but its draws count and the digest of its span lists it (rng-streams §1).
    pub fn once(&self, purpose: &'static str, owner: i64) -> Stream {
        Stream::new(self.generation, purpose, owner, self.k0, self.k1)
    }

    /// The key's generation: one more each time the key is set, at boot or by [`Streams::seed`].
    pub fn generation(&self) -> i32 {
        self.generation
    }

    /// Whether `id` belongs to the set's current key.
    pub fn current(&self, id: StreamId) -> bool {
        id.generation == self.generation
    }

    /// Stops listing draws for the digest: a world without the test capability never takes [`Streams::drawn`].
    pub fn untracked(&mut self) {
        self.tracked = false;
        self.drawn_since_taken.clear();
    }

    pub(super) fn drawn_by(&mut self, s: &mut Stream) {
        if !self.tracked {
            return;
        }
        self.draws += 1;
        if s.epoch != self.epoch {
            s.epoch = self.epoch;
            s.listed = self.drawn_since_taken.len();
            self.drawn_since_taken.push(Row { purpose: s.purpose, owner: s.owner, counter: s.counter });
        } else {
            self.drawn_since_taken[s.listed].counter = s.counter;
        }
    }

    /// A kept stream, taken out while it draws: a draw tells the set, which the stream is in.
    fn with<T>(&mut self, id: StreamId, draw: impl FnOnce(&mut Stream, &mut Streams) -> T) -> T {
        assert!(self.current(id), "a stream of a key since replaced");
        let i = id.index as usize;
        let mut s = self.streams[i].clone();
        let out = draw(&mut s, self);
        self.streams[i] = s;
        out
    }

    /// [`Stream::next`] of a kept stream.
    pub fn next(&mut self, id: StreamId, bits: u32) -> i32 {
        self.with(id, |s, set| s.next(set, bits))
    }

    /// `nextInt()` of a kept stream.
    pub fn next_int(&mut self, id: StreamId) -> i32 {
        self.with(id, |s, set| s.next_int(set))
    }

    /// `nextInt(bound)` of a kept stream.
    pub fn next_int_below(&mut self, id: StreamId, bound: i32) -> Result<i32, Fault> {
        self.with(id, |s, set| s.next_int_below(set, bound))
    }

    /// `nextDouble()` of a kept stream.
    pub fn next_double(&mut self, id: StreamId) -> f64 {
        self.with(id, |s, set| s.next_double(set))
    }

    /// `nextBoolean()` of a kept stream.
    pub fn next_boolean(&mut self, id: StreamId) -> bool {
        self.with(id, |s, set| s.next_boolean(set))
    }

    /// A kept stream's draws so far.
    pub fn counter(&self, id: StreamId) -> i64 {
        self.streams[id.index as usize].counter
    }

    /// Draws from every stream since the key was last set, while tracked.
    pub fn draws(&self) -> i64 {
        self.draws
    }

    /// The streams drawn since the last take (or the last [`Streams::seed`]), as rows sorted by purpose then owner,
    /// each with its counter now; `take` starts the next span.
    pub fn drawn(&mut self, take: bool) -> Vec<Row> {
        let mut rows = self.drawn_since_taken.clone();
        if take {
            self.epoch += 1;
            self.drawn_since_taken.clear();
        }
        // Java's sort is stable, and two rows never compare equal: a key has one stream, but for one made by `once`
        // twice, which no site does.
        rows.sort_by(Row::order);
        rows
    }
}

pub(crate) fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}
