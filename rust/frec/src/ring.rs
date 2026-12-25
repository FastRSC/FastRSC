//! A thread's buffers: rings of 64-bit words that one thread writes and others copy behind it. Every word is an atomic
//! stored and loaded relaxed, which costs a plain store on x86-64, and the head is published with release order, so a
//! reader never sees a torn word and never waits. A reader that falls a whole ring behind loses what was overwritten:
//! each block of [`BLOCK`] words keeps where its first event starts, so the reader resumes on an event's first word.

use std::sync::atomic::{AtomicU64, Ordering};

/// Words a block, the unit a reader resumes on after an overwrite.
pub const BLOCK: u64 = 1024;
/// An event's words at most: its header, its stamp and its fields.
pub const MAX_EVENT: usize = 256;

pub struct Ring {
    words: Box<[AtomicU64]>,
    /// For each block, the position of the first event that starts at or after the block's first word.
    starts: Box<[AtomicU64]>,
    /// Words written since the ring was made.
    head: AtomicU64,
}

/// What a reader copied: the words of whole events from `from` on, and the words lost before it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Copied {
    pub from: u64,
    pub words: Vec<u64>,
    pub lost: u64,
}

impl Ring {
    /// A ring of at least `words` words, a power of two of at least four blocks.
    pub fn new(words: usize) -> Ring {
        let n = words.max(4 * BLOCK as usize).next_power_of_two();
        Ring {
            words: (0..n).map(|_| AtomicU64::new(0)).collect(),
            starts: (0..n / BLOCK as usize).map(|_| AtomicU64::new(u64::MAX)).collect(),
            head: AtomicU64::new(0),
        }
    }

    pub fn capacity(&self) -> u64 {
        self.words.len() as u64
    }

    pub fn head(&self) -> u64 {
        self.head.load(Ordering::Acquire)
    }

    /// The ring's words, for the fatal-signal report, which writes them as they are.
    pub(crate) fn raw(&self) -> &[AtomicU64] {
        &self.words
    }

    /// The first event still whole in the ring, a block past the oldest word for a writer still at it; without
    /// allocating, for the fatal-signal report.
    pub(crate) fn oldest_event(&self) -> u64 {
        let h = self.head.load(Ordering::Acquire);
        let lo = h.saturating_sub(self.capacity());
        if lo == 0 {
            return 0;
        }
        let block = (lo + BLOCK).div_ceil(BLOCK);
        let start = self.starts[(block % self.starts.len() as u64) as usize].load(Ordering::Relaxed);
        if start == u64::MAX || start < block * BLOCK || start > h { h } else { start }
    }

    /// One event: its header, `stamp`, then `fields`. Only the ring's own thread writes.
    #[inline]
    pub fn push(&self, kind: u16, stamp: u64, fields: &[i64]) {
        let n = fields.len().min(MAX_EVENT - 2);
        let mask = self.capacity() - 1;
        let h = self.head.load(Ordering::Relaxed);
        self.words[(h & mask) as usize].store(u64::from(kind) | ((n as u64) << 16), Ordering::Relaxed);
        self.words[((h + 1) & mask) as usize].store(stamp, Ordering::Relaxed);
        for (i, f) in fields[..n].iter().enumerate() {
            self.words[((h + 2 + i as u64) & mask) as usize].store(*f as u64, Ordering::Relaxed);
        }
        let e = h + 2 + n as u64;
        let blocks = self.starts.len() as u64;
        if h.is_multiple_of(BLOCK) {
            self.starts[((h / BLOCK) % blocks) as usize].store(h, Ordering::Relaxed);
        }
        if e / BLOCK != h / BLOCK {
            self.starts[((e / BLOCK) % blocks) as usize].store(e, Ordering::Relaxed);
        }
        self.head.store(e, Ordering::Release);
    }

