//! Raw deflate streams, inflated as zlib inflates them for `java.util.zip.Inflater`: `inflate.c` and `inftrees.c` of
//! zlib 1.3.1 without the fast path, which decodes the same symbols in the same order. Bits are taken from the input
//! in zlib's steps, a byte only when the bits held do not decide what comes next, so a stream that is cut short or
//! damaged stops where zlib stops it, with zlib's message.

/// How an inflation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// The stream's last block ended.
    Finished,
    /// The output reached the limit asked for, and the stream had more to write or no more input to tell.
    Full,
    /// The input ended inside the stream.
    Truncated,
    /// The input is no deflate stream: zlib's message.
    Damaged(&'static str),
}

pub(crate) struct Inflated {
    /// What was written before the end.
    pub out: Vec<u8>,
    /// The bytes of the input the stream took.
    pub consumed: usize,
    pub end: End,
}

/// How a `ZipFile` entry's stream feeds its inflater (`ZipFile.ZipFileInflaterInputStream`).
#[derive(Clone, Copy)]
pub(crate) struct Feed {
    /// The bytes it reads from the file at a time.
    pub buffer: usize,
}

enum Stop {
    NeedInput,
    Full,
    Error(&'static str),
}

/// `inftrees.c`'s `codetype`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CodeType {
    Codes,
    Lens,
    Dists,
}

const MAXBITS: usize = 15;

/// A canonical Huffman code, decoded a bit at a time: which codes `inflate_table` accepts, and what its tables
/// answer for the bits held.
struct Huffman {
    count: [u16; MAXBITS + 1],
    symbol: Vec<u16>,
    /// The longest code's length.
    max: usize,
}

impl Huffman {
    /// `inflate_table`: `Err` where it answers that the lengths are no code.
    fn new(lens: &[u16], kind: CodeType) -> Result<Huffman, ()> {
        let mut count = [0u16; MAXBITS + 1];
        for &len in lens {
            count[len as usize] += 1;
        }
        let max = (1..=MAXBITS).rev().find(|&len| count[len] != 0).unwrap_or(0);
        if max != 0 {
            let mut left: i32 = 1;
            for &of_length in &count[1..] {
                left <<= 1;
                left -= of_length as i32;
                if left < 0 {
                    return Err(());
                }
            }
            if left > 0 && (kind == CodeType::Codes || max != 1) {
                return Err(());
            }
        }
        let mut offs = [0u16; MAXBITS + 1];
        for len in 1..MAXBITS {
            offs[len + 1] = offs[len] + count[len];
        }
        let mut symbol = vec![0u16; lens.len()];
        for (sym, &len) in lens.iter().enumerate() {
            if len != 0 {
                symbol[offs[len as usize] as usize] = sym as u16;
                offs[len as usize] += 1;
            }
        }
        Ok(Huffman { count, symbol, max })
    }

    /// The table entry the low `bits` bits of `hold` reach, once they are enough to reach one: the symbol, or `None`
    /// for the entry of an invalid code, and the bits the entry takes. A code with no symbols, and the unused half
    /// of a code of one one-bit symbol, are invalid entries of one bit.
    fn lookup(&self, hold: u64, bits: u32) -> Option<(Option<u16>, u32)> {
        let mut code: u32 = 0;
        let mut first: u32 = 0;
        let mut index: u32 = 0;
        let longest = self.max.max(1);
        for len in 1..=longest {
            if len as u32 > bits {
                return None;
            }
            code |= ((hold >> (len - 1)) & 1) as u32;
            let count = self.count[len] as u32;
            if code < first + count {
                return Some((Some(self.symbol[(index + code - first) as usize]), len as u32));
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Some((None, longest as u32))
    }
}

/// `inflate.c`'s permutation of the code length codes.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
/// `inftrees.c`'s `lbase` and `lext`, for the length codes 257 to 285.
const LBASE: [u16; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
/// `inftrees.c`'s `dbase` and `dext`, for the distance codes 0 to 29.
const DBASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];
const DEXT: [u32; 30] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

struct Inflater<'a> {
    input: &'a [u8],
    feed: Option<Feed>,
    /// The bytes taken from the input, the feed's extra byte counted.
    pos: usize,
    hold: u64,
    bits: u32,
    out: Vec<u8>,
    limit: Option<usize>,
    /// Once the output is full: where the input the inflater was last given ends. It is called no more, so it sees
    /// no byte past there.
    given_until: Option<usize>,
}

impl Inflater<'_> {
    /// The next byte of input.
    fn next_byte(&mut self) -> Result<u8, Stop> {
        if self.given_until.is_some_and(|end| self.pos >= end) {
            return Err(Stop::Full);
        }
        let b = if self.pos < self.input.len() {
            self.input[self.pos]
        } else if self.feed.is_some() && self.pos == self.input.len() {
            // ZipFileInflaterInputStream.fill gives one zero byte once its file's bytes end.
            0
        } else {
            return Err(Stop::NeedInput);
        };
        self.pos += 1;
        Ok(b)
    }

