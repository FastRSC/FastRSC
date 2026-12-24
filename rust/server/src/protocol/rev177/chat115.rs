//! The word code a 115 client sends and is sent chat in: a byte per letter, digit or mark, or one or two bytes naming
//! a word of a dictionary, a colour code first. The server decodes with the data root's jag words and censors with
//! its bad words (Payload115Parser.java:685-930), and encodes with a list of its own written into the generator
//! (Payload115Generator.java:550-726).

use crate::protocol::jag_words::JagWords;
use fastrsc_java::string as jstr;
use std::sync::OnceLock;

/// The generator's dictionary, all 4229 of which it searches (Payload115Generator.java:553-555).
pub fn generator_words() -> &'static [String] {
    static WORDS: OnceLock<Vec<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../server/src/main/resources/fastrsc/server/protocol/rev177/words115.txt"
        ));
        jstr::split(text, '\n').into_iter().map(str::to_string).collect()
    })
}

const LETTERS: [char; 50] = [
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W',
    'X', 'Y', 'Z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ' ', '!', '?', '.', ',', ':', ';', '(', ')', '-',
    '&', '*', '\\', '\'',
];
const COLOURS: [&str; 10] = ["@red@", "@gre@", "@blu@", "@cya@", "@ran@", "@whi@", "@bla@", "@ora@", "@yel@", "@mag@"];

fn unit(c: char) -> u16 {
    c as u16
}

/// The codes of [`decode`]'s loop as text and the colour; none where upstream's loop throws an
/// `ArrayIndexOutOfBoundsException`.
fn text_of(data: &[u8], good: &[String]) -> Option<(Vec<u16>, &'static str)> {
    let mut text: Vec<u16> = Vec::new();
    let mut colour = "";
    let mut i = 0;
    while i < data.len() {
        let c = usize::from(data[i]);
        if c < 50 {
            text.push(unit(LETTERS[c]));
        } else if c < 70 {
            i += 1;
            text.extend(good.get((c - 50) * 256 + usize::from(*data.get(i)?))?.encode_utf16());
            text.push(unit(' '));
        } else if c < 90 {
            i += 1;
            text.extend(good.get((c - 70) * 256 + usize::from(*data.get(i)?))?.encode_utf16());
        } else if c < 255 {
            text.extend(good.get(c - 90)?.encode_utf16());
            text.push(unit(' '));
        } else {
            i += 1;
            let code = usize::from(*data.get(i)?);
            if code < COLOURS.len() {
                colour = COLOURS[code];
            }
        }
        i += 1;
    }
    Some((text, colour))
}

/// `read115RSCString` (Payload115Parser.java:685-790): decoded with the jag words, censored up to twice
/// ([`censor`]), cut to 80, lower-cased, a capital after each '.', '!' or '?', the colour first; a code past the
/// end or a word past the list is "eep!".
pub fn decode(data: &[u8], words: &JagWords) -> String {
    let Some((mut s, colour)) = text_of(data, &words.good) else {
        return "eep!".to_string();
    };
    for _pass in 0..2 {
        let before = s.clone();
        s = censor(&s, &words.bad);
        if s == before {
            break;
        }
    }
    if s.len() > 80 {
        s.truncate(80);
    }
    let s = jstr::to_lower_case(&String::from_utf16_lossy(&s));
    let mut out: Vec<u16> = colour.encode_utf16().collect();
    let mut capital = true;
    for mut c in s.encode_utf16() {
        if c >= unit('a') && c <= unit('z') && capital {
            capital = false;
            c = c + unit('A') - unit('a');
        }
        if c == unit('.') || c == unit('!') || c == unit('?') {
            capital = true;
        }
        out.push(c);
    }
    String::from_utf16_lossy(&out)
}

/// `hn` (Payload115Parser.java:792-868): each bad word of the first 200 matched loosely ([`alike`], gaps by
/// [`filler`]) from each character on; a match holding a capital has its capitals, digits and marks starred. Any
/// failure, as a list shorter than 200, is "wibble!".
pub(crate) fn censor(s: &[u16], bad: &[String]) -> Vec<u16> {
    censored(s, bad).unwrap_or_else(|| "wibble!".encode_utf16().collect())
}

/// [`censor`]'s text; none where upstream's throws a `RuntimeException`.
fn censored(s: &[u16], bad: &[String]) -> Option<Vec<u16>> {
    let mut s = s.to_vec();
    let n = s.len();
    let lowered: Vec<u16> = jstr::to_lower_case(&String::from_utf16_lossy(&s)).encode_utf16().collect();
    if n > lowered.len() || n > 1000 {
        return None;
    }
    let lower = &lowered[..n];
    let bad: Vec<Vec<u16>> = bad.iter().take(200).map(|w| w.encode_utf16().collect()).collect();
    for from in 0..n {
        let first = lower[from];
        for w in 0..200 {
            let word = bad.get(w)?;
            let mut prev = *word.first()?;
            if !alike(prev, first, 0) {
                continue;
            }
            let mut matched = 1;
            let length = word.len();
            let mut next = *word.get(1)?;
            let mut slack: i32 = if length >= 6 { 1 } else { 0 };
            for (at, &c) in lower.iter().enumerate().skip(from + 1) {
                if alike(next, c, length) {
                    matched += 1;
                    if matched >= length {
                        let mut capital = false;
                        for &o in &s[from..=at] {
                            if o >= unit('A') && o <= unit('Z') {
                                capital = true;
                                break;
                            }
                        }
                        if !capital {
                            break;
                        }
                        let mut starred: Vec<u16> = Vec::with_capacity(s.len());
                        for (k, o) in s.iter().copied().enumerate() {
                            starred.push(if k < from || k > at || o == unit(' ') || o >= unit('a') && o <= unit('z') {
                                o
                            } else {
                                unit('*')
                            });
                        }
                        s = starred;
                        break;
                    }
                    prev = next;
                    next = word[matched];
                } else if !filler(prev, c, length) {
                    slack -= 1;
                    if slack < 0 {
                        break;
                    }
                }
            }
        }
    }
    Some(s)
}

