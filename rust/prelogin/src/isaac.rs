//! `Isaac` (prelogin `fastrsc.server.protocol.Isaac`): Bob Jenkins' ISAAC as the authentic clients seed it, four keys and
//! the rest zero, then the two-pass init. An opcode spends one value, added on the way out and taken off on the way in.

const SIZE: usize = 256;
const MASK: u32 = ((SIZE as u32) - 1) << 2;
const RATIO: u32 = 0x9e37_79b9;

#[derive(Clone)]
pub struct Isaac {
    results: [u32; SIZE],
    memory: [u32; SIZE],
    count: i32,
    a: u32,
    b: u32,
    c: u32,
}

impl Isaac {
    pub fn new(keys: &[i32]) -> Isaac {
        let mut i = Isaac { results: [0; SIZE], memory: [0; SIZE], count: 0, a: 0, b: 0, c: 0 };
        for (n, k) in keys.iter().enumerate() {
            i.results[n] = *k as u32;
        }
        i.init();
        i
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> i32 {
        let was = self.count;
        self.count -= 1;
        if was == 0 {
            self.isaac();
            self.count = SIZE as i32 - 1;
        }
        self.results[self.count as usize] as i32
    }

    pub fn encode(&mut self, opcode: i32) -> i32 {
        opcode.wrapping_add(self.next()) & 0xFF
    }

    pub fn decode(&mut self, opcode: i32) -> i32 {
        opcode.wrapping_sub(self.next()) & 0xFF
    }

    fn isaac(&mut self) {
        self.c = self.c.wrapping_add(1);
        self.b = self.b.wrapping_add(self.c);
        for i in 0..SIZE {
            let x = self.memory[i];
            match i & 3 {
                0 => self.a ^= self.a << 13,
                1 => self.a ^= self.a >> 6,
                2 => self.a ^= self.a << 2,
                _ => self.a ^= self.a >> 16,
            }
            self.a = self.a.wrapping_add(self.memory[(i + SIZE / 2) & (SIZE - 1)]);
            let y = self.memory[((x & MASK) >> 2) as usize].wrapping_add(self.a).wrapping_add(self.b);
            self.memory[i] = y;
            self.b = self.memory[(((y >> 8) & MASK) >> 2) as usize].wrapping_add(x);
            self.results[i] = self.b;
        }
    }

    fn init(&mut self) {
        let mut s = [RATIO; 8];
        for _ in 0..4 {
            mix(&mut s);
        }
        for pass in 0..2 {
            let mut i = 0;
            while i < SIZE {
                for (k, sk) in s.iter_mut().enumerate() {
                    let v = if pass == 0 { self.results[i + k] } else { self.memory[i + k] };
                    *sk = sk.wrapping_add(v);
                }
                mix(&mut s);
                self.memory[i..i + 8].copy_from_slice(&s);
                i += 8;
            }
        }
        self.isaac();
        self.count = SIZE as i32;
    }
}

fn mix(s: &mut [u32; 8]) {
    s[0] ^= s[1] << 11;
    s[3] = s[3].wrapping_add(s[0]);
    s[1] = s[1].wrapping_add(s[2]);
    s[1] ^= s[2] >> 2;
    s[4] = s[4].wrapping_add(s[1]);
    s[2] = s[2].wrapping_add(s[3]);
    s[2] ^= s[3] << 8;
    s[5] = s[5].wrapping_add(s[2]);
    s[3] = s[3].wrapping_add(s[4]);
    s[3] ^= s[4] >> 16;
    s[6] = s[6].wrapping_add(s[3]);
    s[4] = s[4].wrapping_add(s[5]);
    s[4] ^= s[5] << 10;
    s[7] = s[7].wrapping_add(s[4]);
    s[5] = s[5].wrapping_add(s[6]);
    s[5] ^= s[6] >> 4;
    s[0] = s[0].wrapping_add(s[5]);
    s[6] = s[6].wrapping_add(s[7]);
    s[6] ^= s[7] << 8;
    s[1] = s[1].wrapping_add(s[6]);
    s[7] = s[7].wrapping_add(s[0]);
    s[7] ^= s[0] >> 9;
    s[2] = s[2].wrapping_add(s[7]);
    s[0] = s[0].wrapping_add(s[1]);
}
