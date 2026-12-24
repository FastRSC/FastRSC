//! `java.lang.Character`'s tables, over code points as ints: a surrogate is a code point here as it is
//! there, and maps to itself.

use crate::tables;

fn in_ranges(ranges: &[(u32, u32)], cp: u32) -> bool {
    range_of(ranges, cp).is_some()
}

fn range_of(ranges: &[(u32, u32)], cp: u32) -> Option<(u32, u32)> {
    let i = ranges.partition_point(|&(_, last)| last < cp);
    ranges.get(i).copied().filter(|&(first, _)| first <= cp)
}

fn mapped(rows: &[(u32, u32, u32, i32)], cp: u32) -> u32 {
    let i = rows.partition_point(|&(_, last, _, _)| last < cp);
    match rows.get(i) {
        Some(&(first, _, stride, delta)) if first <= cp && (cp - first).is_multiple_of(stride) => {
            cp.wrapping_add_signed(delta)
        }
        _ => cp,
    }
}

pub(crate) fn special(rows: &'static [(u32, &'static str)], cp: u32) -> Option<&'static str> {
    rows.binary_search_by_key(&cp, |&(c, _)| c).ok().map(|i| rows[i].1)
}

/// `Character.toUpperCase(int)`: the one-to-one mapping, which leaves U+00DF as it is.
pub fn to_upper_case(cp: u32) -> u32 {
    mapped(tables::UPPER, cp)
}

/// `Character.toTitleCase(char)` of a `char`: the upper case, but a Latin digraph's title form is its own middle
/// one and a Georgian Mkhedruli letter is its own (`CharacterData00.toTitleCase`).
pub fn to_title_case(cp: u32) -> u32 {
    match cp {
        0x1c4..=0x1c6 => 0x1c5,
        0x1c7..=0x1c9 => 0x1c8,
        0x1ca..=0x1cc => 0x1cb,
        0x1f1..=0x1f3 => 0x1f2,
        0x10d0..=0x10fa | 0x10fd..=0x10ff => cp,
        _ => to_upper_case(cp),
    }
}

/// `Character.toLowerCase(int)`.
pub fn to_lower_case(cp: u32) -> u32 {
    mapped(tables::LOWER, cp)
}

/// `Character.isWhitespace`: the space separators but the no-break ones, and the ISO control spaces.
pub fn is_whitespace(cp: u32) -> bool {
    in_ranges(tables::WHITESPACE, cp)
}

pub fn is_space_char(cp: u32) -> bool {
    in_ranges(tables::SPACE_CHAR, cp)
}

pub fn is_letter(cp: u32) -> bool {
    in_ranges(tables::LETTER, cp)
}

pub fn is_digit(cp: u32) -> bool {
    in_ranges(tables::DIGIT, cp)
}

/// `Character.isAlphabetic`: the letters, the letter numbers and the other alphabetic code points.
pub fn is_alphabetic(cp: u32) -> bool {
    in_ranges(tables::ALPHABETIC, cp)
}

pub fn is_title_case(cp: u32) -> bool {
    in_ranges(tables::TITLECASE, cp)
}

pub(crate) fn is_non_spacing_mark(cp: u32) -> bool {
    in_ranges(tables::NON_SPACING_MARK, cp)
}

pub fn is_letter_or_digit(cp: u32) -> bool {
    is_letter(cp) || is_digit(cp)
}

pub fn is_upper_case(cp: u32) -> bool {
    in_ranges(tables::UPPERCASE, cp)
}

pub fn is_lower_case(cp: u32) -> bool {
    in_ranges(tables::LOWERCASE, cp)
}

/// `Character.digit(int, int)`: every script's decimal digits, and the ASCII and fullwidth Latin
/// letters; -1 for anything else, for a value not under the radix, and for a radix outside 2 to 36.
pub fn digit(cp: u32, radix: u32) -> i32 {
    if !(2..=36).contains(&radix) {
        return -1;
    }
    let value = if let Some((first, _)) = range_of(tables::DIGIT, cp) {
        (cp - first) % 10
    } else {
        match cp {
            0x41..=0x5A => cp - 0x41 + 10,
            0x61..=0x7A => cp - 0x61 + 10,
            0xFF21..=0xFF3A => cp - 0xFF21 + 10,
            0xFF41..=0xFF5A => cp - 0xFF41 + 10,
            _ => return -1,
        }
    };
    if value < radix { value as i32 } else { -1 }
}

pub(crate) fn is_cased(cp: u32) -> bool {
    in_ranges(tables::CASED, cp)
}

/// How the JDK's word `BreakIterator` treats a code point beside letters and digits.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Word {
    Letter,
    Digit,
    Extend,
    Other,
}

pub(crate) fn word(cp: u32) -> Word {
    if in_ranges(tables::WORD_LETTER, cp) {
        Word::Letter
    } else if in_ranges(tables::WORD_DIGIT, cp) {
        Word::Digit
    } else if in_ranges(tables::WORD_EXTEND, cp) {
        Word::Extend
    } else {
        Word::Other
    }
}

pub(crate) fn is_word_ignored(cp: u32) -> bool {
    in_ranges(tables::WORD_IGNORED, cp)
}

pub(crate) fn is_mid_letter(cp: u32) -> bool {
    in_ranges(tables::WORD_MID_LETTER, cp)
}

pub(crate) fn is_mid_digit(cp: u32) -> bool {
    in_ranges(tables::WORD_MID_DIGIT, cp)
}
