//! The server lines a seat heard, the last `HEARD` with their ticks, and the texts asked of them (`bot.heardAt`): each
//! text kept, lowercased with its search made, beside the line its scan reached and the latest line it was found in,
//! so that a text asked again looks through only the lines heard since.

use memchr::memmem::Finder;
use std::collections::VecDeque;

/// The most server lines a seat keeps of what it heard, as the lab's client does.
pub const HEARD: usize = 200;

/// The most texts asked of the lines that a seat keeps, the one asked least lately making way for a new one.
pub const TEXTS: usize = bot_lang::api::HEARD_TEXTS;

/// What a text asked looked through: whether it was new (`TEXTS`), and the lines it searched and their bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scan {
    pub fresh: bool,
    pub lines: usize,
    pub bytes: usize,
}

#[derive(Default)]
pub struct Heard {
    /// The lines, with their ticks, the oldest first; and each lowercased (ASCII), as its texts are.
    lines: VecDeque<(u32, String)>,
    lower: VecDeque<String>,
    /// The number of the next line heard: the oldest kept is `next - lines.len()`.
    next: u64,
    texts: Vec<Text>,
    /// The texts asked so far, each text's last ask numbered so.
    asks: u64,
}

struct Text {
    /// Its lowercased bytes' hash (`key`), which each text asked is looked for by.
    key: u64,
    lower: String,
    finder: Finder<'static>,
    /// The number of the first line its scan has not reached.
    upto: u64,
    /// The latest line it was found in: its number and tick.
    found: Option<(u64, u32)>,
    asked: u64,
}

impl Heard {
    /// A server line heard in tick `tick`.
    pub fn push(&mut self, tick: u32, text: String) {
        if self.lines.len() == HEARD {
            self.lines.pop_front();
            self.lower.pop_front();
        }
        self.lower.push_back(text.to_ascii_lowercase());
        self.lines.push_back((tick, text));
        self.next += 1;
    }

    /// The lines with their ticks, the oldest first.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (u32, &str)> {
        self.lines.iter().map(|(t, l)| (*t, l.as_str()))
    }

    /// The tick of the latest line kept that holds `text`, whatever the case of its ASCII letters; and what it looked
    /// through: the lines since the text was last asked, newest first up to the first that holds it, or all of them
    /// for a text not kept.
    pub fn at(&mut self, text: &str) -> (Option<u32>, Scan) {
        self.asks += 1;
        let oldest = self.next - self.lines.len() as u64;
        let k = key(text);
        let kept = self.texts.iter().position(|t| t.key == k && t.lower.as_bytes().eq_ignore_ascii_case(text.as_bytes()));
        let i = match kept {
            Some(i) => i,
            None => {
                let lower = text.to_ascii_lowercase();
                let finder = Finder::new(lower.as_bytes()).into_owned();
                let t = Text { key: k, lower, finder, upto: oldest, found: None, asked: 0 };
                if self.texts.len() < TEXTS {
                    self.texts.push(t);
                    self.texts.len() - 1
                } else {
                    let i = (0..TEXTS).min_by_key(|&i| self.texts[i].asked).expect("texts kept");
                    self.texts[i] = t;
                    i
                }
            }
        };
        let t = &mut self.texts[i];
        t.asked = self.asks;
        let (mut lines, mut bytes) = (0, 0);
        for n in (t.upto.max(oldest)..self.next).rev() {
            let k = (n - oldest) as usize;
            let l = self.lower[k].as_bytes();
            lines += 1;
            bytes += l.len();
            if t.finder.find(l).is_some() {
                t.found = Some((n, self.lines[k].0));
                break;
            }
        }
        t.upto = self.next;
        let at = t.found.filter(|&(n, _)| n >= oldest).map(|(_, tick)| tick);
        (at, Scan { fresh: kept.is_none(), lines, bytes })
    }
}

/// A text's hash, the case of its ASCII letters aside: one pass, whatever the texts kept.
fn key(text: &str) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ text.len() as u64;
    for &b in text.as_bytes() {
        h = (h ^ b.to_ascii_lowercase() as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The latest line holding the text, whatever its case, as a scan of every line kept finds it.
    fn whole(h: &Heard, text: &str) -> Option<u32> {
        let n = text.as_bytes();
        h.iter()
            .rev()
            .find(|(_, l)| n.is_empty() || l.as_bytes().windows(n.len()).any(|w| w.eq_ignore_ascii_case(n)))
            .map(|(t, _)| t)
    }

    #[test]
    fn a_text_asked_again_finds_what_a_whole_scan_does_looking_only_at_new_lines() {
        let mut h = Heard::default();
        let texts = ["you catch", "You CATCH a", "", "fail", "é", "zzz", "a"];
        let lines = ["You catch a shrimp.", "You fail to catch anything.", "Éé caf", "nothing", "YOU CATCH A TROUT"];
        let mut tick = 0;
        for round in 0..600 {
            for _ in 0..round % 4 {
                tick += 1;
                h.push(tick, lines[(round * 7 + tick as usize) % lines.len()].to_owned());
            }
            for (k, text) in texts.iter().enumerate() {
                if (round + k) % 3 == 0 {
                    continue;
                }
                let want = whole(&h, text);
                let (at, scan) = h.at(text);
                assert_eq!(at, want, "{text:?} in round {round}");
                assert!(scan.bytes <= h.iter().map(|(_, l)| l.len()).sum::<usize>());
            }
        }
    }

    #[test]
    fn a_text_asked_with_no_new_lines_looks_through_none_and_a_new_one_through_all() {
        let mut h = Heard::default();
        h.push(1, "You catch a shrimp.".to_owned());
        h.push(2, "nothing here".to_owned());
        assert_eq!(h.at("CATCH"), (Some(1), Scan { fresh: true, lines: 2, bytes: 31 }));
        assert_eq!(h.at("catch"), (Some(1), Scan { fresh: false, lines: 0, bytes: 0 }));
        h.push(3, "ok".to_owned());
        assert_eq!(h.at("catch"), (Some(1), Scan { fresh: false, lines: 1, bytes: 2 }));
        for t in 4..4 + HEARD as u32 {
            h.push(t, "x".to_owned());
        }
        assert_eq!(h.at("catch"), (None, Scan { fresh: false, lines: HEARD, bytes: HEARD }), "its line gone");
        for k in 0..TEXTS {
            h.at(&format!("t{k}"));
        }
        assert!(h.at("catch").1.fresh, "made way for newer texts");
    }
}
