//! The process's memory as the feed's memory records give it ([`crate::feed::feed_tick::MEMORY`]), read on the game
//! thread: `JvmMemory`'s place. A Rust process has no heap a collector manages, so where `JvmMemory` reads the JVM's
//! heap and its collectors (JvmMemory.java), this reads the process's resident pages from `/proc/self/statm`: used is
//! the resident pages less those shared (the binary's and the libraries' file pages), committed all the resident
//! pages. No collection ever runs: the collections and the milliseconds paused stay 0, and the last pause is none (-1).
//! A process with no `/proc` reads [`crate::feed::feed_recorder::Unread`]'s zeros.

use crate::feed::feed_recorder::Memory;

/// The bytes of a page as `/proc/self/statm` counts them.
const PAGE_BYTES: i64 = 4_096;

/// Reads `/proc/self/statm` at each read.
#[derive(Default)]
pub struct ProcessMemory;

impl Memory for ProcessMemory {
    fn read(&mut self, into: &mut [i64; 5]) {
        let (resident, shared) = std::fs::read_to_string("/proc/self/statm").ok().map_or((0, 0), |s| statm(&s));
        into[0] = (resident - shared).max(0) * PAGE_BYTES;
        into[1] = resident * PAGE_BYTES;
        into[2] = 0;
        into[3] = 0;
        into[4] = -1;
    }
}

/// The resident and shared pages of a `statm` line: its second and third numbers; 0 for one that is not there.
fn statm(line: &str) -> (i64, i64) {
    let mut n = line.split_ascii_whitespace().skip(1).map(|w| w.parse::<i64>().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_statm_line_gives_its_resident_and_shared_pages() {
        assert_eq!((2_000, 300), statm("10000 2000 300 50 0 900 0\n"));
        assert_eq!((0, 0), statm(""));
    }

    #[test]
    fn a_read_counts_no_collection() {
        let mut into = [9; 5];
        ProcessMemory.read(&mut into);
        assert!(into[1] >= into[0] && into[0] >= 0, "{into:?}");
        assert_eq!([0, 0, -1], [into[2], into[3], into[4]]);
    }
}
