//! The facade's bodies that need no engine, ported by hand from the Java facade. The translator's signatures call
//! them (`RustFacade.PORTED`); each takes the context its signature has, used or not.

use crate::cx::Cx;
use crate::fault::{Fault, Result, Throwable};
use crate::lang::Arr;
use crate::script::pause;

/// The authentic tick, in milliseconds.
pub const DEFAULT_TICK: i32 = 640;

/// The chat cipher's code length in bits of each byte 0-255 (StringEncryption.java:43-52).
const CODE_BITS: [u8; 256] = [
    22, 22, 22, 22, 22, 22, 21, 22, 22, 20, 22, 22, 22, 21, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 3, 8, 22, 16, 22, 16, 17, 7, 13, 13, 13, 16, 7, 10, 6, 16, 10, 11, 12, 12, 12, 12, 13, 13, 14, 14, 11,
    14, 19, 15, 17, 8, 11, 9, 10, 10, 10, 10, 11, 10, 9, 7, 12, 11, 10, 10, 9, 10, 10, 12, 10, 9, 8, 12, 12, 9, 14, 8,
    12, 17, 16, 17, 22, 13, 21, 4, 7, 6, 5, 3, 6, 6, 5, 4, 10, 7, 5, 6, 4, 4, 6, 10, 5, 4, 4, 5, 7, 6, 10, 6, 10, 22,
    19, 22, 14, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 22, 22, 22, 22, 21, 22, 21, 22, 22, 22, 21, 22, 22,
];

/// Bytes 128-159 as Windows-1252 shows them, 0 for none (StringUtil.java:29-32).
const SPECIAL: [u16; 32] = [
    0x20ac, 0, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021, 0x02c6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017d, 0, 0,
    0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x02dc, 0x2122, 0x0161, 0x203a, 0x0153, 0, 0x017e, 0x0178,
];

/// The byte the cipher sends for a UTF-16 unit: itself for 1-127 and 160-255, 128-159 for a Windows-1252 special,
/// else `?`.
fn cipher_byte(c: u16) -> usize {
    if (c == 0 || c >= 0x80) && !(0xa0..=0xff).contains(&c) {
        return SPECIAL.iter().position(|&s| s != 0 && s == c).map_or(b'?' as usize, |i| 128 + i);
    }
    (c & 0xff) as usize
}

/// The bits the chat cipher enciphers `message` into, its count left out.
pub fn cipher_bit_length(message: &str) -> i32 {
    message.encode_utf16().map(|c| CODE_BITS[cipher_byte(c)] as i32).sum()
}

/// Enciphered lines of 39 bytes and more, as the 235 client is sent them.
const LONG_LINE_BITS: i32 = 38 * 8 + 1;

/// `Functions.calcDelay`: the ticks a line said waits, 4 for a line whose 235 chat-cipher encoding is 39 bytes or
/// more, else 3, whichever client the world serves, a deliberate deviation (design §2, U215).
pub fn calc_delay(_cx: &Cx, message: &str) -> Result<i32> {
    Ok(if cipher_bit_length(message) >= LONG_LINE_BITS { 4 } else { 3 })
}

/// `Functions.normalizeTicks` (Functions.java:127-135): as many ticks as last as long at the authentic 640 ms,
/// rounded up.
pub fn normalize_ticks(ticks: i32, tick_duration: i32) -> i32 {
    if tick_duration == DEFAULT_TICK {
        return ticks;
    }
    let ratio = DEFAULT_TICK as f64 / tick_duration as f64;
    (ratio * ticks as f64).ceil() as i32
}

/// `Functions.delay(n)` (Functions.java:159-165): at once off a script, else `pause(n)`.
pub async fn delay(cx: &Cx, ticks: i32) -> Result<()> {
    if cx.is_detached() {
        return Ok(());
    }
    pause(cx, ticks).await
}

/// `Functions.delay()`: one tick.
pub async fn delay_one(cx: &Cx) -> Result<()> {
    delay(cx, 1).await
}

/// `DataConversions.inArray` (DataConversions.java:467-474).
pub fn in_array(_cx: &Cx, haystack: &Arr<i32>, needle: i32) -> Result<bool> {
    Ok(haystack.to_vec().contains(&needle))
}

/// `DataConversions.roundUp` (DataConversions.java:503-505): rounds `val + 0.5`, so a whole number goes up by one.
pub fn round_up(_cx: &Cx, val: f64) -> Result<i32> {
    Ok(fastrsc_java::number::round(val + 0.5) as i32)
}

