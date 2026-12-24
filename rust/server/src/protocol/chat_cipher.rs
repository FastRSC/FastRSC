//! Chat text as the client enciphers it: a prefix-code per byte, built from each byte's code length
//! (util/rsc/StringEncryption.java, a port of the client's), and `DataConversions.getEncryptedString`
//! (DataConversions.java:350-385), which reads a smart count and deciphers that many bytes; and the other way,
//! `PacketBuilder.writeRSCString` (PacketBuilder.java:301-307) over `StringEncryption.encipher`.

use crate::fault::Fault;
use std::sync::OnceLock;

/// `StringEncryption.init`: the code length in bits of each byte 0-255 (StringEncryption.java:43-52).
const INIT: [u8; 256] = [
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

/// `StringUtil.specialCharLookup`: bytes 128-159 as Windows-1252 shows them, 0 for none (StringUtil.java:29-32).
const SPECIAL: [char; 32] = [
    '€', '\u{0}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{0}', 'Ž', '\u{0}', '\u{0}', '‘', '’', '“',
    '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{0}', 'ž', 'Ÿ',
];

/// `CipheredMessage.messageBuffer`'s size: the authentic client's network buffer less three
/// (CipheredMessage.java:29).
const MESSAGE_BUFFER: usize = 5000 - 3;

struct Tables {
    /// `cipherBlock`: each byte's code, left-aligned in 32 bits.
    blocks: [i32; 256],
    /// The decoding tree: a node's next index on a 1 bit, or the complement of the byte at a leaf.
    dictionary: Vec<i32>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(build)
}

/// The constructor's table (StringEncryption.java:70-137).
fn build() -> Tables {
    let mut blocks = [0i32; 256];
    let mut dict: Vec<i32> = vec![0; 8];
    let mut block_builder = [0i32; 33];
    let mut dict_index_temp: i32 = 0;
    for init_pos in 0..INIT.len() {
        let init_value = INIT[init_pos] as usize;
        let selector: i32 = 1i32.wrapping_shl(32 - init_value as u32);
        let builder_value = block_builder[init_value];
        blocks[init_pos] = builder_value;
        let builder_value_bit;
        if builder_value & selector == 0 {
            builder_value_bit = builder_value | selector;
            let mut c = init_value - 1;
            while c > 0 {
                let builder_value2 = block_builder[c];
                if builder_value != builder_value2 {
                    break;
                }
                let selector2: i32 = 1i32.wrapping_shl(32 - c as u32);
                if builder_value2 & selector2 == 0 {
                    block_builder[c] = selector2 | builder_value2;
                } else {
                    block_builder[c] = block_builder[c - 1];
                    break;
                }
                c -= 1;
            }
        } else {
            builder_value_bit = block_builder[init_value - 1];
        }
        block_builder[init_value] = builder_value_bit;
        for slot in block_builder.iter_mut().skip(init_value + 1) {
            if builder_value == *slot {
                *slot = builder_value_bit;
            }
        }
        let mut dict_index: usize = 0;
        for c in 0..init_value {
            let bit = (0x8000_0000u32 >> c) as i32;
            if builder_value & bit == 0 {
                dict_index += 1;
            } else {
                if dict[dict_index] == 0 {
                    dict[dict_index] = dict_index_temp;
                }
                dict_index = dict[dict_index] as usize;
            }
            if dict.len() <= dict_index {
                let n = dict.len() * 2;
                dict.resize(n, 0);
            }
        }
        dict[dict_index] = !(init_pos as i32);
        if dict_index as i32 >= dict_index_temp {
            dict_index_temp = dict_index as i32 + 1;
        }
    }
    Tables { blocks, dictionary: dict }
}

/// `getEncryptedString`: the smart count (`getSmart08_16`: a byte under 128, else a short less 32768), then that
/// many deciphered bytes; "Cabbage" for anything that throws.
pub fn decode(payload: &[u8]) -> String {
    try_decode(payload).unwrap_or_else(|| "Cabbage".to_string())
}

/// [`decode`] up to its catch: none where upstream's body throws a `RuntimeException`.
fn try_decode(payload: &[u8]) -> Option<String> {
    let first = i32::from(*payload.first()?);
    let (count, from) =
        if first < 128 { (first, 1) } else { (((first << 8) | i32::from(*payload.get(1)?)) - 32768, 2) };
    // The count is 0 to 32767: no array of it is too large or negative.
    let mut dest = vec![0u8; count as usize];
    decipher(payload, from, &mut dest)?;
    Some(text(&dest))
}

/// `decryptString` (StringEncryption.java:192-330): bits most significant first, a 1 follows the tree. None where a
/// read runs past `src` or the tree.
fn decipher(src: &[u8], at: usize, dest: &mut [u8]) -> Option<()> {
    if dest.is_empty() {
        return Some(());
    }
    let dictionary = &tables().dictionary;
    let mut node: i32 = 0;
    let mut out = 0;
    let mut i = at;
    loop {
        let b = i32::from(*src.get(i)? as i8);
        for bit in (0..=7).rev() {
            node = if b >> bit & 1 != 0 { *dictionary.get(usize::try_from(node).ok()?)? } else { node + 1 };
            let leaf = *dictionary.get(usize::try_from(node).ok()?)?;
            if leaf < 0 {
                dest[out] = !leaf as u8;
                out += 1;
                if out >= dest.len() {
                    return Some(());
                }
                node = 0;
            }
        }
        i += 1;
    }
}

/// The bits [`encode`] enciphers `message` into, its count left out.
pub fn bit_length(message: &str) -> i32 {
    message.encode_utf16().map(|c| i32::from(INIT[client_byte(c)])).sum()
}

fn out_of_bounds(index: usize) -> Fault {
    Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {MESSAGE_BUFFER}"))
}

/// `writeRSCString`: the smart count of characters (`writeSmart08_16`, a byte under 128, else a short plus 32768),
/// then the enciphered bytes. An error where upstream throws: a line whose cipher outgrows the message buffer, or
/// one of 32768 characters or more.
pub fn encode(message: &str) -> Result<Vec<u8>, Fault> {
    let blocks = &tables().blocks;
    let units: Vec<u16> = message.encode_utf16().collect();
    let n = units.len();
    let mut buf = vec![0u8; MESSAGE_BUFFER];
    let put = |buf: &mut Vec<u8>, at: i32, v: i32| -> Result<(), Fault> {
        match buf.get_mut(at as usize) {
            Some(slot) => {
                *slot = v as u8;
                Ok(())
            }
            None => Err(out_of_bounds(at as usize)),
        }
    };
    let mut enc: i32 = 0;
    let mut bit_off: i32 = 0;
    for unit in units {
        let ch = client_byte(unit);
        let block = blocks[ch];
        let len = i32::from(INIT[ch]);
        let mut byte_off = bit_off >> 3;
        let mut shifter = 7 & bit_off;
        enc &= -shifter >> 31;
        let byte_off2 = byte_off + ((shifter + len - 1) >> 3);
        bit_off += len;
        shifter += 24;
        enc |= ((block as u32) >> shifter) as i32;
        put(&mut buf, byte_off, enc)?;
        if byte_off2 > byte_off {
            byte_off += 1;
            shifter -= 8;
            enc = ((block as u32) >> shifter) as i32;
            put(&mut buf, byte_off, enc)?;
            if byte_off < byte_off2 {
                byte_off += 1;
                shifter -= 8;
                enc = ((block as u32) >> shifter) as i32;
                put(&mut buf, byte_off, enc)?;
                if byte_off2 > byte_off {
                    byte_off += 1;
                    shifter -= 8;
                    enc = ((block as u32) >> shifter) as i32;
                    put(&mut buf, byte_off, enc)?;
                    if byte_off2 > byte_off {
                        shifter -= 8;
                        byte_off += 1;
                        // Java's shift counts take their low five bits.
                        enc = block.wrapping_shl((-shifter) as u32);
                        put(&mut buf, byte_off, enc)?;
                    }
                }
            }
        }
    }
    let enc_len = ((bit_off + 7) >> 3) as usize;
    if n >= 32768 {
        return Err(Fault::new(crate::fault::Kind::Runtime, "java.lang.IllegalArgumentException", None));
    }
    let mut out = Vec::with_capacity(2 + enc_len);
    if n < 128 {
        out.push(n as u8);
    } else {
        out.push(((n + 32768) >> 8) as u8);
        out.push((n + 32768) as u8);
    }
    out.extend_from_slice(&buf[..enc_len]);
    Ok(out)
}

/// `convertMessageToBytes` (StringEncryption.java:335-344): Latin-1 as itself, a Windows-1252 special as 128 on,
/// anything else (and the zero character) as '?'.
pub fn client_byte(c: u16) -> usize {
    if (c == 0 || c >= 0x80) && !(0xa0..=0xff).contains(&c) {
        for (i, s) in SPECIAL.iter().enumerate() {
            if *s != '\u{0}' && *s as u32 == u32::from(c) {
                return 128 + i;
            }
        }
        return b'?' as usize;
    }
    (c & 0xff) as usize
}

/// `getStringFromBytes` (DataConversions.java:365-385): zero bytes dropped, 128-159 mapped, '?' for a gap.
fn text(src: &[u8]) -> String {
    let mut s = String::with_capacity(src.len());
    for value in src {
        let c = *value;
        if c == 0 {
            continue;
        }
        s.push(client_char(c));
    }
    s
}

/// The char a client's byte stands for: 128-159 mapped, '?' for a gap (DataConversions.java:365-385).
pub fn client_char(b: u8) -> char {
    if (128..160).contains(&b) {
        let m = SPECIAL[b as usize - 128];
        return if m == '\u{0}' { '?' } else { m };
    }
    b as char
}