    /// `PULLBYTE`.
    fn pull_byte(&mut self) -> Result<(), Stop> {
        let b = self.next_byte()?;
        self.hold |= (b as u64) << self.bits;
        self.bits += 8;
        Ok(())
    }

    /// `NEEDBITS`.
    fn need_bits(&mut self, n: u32) -> Result<(), Stop> {
        while self.bits < n {
            self.pull_byte()?;
        }
        Ok(())
    }

    /// `BITS` then `DROPBITS`.
    fn take_bits(&mut self, n: u32) -> u32 {
        let v = (self.hold & ((1u64 << n) - 1)) as u32;
        self.drop_bits(n);
        v
    }

    /// `DROPBITS`.
    fn drop_bits(&mut self, n: u32) {
        self.hold >>= n;
        self.bits -= n;
    }

    /// The entry of `code` the input reaches, a byte pulled while the bits held reach none; not dropped.
    fn peek(&mut self, code: &Huffman) -> Result<(Option<u16>, u32), Stop> {
        loop {
            if let Some(entry) = code.lookup(self.hold, self.bits) {
                return Ok(entry);
            }
            self.pull_byte()?;
        }
    }

    /// A byte of output, when there is room for one.
    fn put(&mut self, b: u8) -> Result<(), Stop> {
        if self.limit == Some(self.out.len()) {
            return Err(Stop::Full);
        }
        self.out.push(b);
        if self.limit == Some(self.out.len()) {
            let end = match self.feed {
                Some(feed) => self.pos.next_multiple_of(feed.buffer).min(self.input.len()),
                None => self.input.len(),
            };
            self.given_until = Some(end);
        }
        Ok(())
    }

    /// `inflate`'s states from `TYPE` to `DONE`, of a stream with no zlib wrapper.
    fn run(&mut self) -> Result<(), Stop> {
        loop {
            self.need_bits(3)?;
            let last = self.take_bits(1) == 1;
            match self.hold & 3 {
                0 => {
                    self.drop_bits(2);
                    self.stored()?;
                }
                1 => {
                    self.drop_bits(2);
                    let mut lens = [8u16; 288];
                    lens[144..256].fill(9);
                    lens[256..280].fill(7);
                    let len = Huffman::new(&lens, CodeType::Lens).expect("the fixed length code");
                    let dist = Huffman::new(&[5u16; 32], CodeType::Dists).expect("the fixed distance code");
                    self.codes(&len, &dist)?;
                }
                2 => {
                    self.drop_bits(2);
                    let (len, dist) = self.table()?;
                    self.codes(&len, &dist)?;
                }
                _ => return Err(Stop::Error("invalid block type")),
            }
            if last {
                return Ok(());
            }
        }
    }

    /// `STORED` and `COPY`.
    fn stored(&mut self) -> Result<(), Stop> {
        self.drop_bits(self.bits & 7);
        self.need_bits(32)?;
        let hold = self.hold as u32;
        if (hold & 0xffff) != ((hold >> 16) ^ 0xffff) {
            return Err(Stop::Error("invalid stored block lengths"));
        }
        self.hold = 0;
        self.bits = 0;
        for _ in 0..hold & 0xffff {
            if self.limit == Some(self.out.len()) {
                return Err(Stop::Full);
            }
            let b = self.next_byte()?;
            self.put(b)?;
        }
        Ok(())
    }