/// `DataConversions.hashToUsername` (DataConversions.java:432-451): base 37, a letter capitalised where the next
/// digit up is a space or the start.
pub fn hash_to_username(_cx: &Cx, hash: i64) -> Result<String> {
    if hash < 0 {
        return Ok("invalid_name".to_string());
    }
    let mut l = hash;
    let mut s = Vec::new();
    while l != 0 {
        let i = (l % 37) as u8;
        l /= 37;
        s.push(match i {
            0 => b' ',
            1..=26 if l % 37 == 0 => i + 65 - 1,
            1..=26 => i + 97 - 1,
            _ => i + 48 - 27,
        });
    }
    s.reverse();
    Ok(String::from_utf8(s).expect("base 37 digits are ASCII"))
}

/// `DataConversions.parseBoolean` (DataConversions.java:673-690): true, t, yes, y or 1, false, f, no, n or 0,
/// ignoring case; else a `NumberFormatException`.
pub fn parse_boolean(_cx: &Cx, s: &str) -> Result<bool> {
    let is = |words: &[&str]| words.iter().any(|w| fastrsc_java::string::equals_ignore_case(s, w));
    if is(&["true", "t", "yes", "y", "1"]) {
        Ok(true)
    } else if is(&["false", "f", "no", "n", "0"]) {
        Ok(false)
    } else {
        Err(Fault::new(Throwable::NumberFormatException))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arr;
    use crate::lang::detached;
    use std::rc::Rc;

    fn cx() -> Cx {
        Cx::new(Rc::default())
    }

    #[test]
    fn a_line_of_39_enciphered_bytes_holds_four_ticks() {
        // A space is 3 bits and an 'e' 3: 101 of them are 303 bits, 38 bytes; 102 are 39.
        assert_eq!(cipher_bit_length(" "), 3);
        assert_eq!(calc_delay(&cx(), &"e".repeat(101)), Ok(3));
        assert_eq!(calc_delay(&cx(), &"e".repeat(102)), Ok(4));
    }

    #[test]
    fn a_character_the_cipher_has_no_byte_for_counts_as_a_question_mark() {
        assert_eq!(cipher_bit_length("\u{4e2d}"), cipher_bit_length("?"));
        assert_eq!(cipher_bit_length("\u{20ac}"), CODE_BITS[128] as i32);
    }

    #[test]
    fn ticks_stretch_on_a_faster_world() {
        assert_eq!(normalize_ticks(3, 640), 3);
        assert_eq!(normalize_ticks(3, 430), 5);
    }

    #[test]
    fn a_delay_off_a_script_returns_at_once() {
        assert_eq!(detached(delay(&cx(), 5)), Ok(()));
    }

    /// `Detached.npcsay`: each line's delay returns at once off the task, so every line goes out in the one tick.
    #[test]
    fn every_line_of_a_detached_talk_goes_out_in_one_poll() {
        let cx = cx().detached();
        let said = std::cell::RefCell::new(Vec::new());
        let talk = async {
            for line in ["one", "two", "three"] {
                said.borrow_mut().push(line);
                delay(&cx, calc_delay(&cx, line)?).await?;
            }
            Ok(())
        };
        assert_eq!(detached(talk), Ok(()));
        assert_eq!(*said.borrow(), ["one", "two", "three"]);
    }

    /// `Detached.mes` and its kin: a read of the task's context throws, and so does a pause on no script.
    #[test]
    fn a_context_read_and_a_pause_off_a_task_fault() {
        let cx = cx().detached();
        assert!(cx.task().unwrap_err().is(Throwable::NullPointerException));
        assert!(detached(pause(&cx, 1)).unwrap_err().is(Throwable::NullPointerException));
    }

    #[test]
    fn round_up_takes_a_whole_number_up_by_one() {
        assert_eq!(round_up(&cx(), 2.0), Ok(3));
        assert_eq!(round_up(&cx(), 2.4), Ok(3));
        assert_eq!(round_up(&cx(), -0.5), Ok(0));
    }

    #[test]
    fn a_hash_is_a_name_in_base_37() {
        // "a b" is 1*37*37 + 0*37 + 2; the letter after the space is capitalised, as the first is.
        assert_eq!(hash_to_username(&cx(), 37 * 37 + 2), Ok("A B".to_string()));
        assert_eq!(hash_to_username(&cx(), 37 + 28), Ok("A1".to_string()));
        assert_eq!(hash_to_username(&cx(), -1), Ok("invalid_name".to_string()));
    }

    #[test]
    fn booleans_parse_by_word() {
        assert_eq!(parse_boolean(&cx(), "YES"), Ok(true));
        assert_eq!(parse_boolean(&cx(), "n"), Ok(false));
        assert!(parse_boolean(&cx(), "maybe").unwrap_err().is(Throwable::NumberFormatException));
        assert_eq!(in_array(&cx(), &arr![1, 2], 2), Ok(true));
    }
}
