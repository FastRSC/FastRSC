//! `Pattern`'s character predicates. Each is one of two kinds, as the JDK's are one of two types: a
//! `BmpCharPredicate` is asked about one UTF-16 unit, any other about the code point read at the index,
//! and a pattern holding one of the second kind is searched code point by code point.

use crate::character;

pub(super) const UPPER: u32 = 0x100;
pub(super) const LOWER: u32 = 0x200;
pub(super) const DIGIT: u32 = 0x400;
pub(super) const SPACE: u32 = 0x800;
pub(super) const PUNCT: u32 = 0x1000;
pub(super) const CNTRL: u32 = 0x2000;
pub(super) const BLANK: u32 = 0x4000;
pub(super) const HEX: u32 = 0x8000;
pub(super) const UNDER: u32 = 0x10000;
pub(super) const ALPHA: u32 = UPPER | LOWER;
pub(super) const ALNUM: u32 = UPPER | LOWER | DIGIT;
pub(super) const GRAPH: u32 = PUNCT | UPPER | LOWER | DIGIT;
pub(super) const WORD: u32 = UPPER | LOWER | UNDER | DIGIT;

/// `ASCII.getType`: the classes of an ASCII character, and its digit's value in the low bits.
pub(super) fn ctype(ch: i32) -> u32 {
    if !(0..128).contains(&ch) {
        return 0;
    }
    let c = ch as u32;
    match ch as u8 {
        9 => SPACE | CNTRL | BLANK,
        10..=13 => SPACE | CNTRL,
        0..=31 | 127 => CNTRL,
        b' ' => SPACE | BLANK,
        b'0'..=b'9' => DIGIT | HEX | (c - 48),
        b'A'..=b'F' => UPPER | HEX | (c - 55),
        b'G'..=b'Z' => UPPER | (c - 55),
        b'a'..=b'f' => LOWER | HEX | (c - 87),
        b'g'..=b'z' => LOWER | (c - 87),
        b'_' => PUNCT | UNDER,
        _ => PUNCT,
    }
}

pub(super) fn is_type(ch: i32, mask: u32) -> bool {
    ctype(ch) & mask != 0
}

pub(super) fn is_ascii(ch: i32) -> bool {
    ch & !0x7F == 0
}

pub(super) fn to_digit(ch: i32) -> i32 {
    (ctype(ch & 0x7F) & 0x3F) as i32
}

/// `ASCII.toLower`: a code point outside ASCII is left as it is.
pub(super) fn to_lower(ch: i32) -> i32 {
    if (b'A' as i32..=b'Z' as i32).contains(&ch) { ch + 0x20 } else { ch }
}

pub(super) fn to_upper(ch: i32) -> i32 {
    if (b'a' as i32..=b'z' as i32).contains(&ch) { ch - 0x20 } else { ch }
}

pub(super) fn is_line_terminator(ch: i32) -> bool {
    ch == 0x0A || ch == 0x0D || (ch | 1) == 0x2029 || ch == 0x85
}

#[derive(Clone, Debug)]
pub(super) enum Pred {
    All,
    Dot,
    UnixDot,
    Single(i32),
    SingleI(i32, i32),
    Range(i32, i32),
    CiRange(i32, i32),
    /// A class's `BitClass`, by its index: the class's later characters still reach it.
    Bits(usize),
    Ctype(u32),
    VertWs,
    HorizWs,
    Table(fn(u32) -> bool),
    WhiteSpace,
    Or(Box<Pred>, Box<Pred>),
    And(Box<Pred>, Box<Pred>),
    Not(Box<Pred>),
}

#[derive(Clone, Debug)]
pub(super) struct Class {
    pub pred: Pred,
    pub bmp: bool,
}

impl Class {
    pub fn bmp(pred: Pred) -> Class {
        Class { pred, bmp: true }
    }

    pub fn wide(pred: Pred) -> Class {
        Class { pred, bmp: false }
    }

    /// `Pattern.Range`: a `BmpCharPredicate` only where no surrogate and nothing past the BMP is in it.
    pub fn range(lower: i32, upper: i32) -> Class {
        Class { pred: Pred::Range(lower, upper), bmp: upper < 0xD800 || (lower > 0xDFFF && upper < 0x10000) }
    }

    pub fn union(self, other: Class) -> Class {
        Class { bmp: self.bmp && other.bmp, pred: Pred::Or(Box::new(self.pred), Box::new(other.pred)) }
    }

    pub fn and(self, other: Class) -> Class {
        Class { bmp: self.bmp && other.bmp, pred: Pred::And(Box::new(self.pred), Box::new(other.pred)) }
    }

    pub fn negate(self) -> Class {
        Class::wide(Pred::Not(Box::new(self.pred)))
    }
}