    /// `TABLE`, `LENLENS` and `CODELENS`: a dynamic block's two codes.
    fn table(&mut self) -> Result<(Huffman, Huffman), Stop> {
        self.need_bits(14)?;
        let nlen = self.take_bits(5) as usize + 257;
        let ndist = self.take_bits(5) as usize + 1;
        let ncode = self.take_bits(4) as usize + 4;
        if nlen > 286 || ndist > 30 {
            return Err(Stop::Error("too many length or distance symbols"));
        }
        let mut lens = [0u16; 320];
        for &at in &ORDER[..ncode] {
            self.need_bits(3)?;
            lens[at] = self.take_bits(3) as u16;
        }
        let lencode =
            Huffman::new(&lens[..19], CodeType::Codes).map_err(|()| Stop::Error("invalid code lengths set"))?;
        let mut lens = [0u16; 320];
        let mut have = 0;
        while have < nlen + ndist {
            // An invalid entry's value is zero, and this loop reads only the value.
            let (entry, bits) = self.peek(&lencode)?;
            let val = entry.unwrap_or(0);
            if val < 16 {
                self.drop_bits(bits);
                lens[have] = val;
                have += 1;
                continue;
            }
            let (extra, base) = match val {
                16 => (2, 3),
                17 => (3, 3),
                _ => (7, 11),
            };
            self.need_bits(bits + extra)?;
            self.drop_bits(bits);
            let len = if val == 16 {
                if have == 0 {
                    return Err(Stop::Error("invalid bit length repeat"));
                }
                lens[have - 1]
            } else {
                0
            };
            let copy = base + self.take_bits(extra) as usize;
            if have + copy > nlen + ndist {
                return Err(Stop::Error("invalid bit length repeat"));
            }
            lens[have..have + copy].fill(len);
            have += copy;
        }
        if lens[256] == 0 {
            return Err(Stop::Error("invalid code -- missing end-of-block"));
        }
        let len =
            Huffman::new(&lens[..nlen], CodeType::Lens).map_err(|()| Stop::Error("invalid literal/lengths set"))?;
        let dist = Huffman::new(&lens[nlen..nlen + ndist], CodeType::Dists)
            .map_err(|()| Stop::Error("invalid distances set"))?;
        Ok((len, dist))
    }

    /// `LEN` to `MATCH` and `LIT`: a block's symbols, to its end-of-block.
    fn codes(&mut self, lencode: &Huffman, distcode: &Huffman) -> Result<(), Stop> {
        loop {
            let (entry, bits) = self.peek(lencode)?;
            self.drop_bits(bits);
            let sym = match entry {
                Some(sym) if sym < 256 => {
                    self.put(sym as u8)?;
                    continue;
                }
                Some(256) => return Ok(()),
                // The fixed code's 286 and 287 are no lengths.
                Some(sym) if sym < 286 => sym as usize - 257,
                _ => return Err(Stop::Error("invalid literal/length code")),
            };
            self.need_bits(LEXT[sym])?;
            let length = LBASE[sym] as usize + self.take_bits(LEXT[sym]) as usize;

            let (entry, bits) = self.peek(distcode)?;
            self.drop_bits(bits);
            let sym = match entry {
                // The fixed code's 30 and 31 are no distances.
                Some(sym) if sym < 30 => sym as usize,
                _ => return Err(Stop::Error("invalid distance code")),
            };
            self.need_bits(DEXT[sym])?;
            let offset = DBASE[sym] as usize + self.take_bits(DEXT[sym]) as usize;

            // MATCH leaves for room before it looks at the distance.
            if self.limit == Some(self.out.len()) {
                return Err(Stop::Full);
            }
            if offset > self.out.len() {
                return Err(Stop::Error("invalid distance too far back"));
            }
            for _ in 0..length {
                self.put(self.out[self.out.len() - offset])?;
            }
        }
    }
}

/// Inflates the stream at the start of `input`, to at most `limit` bytes when one is given. With a `feed`, as a
/// `ZipFile` entry's stream feeds its inflater: a buffer of the file's bytes at a time, and one zero byte once they
/// end.
pub(crate) fn inflate(input: &[u8], limit: Option<usize>, feed: Option<Feed>) -> Inflated {
    let mut inflater = Inflater { input, feed, pos: 0, hold: 0, bits: 0, out: Vec::new(), limit, given_until: None };
    let end = match inflater.run() {
        Ok(()) => End::Finished,
        Err(Stop::Full) => End::Full,
        Err(Stop::NeedInput) => End::Truncated,
        Err(Stop::Error(message)) => End::Damaged(message),
    };
    Inflated { out: inflater.out, consumed: inflater.pos.min(input.len()), end }
}
