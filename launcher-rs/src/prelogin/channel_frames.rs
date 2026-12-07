//! A client's frames as they cross between its socket and its channel of a bot link after its login (prelogin
//! `ChannelFrames`): each whole, and an ISAAC family's opcodes ciphered toward the client alone.

use super::frame_reader::{Framing, Head};
use super::isaac::Isaac;
use num_bigint::BigUint;

/// A frame the client sent, as the channel carries it: the shape it came in, its opcode as the reader decoded it.
pub fn encode(opcode: i32, payload: &[u8], head: Head) -> Vec<u8> {
    let n = payload.len();
    match head {
        Head::One => {
            let mut f = vec![0u8; n + 2];
            f[0] = (n + 1) as u8;
            if n == 0 {
                f[1] = opcode as u8;
                return f;
            }
            f[1] = payload[n - 1];
            f[2] = opcode as u8;
            f[3..3 + n - 1].copy_from_slice(&payload[..n - 1]);
            f
        }
        Head::Two => {
            let mut f = vec![0u8; n + 3];
            f[0] = ((n + 1) / 256 + 160) as u8;
            f[1] = (n + 1) as u8;
            f[2] = opcode as u8;
            f[3..].copy_from_slice(payload);
            f
        }
        Head::U16 => {
            let mut f = vec![0u8; n + 3];
            f[0] = ((n + 1) >> 8) as u8;
            f[1] = (n + 1) as u8;
            f[2] = opcode as u8;
            f[3..].copy_from_slice(payload);
            f
        }
    }
}

/// The custom family's configs frame's opcode.
pub const CONFIGS: u8 = 19;

/// The world's frames for a client of one family, cut whole from a channel's bytes as they come.
pub struct Outbound {
    framing: Framing,
    cipher: Option<Isaac>,
    key: Option<(BigUint, BigUint)>,
    pending: Vec<u8>,
    injected: Vec<Vec<u8>>,
}

impl Outbound {
    pub fn new(framing: Framing, cipher: Option<Isaac>, key: Option<(BigUint, BigUint)>) -> Outbound {
        Outbound { framing, cipher, key, pending: Vec::new(), injected: Vec::new() }
    }

    /// The world's bytes, each frame they complete handed to `out` in order, and after the first any frame injected while
    /// one was part-way in.
    /// Err where a configs frame cannot take the key, which ends the link as a frame it cannot read would.
    pub fn feed(&mut self, b: &[u8], out: &mut dyn FnMut(Vec<u8>)) -> Result<(), String> {
        self.pending.extend_from_slice(b);
        let mut at = 0usize;
        loop {
            let size = self.size(at);
            if size < 0 || (self.pending.len() - at) < size as usize {
                break;
            }
            let size = size as usize;
            let mut f = self.pending[at..at + size].to_vec();
            if let Some((e, n)) = &self.key {
                if self.framing == Framing::Custom && size > 2 && f[2] == CONFIGS {
                    f = with_key(&f, e, n)?;
                }
            }
            let f = self.cipher(f);
            out(f);
            at += size;
            for i in std::mem::take(&mut self.injected) {
                let i = self.cipher(i);
                out(i);
            }
        }
        self.pending.drain(..at);
        if self.pending.is_empty() && self.pending.capacity() > 4096 {
            self.pending = Vec::new();
        }
        Ok(())
    }

    /// A frame of the launcher's own, whole and in the clear as the world would send it, handed to `out` at once when
    /// none is part-way in, else right after that one.
    pub fn inject(&mut self, frame: &[u8], out: &mut dyn FnMut(Vec<u8>)) {
        if self.pending.is_empty() {
            let f = self.cipher(frame.to_vec());
            out(f);
        } else {
            self.injected.push(frame.to_vec());
        }
    }

    fn cipher(&mut self, mut f: Vec<u8>) -> Vec<u8> {
        if let Some(c) = self.cipher.as_mut() {
            if f.len() > 1 {
                // A two-byte head of length 0 carries no opcode: it goes as it came, no value spent.
                let op = if f[0] == 1 { 1 } else { 2 };
                if let Some(b) = f.get_mut(op) {
                    *b = c.encode(*b as i32) as u8;
                }
            }
        }
        f
    }

    /// A frame cut part-way by a lost link: dropped, as the next starts a frame.
    pub fn discard_partial(&mut self) {
        self.pending.clear();
    }

    fn size(&self, at: usize) -> i64 {
        let b = &self.pending;
        let left = b.len() - at;
        match self.framing {
            Framing::Custom | Framing::U16 => {
                if left < 2 {
                    return -1;
                }
                let length = (b[at] as i64) << 8 | b[at + 1] as i64;
                if self.framing == Framing::Custom { std::cmp::max(length, 2) } else { length + 2 }
            }
            _ => {
                if left < 1 {
                    return -1;
                }
                let first = b[at] as i64;
                if first < 160 {
                    return first + 1;
                }
                if left < 2 {
                    return -1;
                }
                (first - 160) * 256 + b[at + 1] as i64 + 2
            }
        }
    }
}

/// The custom configs frame with the RSA key it ends with made `e` and `n`; Err for a frame that is not one.
pub fn with_key(frame: &[u8], e: &BigUint, n: &BigUint) -> Result<Vec<u8>, String> {
    if frame.len() < 2 {
        return Err("not a configs frame".into());
    }
    let end = frame.len() - 2;
    if end < 4 || frame[end - 1] != b'\n' {
        return Err("not a configs frame".into());
    }
    let modulus_start = digits_back(frame, end - 1)?;
    if modulus_start < 1 || frame[modulus_start - 1] != b'\n' {
        return Err("a configs frame with no modulus".into());
    }
    let exponent_start = digits_back(frame, modulus_start - 1)?;
    let mut out = Vec::with_capacity(frame.len() + 64);
    out.extend_from_slice(&frame[..exponent_start]);
    out.extend_from_slice(format!("{}\n{}\n", e, n).as_bytes());
    out.extend_from_slice(&frame[end..end + 2]);
    let len = out.len();
    out[0] = (len >> 8) as u8;
    out[1] = len as u8;
    Ok(out)
}

fn digits_back(b: &[u8], end: usize) -> Result<usize, String> {
    let mut i = end;
    while i > 3 && b[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i == end {
        return Err("a configs frame with no key".into());
    }
    Ok(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_isaac_familys_frame_of_no_opcode_goes_as_it_came() {
        // Found by the channel_frames fuzz target: a two-byte head of length 0 ciphered at an index past its end.
        let mut o = Outbound::new(Framing::Isaac, Some(Isaac::new(&[1, 2, 3, 4])), None);
        let mut out = Vec::new();
        o.feed(&[0xA0, 0x00, 0x01, 0x07], &mut |f| out.push(f)).unwrap();
        let mut c = Isaac::new(&[1, 2, 3, 4]);
        assert_eq!(out, vec![vec![0xA0, 0x00], vec![0x01, c.encode(0x07) as u8]]);
    }
}