impl Pred {
    pub fn is(&self, ch: i32, bits: &[[bool; 256]]) -> bool {
        match self {
            Pred::All => true,
            Pred::Dot => !is_line_terminator(ch),
            Pred::UnixDot => ch != 0x0A,
            Pred::Single(c) => ch == *c,
            Pred::SingleI(lower, upper) => ch == *lower || ch == *upper,
            Pred::Range(lower, upper) => (*lower..=*upper).contains(&ch),
            Pred::CiRange(lower, upper) => {
                let range = *lower..=*upper;
                range.contains(&ch)
                    || (is_ascii(ch) && (range.contains(&to_upper(ch)) || range.contains(&to_lower(ch))))
            }
            Pred::Bits(index) => (0..256).contains(&ch) && bits[*index][ch as usize],
            Pred::Ctype(mask) => is_type(ch, *mask),
            Pred::VertWs => (0x0A..=0x0D).contains(&ch) || ch == 0x85 || ch == 0x2028 || ch == 0x2029,
            Pred::HorizWs => {
                matches!(ch, 0x09 | 0x20 | 0xA0 | 0x1680 | 0x180E | 0x2000..=0x200A | 0x202F | 0x205F | 0x3000)
            }
            Pred::Table(f) => f(ch as u32),
            Pred::WhiteSpace => character::is_space_char(ch as u32) || (0x9..=0xD).contains(&ch) || ch == 0x85,
            Pred::Or(a, b) => a.is(ch, bits) || b.is(ch, bits),
            Pred::And(a, b) => a.is(ch, bits) && b.is(ch, bits),
            Pred::Not(a) => !a.is(ch, bits),
        }
    }
}

/// What a property of one case is under `CASE_INSENSITIVE`: any of the three.
fn any_case(cp: u32) -> bool {
    character::is_lower_case(cp) || character::is_upper_case(cp) || character::is_title_case(cp)
}

fn alnum(cp: u32) -> bool {
    character::is_alphabetic(cp) || character::is_digit(cp)
}

/// `CharPredicates.forUnicodeProperty`, for `\p{IsName}`: the binary properties, then the POSIX names
/// in their Unicode sense. `None` for a name this crate holds no table for.
pub(super) fn unicode_property(name: &str, case_insensitive: bool) -> Option<Class> {
    let table = |f: fn(u32) -> bool| Some(Class::wide(Pred::Table(f)));
    match name.to_ascii_uppercase().as_str() {
        "ALPHABETIC" | "ALPHA" => table(character::is_alphabetic),
        "LETTER" => table(character::is_letter),
        "LOWERCASE" | "LOWER" | "UPPERCASE" | "UPPER" | "TITLECASE" if case_insensitive => table(any_case),
        "LOWERCASE" | "LOWER" => table(character::is_lower_case),
        "UPPERCASE" | "UPPER" => table(character::is_upper_case),
        "TITLECASE" => table(character::is_title_case),
        "WHITESPACE" | "WHITE_SPACE" | "SPACE" => Some(Class::wide(Pred::WhiteSpace)),
        "DIGIT" => table(character::is_digit),
        "ALNUM" => table(alnum),
        _ => None,
    }
}

/// `CharPredicates.forProperty`: the general categories this crate holds a table for, the POSIX
/// classes over ASCII and `Character`'s methods.
pub(super) fn property(name: &str, case_insensitive: bool) -> Option<Class> {
    let table = |f: fn(u32) -> bool| Some(Class::wide(Pred::Table(f)));
    let ctype = |mask: u32| Some(Class::bmp(Pred::Ctype(mask)));
    let range = |lower: u8, upper: u8| Some(Class::bmp(Pred::Range(lower as i32, upper as i32)));
    match name {
        "L" => table(character::is_letter),
        "Nd" => table(character::is_digit),
        "Mn" => table(character::is_non_spacing_mark),
        "L1" => range(0x00, 0xFF),
        "all" => Some(Class::wide(Pred::All)),
        "ASCII" => range(0x00, 0x7F),
        "Alnum" => ctype(ALNUM),
        "Alpha" => ctype(ALPHA),
        "Blank" => ctype(BLANK),
        "Cntrl" => ctype(CNTRL),
        "Digit" => range(b'0', b'9'),
        "Graph" => ctype(GRAPH),
        "Lower" => {
            if case_insensitive {
                ctype(ALPHA)
            } else {
                range(b'a', b'z')
            }
        }
        "Print" => range(0x20, 0x7E),
        "Punct" => ctype(PUNCT),
        "Space" => ctype(SPACE),
        "Upper" => {
            if case_insensitive {
                ctype(ALPHA)
            } else {
                range(b'A', b'Z')
            }
        }
        "XDigit" => ctype(HEX),
        "javaLowerCase" | "javaUpperCase" | "javaTitleCase" if case_insensitive => table(any_case),
        "javaLowerCase" => table(character::is_lower_case),
        "javaUpperCase" => table(character::is_upper_case),
        "javaTitleCase" => table(character::is_title_case),
        "javaAlphabetic" => table(character::is_alphabetic),
        "javaDigit" => table(character::is_digit),
        "javaLetter" => table(character::is_letter),
        "javaLetterOrDigit" => table(character::is_letter_or_digit),
        "javaSpaceChar" => table(character::is_space_char),
        "javaWhitespace" => table(character::is_whitespace),
        _ => None,
    }
}