    /// Copies the events from position `from` (an event's first word, or 0) to the head, as much of it as is still
    /// in the ring.
    pub fn copy_from(&self, from: u64) -> Copied {
        let cap = self.capacity();
        let mask = cap - 1;
        let h = self.head.load(Ordering::Acquire);
        let lo = from.max(h.saturating_sub(cap));
        let words: Vec<u64> = (lo..h).map(|p| self.words[(p & mask) as usize].load(Ordering::Relaxed)).collect();
        // What the writer moved past while this copied may be overwritten: anything older than a ring behind its
        // head now.
        let safe = self.head.load(Ordering::Acquire).saturating_sub(cap);
        if lo == from && lo >= safe {
            return Copied { from, words, lost: 0 };
        }
        let at = lo.max(safe);
        let block = at.div_ceil(BLOCK);
        let start = self.starts[(block % self.starts.len() as u64) as usize].load(Ordering::Relaxed);
        if start == u64::MAX || start < block * BLOCK || start > block * BLOCK + BLOCK + MAX_EVENT as u64 || start > h {
            return Copied { from: h, words: Vec::new(), lost: h - from };
        }
        Copied { from: start, words: words[(start - lo) as usize..].to_vec(), lost: start - from }
    }
}

/// The events in `words`: each kind, stamp and fields, in order; a truncated last one is left out.
pub fn events(words: &[u64]) -> impl Iterator<Item = (u16, u64, &[u64])> {
    let mut at = 0usize;
    std::iter::from_fn(move || {
        if at + 2 > words.len() {
            return None;
        }
        let head = words[at];
        let n = ((head >> 16) & 0xffff) as usize;
        if at + 2 + n > words.len() {
            return None;
        }
        let e = ((head & 0xffff) as u16, words[at + 1], &words[at + 2..at + 2 + n]);
        at += 2 + n;
        Some(e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(c: &Copied) -> Vec<(u16, u64)> {
        events(&c.words).map(|(k, s, _)| (k, s)).collect()
    }

    #[test]
    fn a_reader_copies_what_was_written_since_it_last_read() {
        let r = Ring::new(0);
        r.push(1, 10, &[1, 2, 3]);
        r.push(2, 11, &[]);
        let c = r.copy_from(0);
        assert_eq!(kinds(&c), vec![(1, 10), (2, 11)]);
        assert_eq!(c.lost, 0);
        let next = c.from + c.words.len() as u64;
        r.push(3, 12, &[-1]);
        let c = r.copy_from(next);
        assert_eq!(kinds(&c), vec![(3, 12)]);
        assert_eq!(events(&c.words).next().unwrap().2, &[u64::MAX]);
    }

    #[test]
    fn a_reader_a_ring_behind_resumes_on_an_event_and_counts_what_it_lost() {
        let r = Ring::new(0);
        let cap = r.capacity();
        let mut stamp = 0;
        while r.head() < 3 * cap + 17 {
            stamp += 1;
            r.push(7, stamp, &[stamp as i64; 5]);
        }
        let c = r.copy_from(0);
        assert!(c.lost >= 2 * cap, "{}", c.lost);
        let read = kinds(&c);
        assert!(!read.is_empty());
        assert!(read.iter().all(|&(k, _)| k == 7), "every event whole");
        let stamps: Vec<u64> = read.iter().map(|&(_, s)| s).collect();
        assert!(stamps.windows(2).all(|w| w[1] == w[0] + 1), "in order, none torn");
        assert_eq!(*stamps.last().unwrap(), stamp);
        for (_, s, f) in events(&c.words) {
            assert!(f.iter().all(|&v| v == s), "fields of their own event");
        }
    }

    #[test]
    fn a_writer_racing_a_reader_never_hands_it_a_torn_event() {
        let r = std::sync::Arc::new(Ring::new(0));
        let w = r.clone();
        let writer = std::thread::spawn(move || {
            for s in 1..400_000u64 {
                let n = (s % 7) as usize;
                w.push(3, s, &vec![s as i64; n]);
            }
        });
        let mut from = 0;
        let mut seen = 0u64;
        while !writer.is_finished() || from < r.head() {
            let c = r.copy_from(from);
            for (k, s, f) in events(&c.words) {
                assert_eq!(k, 3);
                assert_eq!(f.len(), (s % 7) as usize);
                assert!(f.iter().all(|&v| v == s));
                seen += 1;
            }
            from = c.from + c.words.len() as u64;
        }
        writer.join().unwrap();
        assert!(seen > 0);
    }
}