/// `dn` (Payload115Parser.java:870-903): a character, or one written for it.
fn alike(want: u16, c: u16, length: usize) -> bool {
    if want == c {
        return true;
    }
    let Some(c) = char::from_u32(u32::from(c)) else {
        return false;
    };
    match char::from_u32(u32::from(want)) {
        Some('i') => c == 'y' || c == '1' || c == '!' || c == ':' || c == ';' || length >= 4 && c == 'l',
        Some('s') => c == '5' || c == 'z',
        Some('e') => c == '3',
        Some('a') => c == '4',
        Some('o') => c == '0' || c == '*',
        Some('u' | 'w') => c == 'v',
        Some('c') => c == '(' || c == 'k',
        Some('k') => c == '(' || c == 'c',
        _ => false,
    }
}

/// `qn` (Payload115Parser.java:905-929): a character that may stand between two of a bad word's.
fn filler(prev: u16, c: u16, length: usize) -> bool {
    if prev == c {
        return true;
    }
    if c < unit('a') || c > unit('u') && c != unit('y') {
        return true;
    }
    if prev == unit('i') && c == unit('y') || prev == unit('c') && c == unit('k') || prev == unit('k') && c == unit('c')
    {
        return true;
    }
    length >= 5 && vowel(prev) && vowel(c)
}

fn vowel(c: u16) -> bool {
    c == unit('a') || c == unit('e') || c == unit('i') || c == unit('o') || c == unit('u') || c == unit('y')
}

/// [`encode`]'s 200 bytes: `put` is `out[n++] = b`, which counts the byte it has no room for.
struct Code {
    out: Vec<u8>,
    n: usize,
}

impl Code {
    fn put(&mut self, b: i32) -> Option<()> {
        self.n += 1;
        if self.out.len() >= 200 {
            return None;
        }
        self.out.push(b as u8);
        Some(())
    }
}

/// `make115ChatMessage` (Payload115Generator.java:550-673): the first 80 characters lower-cased with a space
/// after, a leading colour code as 255 and its index, then each run of letters, digits and apostrophes as a word of
/// `dictionary` where it is one (with the space after it folded in when it is one of the first 165), else its
/// letters, and each other character as its code, the last space dropped. What overflows the 200 bytes is cut. The
/// generator's dictionary is [`generator_words`].
pub fn encode(message: &str, dictionary: &[String]) -> Vec<u8> {
    let mut code = Code { out: Vec::new(), n: 0 };
    // the bytes written so far
    let _ = coded(&mut code, message, dictionary);
    let mut out = code.out;
    out.resize(code.n, 0);
    out
}

/// [`encode`]'s loop; none where upstream's throws an `ArrayIndexOutOfBoundsException`.
fn coded(out: &mut Code, message: &str, dictionary: &[String]) -> Option<()> {
    let mut units: Vec<u16> = message.encode_utf16().collect();
    if units.len() > 80 {
        units.truncate(80);
    }
    let mut message: Vec<u16> = jstr::to_lower_case(&String::from_utf16_lossy(&units)).encode_utf16().collect();
    message.push(unit(' '));
    for (i, colour) in COLOURS.iter().enumerate() {
        if message.len() >= 5 && message[..5].iter().copied().eq(colour.encode_utf16()) {
            out.put(-1)?;
            out.put(i as i32)?;
            message.drain(..5);
        }
    }
    let mut run = String::new();
    for j in 0..message.len() {
        let c = message[j];
        if c >= unit('a') && c <= unit('z') || c >= unit('0') && c <= unit('9') || c == unit('\'') {
            run.push(c as u8 as char);
            continue;
        }
        let mut code = self::code(c);
        if !run.is_empty() {
            let word = run.as_str();
            for (m, entry) in dictionary.iter().enumerate() {
                if word == entry {
                    let m = m as i32;
                    if code == 36 && m < 165 {
                        out.put(m + 90)?;
                        code = -1;
                    } else if code == 36 {
                        out.put(m / 256 + 50)?;
                        out.put(m & 0xFF)?;
                        code = -1;
                    } else {
                        out.put(m / 256 + 70)?;
                        out.put(m & 0xFF)?;
                    }
                    run.clear();
                    break;
                }
            }
        }
        for b in run.bytes() {
            out.put(self::code(u16::from(b)))?;
        }
        run.clear();
        if code != -1 && j < message.len() - 1 {
            out.put(code)?;
        }
    }
    Some(())
}

/// `xn` (Payload115Generator.java:675-726): a letter, a digit or a mark's code; a space for anything else.
fn code(c: u16) -> i32 {
    if c >= unit('a') && c <= unit('z') {
        return i32::from(c) - i32::from(unit('a'));
    }
    if c >= unit('0') && c <= unit('9') {
        return i32::from(c) + 26 - i32::from(unit('0'));
    }
    match " !?.,:;()-&*\\'".encode_utf16().position(|m| m == c) {
        None => 36,
        Some(mark) => 36 + mark as i32,
    }
}
