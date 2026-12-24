//! The nibble code the 177 to 204 clients send and are sent chat in: `StringUtil.compressMessage` and
//! `decompressMessage` (util/rsc/StringUtil.java:297-399). The thirteen commonest characters take four bits, the
//! other forty-eight eight; anything else is sent as a space.

use crate::fault::Fault;
use fastrsc_java::string as jstr;

const DICTIONARY: [char; 61] = [
    ' ', 'e', 't', 'a', 'o', 'i', 'h', 'n', 's', 'r', 'd', 'l', 'u', 'm', 'w', 'c', 'y', 'f', 'g', 'p', 'b', 'v', 'k',
    'x', 'j', 'q', 'z', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ' ', '!', '?', '.', ',', ':', ';', '(', ')',
    '-', '&', '*', '\\', '\'', '@', '#', '+', '=', '£', '$', '%', '"', '[', ']',
];

/// The index of a character in [`DICTIONARY`], its first occurrence; 0 for one it lacks.
fn index(c: u16) -> i32 {
    DICTIONARY.iter().position(|&d| d as u32 == u32::from(c)).unwrap_or(0) as i32
}

/// `compressMessage` (StringUtil.java:297-344): the first 80 characters lower-cased, then coded.
///
/// Upstream codes into a hundred bytes, so a line whose lower case is longer than that throws, as it does there.
pub fn compress(message: &str) -> Result<Vec<u8>, Fault> {
    let mut units: Vec<u16> = message.encode_utf16().collect();
    let message = if units.len() > 80 {
        units.truncate(80);
        // A pair cut in two leaves a lone surrogate, which lower-cases to itself and is coded as a space.
        String::from_utf16_lossy(&units)
    } else {
        message.to_string()
    };
    let message = jstr::to_lower_case(&message);
    let mut out: Vec<u8> = Vec::new();
    let put = |out: &mut Vec<u8>, b: i32| -> Result<(), Fault> {
        if out.len() >= 100 {
            return Err(Fault::index_out_of_bounds(format!("Index {} out of bounds for length 100", out.len())));
        }
        out.push(b as u8);
        Ok(())
    };
    let mut pending: i32 = -1;
    for c in message.encode_utf16() {
        let mut index = if c < 256 { index(c) } else { 0 };
        if index > 12 {
            index += 195;
        }
        if pending == -1 {
            if index < 13 {
                pending = index;
            } else {
                put(&mut out, index)?;
            }
        } else if index < 13 {
            put(&mut out, (pending << 4) + index)?;
            pending = -1;
        } else {
            put(&mut out, (pending << 4) + (index >> 4))?;
            pending = index & 15;
        }
    }
    if pending != -1 {
        put(&mut out, pending << 4)?;
    }
    Ok(out)
}

/// `decompressMessage` (StringUtil.java:346-399): decoded, then an '@' past the fifth character and every '%' made a
/// space, and the first letter of the line and after each '.' or '!' upper-cased. Upstream decodes into a hundred
/// characters, so more than that throws, as it does there.
pub fn decompress(data: &[u8]) -> Result<String, Fault> {
    let mut out: Vec<char> = Vec::new();
    let put = |out: &mut Vec<char>, i: i32| -> Result<(), Fault> {
        // A pending nibble is 13 to 15, so the index is 13 to 60, within the dictionary.
        let c = DICTIONARY[i as usize];
        if out.len() >= 100 {
            return Err(Fault::index_out_of_bounds(format!("Index {} out of bounds for length 100", out.len())));
        }
        out.push(c);
        Ok(())
    };
    let mut pending: i32 = -1;
    for b in data {
        let c = i32::from(*b);
        for shift in [4, 0] {
            let nibble = c >> shift & 15;
            if pending == -1 {
                if nibble < 13 {
                    put(&mut out, nibble)?;
                } else {
                    pending = nibble;
                }
            } else {
                put(&mut out, (pending << 4) + nibble - 195)?;
                pending = -1;
            }
        }
    }
    let mut capital = true;
    for (i, slot) in out.iter_mut().enumerate() {
        let c = *slot;
        if i > 4 && c == '@' {
            *slot = ' ';
        }
        if c == '%' {
            *slot = ' ';
        }
        if capital && c.is_ascii_lowercase() {
            *slot = (*slot as u8).wrapping_sub(32) as char;
            capital = false;
        }
        if c == '.' || c == '!' {
            capital = true;
        }
    }
    Ok(out.into_iter().collect())
}
