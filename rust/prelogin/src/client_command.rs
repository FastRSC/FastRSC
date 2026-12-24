//! A command a player types as its family's parser reads it off the frame the client sends, and a game message as its
//! family's generator writes it on a channel (prelogin `ClientCommand`).

use super::channel_frames;
use super::families;
use super::frame_reader::{Framing, Head};

/// The command line a frame of a client of `version` carries after its login, without its `::`; None for any other frame.
pub fn command(version: i32, opcode: i32, payload: &[u8]) -> Option<String> {
    let ops = opcodes(version)?;
    if matches!(version, 38 | 39 | 40 | 69) {
        if opcode != ops.0 {
            return None;
        }
        let line = to_newline(payload);
        if let Some(rest) = line.strip_prefix('/') {
            return Some(rest.to_string());
        }
        return line.strip_prefix("::").map(|s| s.to_string());
    }
    if opcode != ops.0 {
        return None;
    }
    if (233..=235).contains(&version) {
        if payload.is_empty() {
            return None;
        }
        if payload[0] != 0 {
            return Some(String::new());
        }
        let mut s = String::new();
        for &b in &payload[1..] {
            if b == 0 {
                break;
            }
            s.push(signed_char(b));
        }
        return Some(s);
    }
    Some(to_newline(payload))
}

/// SEND_SERVER_MESSAGE of `text` as a game message, the whole frame as the world writes it on a channel to a client of
/// `version`; None for a version of no family.
pub fn server_message(version: i32, text: &str) -> Option<Vec<u8>> {
    let ops = opcodes(version)?;
    let t = text.as_bytes();
    let framing = families::framing(version);
    if framing == Some(Framing::Custom) {
        let n = 3 + 6 + t.len() + 1;
        let mut f = vec![0u8; n];
        f[0] = (n >> 8) as u8;
        f[1] = n as u8;
        f[2] = ops.1 as u8;
        f[9..9 + t.len()].copy_from_slice(t);
        f[n - 1] = b'\n';
        return Some(f);
    }
    let payload: Vec<u8> = if (233..=235).contains(&version) {
        let mut p = vec![0u8; 2 + 1 + t.len() + 1];
        p[3..3 + t.len()].copy_from_slice(t);
        p
    } else {
        t.to_vec()
    };
    let head = if framing == Some(Framing::U16) {
        Head::U16
    } else if payload.len() + 1 < 160 {
        Head::One
    } else {
        Head::Two
    };
    Some(channel_frames::encode(ops.1, &payload, head))
}

fn opcodes(version: i32) -> Option<(i32, i32)> {
    if version > 10000 && version < 20000 {
        return Some((38, 131));
    }
    Some(match version {
        38 | 39 | 40 | 69 => (3, 8),
        115 | 140 | 177 => (7, 8),
        196 => (171, 53),
        197 | 198 => (195, 202),
        199 => (6, 3),
        200 | 201 => (32, 168),
        202 => (90, 48),
        203 => (38, 131),
        233..=235 => (38, 131),
        _ => return None,
    })
}

/// A byte as Java's `(char) b` makes it, its sign extended.
pub fn signed_char(b: u8) -> char {
    char::from_u32((b as i8 as i32 as u32) & 0xFFFF).unwrap_or('\u{FFFD}')
}

fn to_newline(b: &[u8]) -> String {
    let mut s = String::new();
    for &c in b {
        if c == 10 {
            break;
        }
        s.push(signed_char(c));
    }
    s
}
