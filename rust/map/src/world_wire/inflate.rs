//! Raw inflate as `java.util.zip.Inflater(true)` runs it, which is zlib's `inflate` (`inflate.c`, `inftrees.c`) over
//! all of its input at once: the same bytes out, and for a stream that does not inflate, zlib's message, met at the
//! same point of the stream. zlib reads a code, its extra bits and a match's distance before it asks for room to write
//! them, and checks a distance against what it has written only when it has room; it reads whole bytes only as the
//! bits it needs reach them, so running out of input is a matter of bits.

/// Why inflating stopped before the stream's last block ended.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// zlib's message for a stream that does not inflate.
    Data(&'static str),
    /// The input ran out.
    Input,
    /// The output reached its limit with more to write.
    Output,
}

/// `input` inflated, at most `limit` bytes, and whether every byte of the input was read (the last block ends in its
/// last byte); else why it stopped and how many bytes it had written.
pub(super) fn inflate(input: &[u8], limit: usize) -> Result<(Vec<u8>, bool), (Stop, usize)> {
    let mut s = State { bits: Bits { input, pos: 0 }, out: Vec::new(), limit };
    match s.blocks() {
        Ok(()) => {
            let all = s.bits.pos.div_ceil(8) >= input.len();
            Ok((s.out, all))
        }
        Err(stop) => Err((stop, s.out.len())),
    }
}

/// The input read a bit at a time, from each byte's low bit up.
struct Bits<'a> {
    input: &'a [u8],
    /// Bits read so far.
    pos: usize,
}

impl Bits<'_> {
    /// Whether `n` more bits are there to read (zlib's `NEEDBITS`).
    fn need(&self, n: usize) -> Result<(), Stop> {
        if self.pos + n > self.input.len() * 8 { Err(Stop::Input) } else { Ok(()) }
    }

    /// The next `n` bits, the first the lowest.
    fn bits(&mut self, n: usize) -> Result<u32, Stop> {
        self.need(n)?;
        let mut v = 0u32;
        for i in 0..n {
            let p = self.pos + i;
            v |= u32::from(self.input[p >> 3] >> (p & 7) & 1) << i;
        }
        self.pos += n;
        Ok(v)
    }

    /// Skips to the next whole byte (`BYTEBITS`).
    fn align(&mut self) {
        self.pos = self.pos.div_ceil(8) * 8;
    }
}

const MAXBITS: usize = 15;

/// `inflate_table`'s kinds of code: the code lengths' code, the literals and lengths', the distances'.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Codes,
    Lens,
    Dists,
}

/// A canonical Huffman code: how many codes of each length, and the symbols in code order.
struct Huffman {
    count: [u16; MAXBITS + 1],
    symbol: Vec<u16>,
    /// The longest code's length; 0 for a code of no symbols.
    max: usize,
}

impl Huffman {
    /// The code of `lengths`, refused as `inflate_table` refuses one: over-subscribed, or incomplete unless it is a
    /// literal or distance code of one code one bit long. A code of no symbols is taken.
    fn new(lengths: &[u8], kind: Kind) -> Option<Huffman> {
        let mut count = [0u16; MAXBITS + 1];
        for &l in lengths {
            count[l as usize] += 1;
        }
        let max = (1..=MAXBITS).rev().find(|&l| count[l] != 0).unwrap_or(0);
        if max == 0 {
            return Some(Huffman { count, symbol: Vec::new(), max: 0 });
        }
        let mut left: i32 = 1;
        for &c in &count[1..] {
            left <<= 1;
            left -= i32::from(c);
            if left < 0 {
                return None;
            }
        }
        if left > 0 && (kind == Kind::Codes || max != 1) {
            return None;
        }
        let mut offs = [0u16; MAXBITS + 2];
        for len in 1..=MAXBITS {
            offs[len + 1] = offs[len] + count[len];
        }
        let mut symbol = vec![0u16; usize::from(offs[MAXBITS + 1])];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[usize::from(offs[l as usize])] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Some(Huffman { count, symbol, max })
    }

    /// The next symbol; none for a code this one does not hold. zlib's table of a code of no symbols answers every
    /// one-bit code with no symbol, and its incomplete one-bit code answers the bit it lacks after that bit.
    fn decode(&self, bits: &mut Bits<'_>) -> Result<Option<u16>, Stop> {
        if self.max == 0 {
            bits.bits(1)?;
            return Ok(None);
        }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..=self.max {
            code |= bits.bits(1)? as i32;
            let count = i32::from(self.count[len]);
            if code - count < first {
                return Ok(Some(self.symbol[(index + code - first) as usize]));
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Ok(None)
    }
}

const LBASE: [u16; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];
const DEXT: [u8; 30] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
/// The order the code lengths' code lengths come in.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

struct State<'a> {
    bits: Bits<'a>,
    out: Vec<u8>,
    limit: usize,
}

impl State<'_> {
    /// Blocks until the last one ends (zlib's `TYPE` state).
    fn blocks(&mut self) -> Result<(), Stop> {
        loop {
            self.bits.need(3)?;
            let last = self.bits.bits(1)? == 1;
            match self.bits.bits(2)? {
                0 => self.stored()?,
                1 => {
                    let mut lengths = [0u8; 288];
                    lengths[..144].fill(8);
                    lengths[144..256].fill(9);
                    lengths[256..280].fill(7);
                    lengths[280..].fill(8);
                    let lencode = Huffman::new(&lengths, Kind::Lens).expect("the fixed code");
                    let distcode = Huffman::new(&[5; 32], Kind::Dists).expect("the fixed code");
                    self.codes(&lencode, &distcode)?;
                }
                2 => {
                    let (lencode, distcode) = self.dynamic()?;
                    self.codes(&lencode, &distcode)?;
                }
                _ => return Err(Stop::Data("invalid block type")),
            }
            if last {
                return Ok(());
            }
        }
    }

