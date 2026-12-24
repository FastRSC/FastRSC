//! SipHash-2-4 (Aumasson and Bernstein, 2012): two compression rounds per 8-byte block, four finalization rounds, a
//! 64-bit output, under a key of two 64-bit words (the little-endian reading of the 16 key bytes).

/// SipHash-2-4 of `m` under (`k0`, `k1`).
pub fn hash(k0: u64, k1: u64, m: &[u8]) -> u64 {
    let mut s = State::new(k0, k1);
    let len = m.len();
    let end = len & !7;
    for i in (0..end).step_by(8) {
        s.block(le64(m, i));
    }
    let mut last = (len as u64) << 56;
    for i in 0..(len & 7) {
        last |= u64::from(m[end + i]) << (8 * i);
    }
    s.finish(last)
}

pub(crate) fn le64(m: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(m[i..i + 8].try_into().expect("eight bytes"))
}

/// The four state words, after the key and the whole blocks absorbed so far.
#[derive(Clone, Copy, Debug)]
pub(crate) struct State {
    v0: u64,
    v1: u64,
    v2: u64,
    v3: u64,
}

impl State {
    pub(crate) fn new(k0: u64, k1: u64) -> State {
        State {
            v0: 0x736f6d6570736575 ^ k0,
            v1: 0x646f72616e646f6d ^ k1,
            v2: 0x6c7967656e657261 ^ k0,
            v3: 0x7465646279746573 ^ k1,
        }
    }

    pub(crate) fn block(&mut self, m: u64) {
        self.v3 ^= m;
        self.round();
        self.round();
        self.v0 ^= m;
    }

    /// Absorbs the last block (the tail bytes, and the length mod 256 in the top byte), then finalizes.
    pub(crate) fn finish(&mut self, last: u64) -> u64 {
        self.block(last);
        self.v2 ^= 0xFF;
        self.round();
        self.round();
        self.round();
        self.round();
        self.v0 ^ self.v1 ^ self.v2 ^ self.v3
    }

    fn round(&mut self) {
        self.v0 = self.v0.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(13);
        self.v1 ^= self.v0;
        self.v0 = self.v0.rotate_left(32);
        self.v2 = self.v2.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(16);
        self.v3 ^= self.v2;
        self.v0 = self.v0.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(21);
        self.v3 ^= self.v0;
        self.v2 = self.v2.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(17);
        self.v1 ^= self.v2;
        self.v2 = self.v2.rotate_left(32);
    }
}