    fn stored(&mut self) -> Result<(), Stop> {
        self.bits.align();
        self.bits.need(32)?;
        let len = self.bits.bits(16)?;
        let nlen = self.bits.bits(16)?;
        if len != nlen ^ 0xffff {
            return Err(Stop::Data("invalid stored block lengths"));
        }
        for _ in 0..len {
            let at = self.bits.pos >> 3;
            if at >= self.bits.input.len() {
                return Err(Stop::Input);
            }
            self.room()?;
            self.out.push(self.bits.input[at]);
            self.bits.pos += 8;
        }
        Ok(())
    }

    /// A dynamic block's codes (zlib's `TABLE`, `LENLENS` and `CODELENS` states).
    fn dynamic(&mut self) -> Result<(Huffman, Huffman), Stop> {
        self.bits.need(14)?;
        let nlen = self.bits.bits(5)? as usize + 257;
        let ndist = self.bits.bits(5)? as usize + 1;
        let ncode = self.bits.bits(4)? as usize + 4;
        if nlen > 286 || ndist > 30 {
            return Err(Stop::Data("too many length or distance symbols"));
        }
        let mut lens = [0u8; 19];
        for &at in &ORDER[..ncode] {
            lens[at] = self.bits.bits(3)? as u8;
        }
        let Some(codes) = Huffman::new(&lens, Kind::Codes) else {
            return Err(Stop::Data("invalid code lengths set"));
        };
        let mut lengths = vec![0u8; nlen + ndist];
        let mut have = 0;
        while have < nlen + ndist {
            let sym = codes.decode(&mut self.bits)?.unwrap_or(0);
            if sym < 16 {
                lengths[have] = sym as u8;
                have += 1;
                continue;
            }
            let (len, copy) = match sym {
                16 => {
                    let rep = self.bits.bits(2)? as usize;
                    if have == 0 {
                        return Err(Stop::Data("invalid bit length repeat"));
                    }
                    (lengths[have - 1], 3 + rep)
                }
                17 => (0, 3 + self.bits.bits(3)? as usize),
                _ => (0, 11 + self.bits.bits(7)? as usize),
            };
            if have + copy > nlen + ndist {
                return Err(Stop::Data("invalid bit length repeat"));
            }
            lengths[have..have + copy].fill(len);
            have += copy;
        }
        if lengths[256] == 0 {
            return Err(Stop::Data("invalid code -- missing end-of-block"));
        }
        let Some(lencode) = Huffman::new(&lengths[..nlen], Kind::Lens) else {
            return Err(Stop::Data("invalid literal/lengths set"));
        };
        let Some(distcode) = Huffman::new(&lengths[nlen..], Kind::Dists) else {
            return Err(Stop::Data("invalid distances set"));
        };
        Ok((lencode, distcode))
    }

    /// A Huffman block's codes until its end (zlib's `LEN` to `MATCH` states).
    fn codes(&mut self, lencode: &Huffman, distcode: &Huffman) -> Result<(), Stop> {
        loop {
            let Some(sym) = lencode.decode(&mut self.bits)? else {
                return Err(Stop::Data("invalid literal/length code"));
            };
            let sym = usize::from(sym);
            if sym < 256 {
                self.room()?;
                self.out.push(sym as u8);
                continue;
            }
            if sym == 256 {
                return Ok(());
            }
            let sym = sym - 257;
            if sym >= LBASE.len() {
                return Err(Stop::Data("invalid literal/length code"));
            }
            let len = usize::from(LBASE[sym]) + self.bits.bits(usize::from(LEXT[sym]))? as usize;
            let dsym = match distcode.decode(&mut self.bits)? {
                Some(d) if usize::from(d) < DBASE.len() => usize::from(d),
                _ => return Err(Stop::Data("invalid distance code")),
            };
            let dist = usize::from(DBASE[dsym]) + self.bits.bits(usize::from(DEXT[dsym]))? as usize;
            self.room()?;
            if dist > self.out.len() {
                return Err(Stop::Data("invalid distance too far back"));
            }
            for _ in 0..len {
                self.room()?;
                self.out.push(self.out[self.out.len() - dist]);
            }
        }
    }

    /// Room for one more byte.
    fn room(&self) -> Result<(), Stop> {
        if self.out.len() >= self.limit { Err(Stop::Output) } else { Ok(()) }
    }
}
