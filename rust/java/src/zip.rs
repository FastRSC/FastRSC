//! `java.util.zip`'s `Deflater` and `CRC32` as the JDK computes them: its own copy of zlib (1.3.2 in JDK 27, its
//! `deflate.c` and `trees.c` translated here and cited at that version), so a stream deflated here is the JDK's byte
//! for byte. `Deflater` at a level of 4 to 9, which zlib serves with `deflate_slow`, its window of 32 KiB, its memory
//! level of 8 and its default strategy, as `new Deflater(level)` asks for them; `tests/zip.rs` holds the two to the
//! same bytes.
//!
//! This is an altered version of zlib's deflate, not the original software, under zlib's licence:
//!
//! (C) 1995-2026 Jean-loup Gailly and Mark Adler
//!
//! This software is provided 'as-is', without any express or implied warranty. In no event will the authors be held
//! liable for any damages arising from the use of this software.
//!
//! Permission is granted to anyone to use this software for any purpose, including commercial applications, and to
//! alter it and redistribute it freely, subject to the following restrictions:
//!
//! 1. The origin of this software must not be misrepresented; you must not claim that you wrote the original
//!    software. If you use this software in a product, an acknowledgment in the product documentation would be
//!    appreciated but is not required.
//! 2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the original
//!    software.
//! 3. This notice may not be removed or altered from any source distribution.

/// `new Deflater(level)`, `setInput(input)`, `finish()`, then `deflate` until `finished()`: a zlib stream, its header,
/// the deflated input and the input's Adler-32. A level outside 4 to 9 panics.
pub fn deflate(level: i32, input: &[u8]) -> Vec<u8> {
    let config = match level {
        4 => Config { good: 4, lazy: 4, nice: 16, chain: 16 },
        5 => Config { good: 8, lazy: 16, nice: 32, chain: 32 },
        6 => Config { good: 8, lazy: 16, nice: 128, chain: 128 },
        7 => Config { good: 8, lazy: 32, nice: 128, chain: 256 },
        8 => Config { good: 32, lazy: 128, nice: 258, chain: 1024 },
        9 => Config { good: 32, lazy: 258, nice: 258, chain: 4096 },
        _ => panic!("deflate: level {level} is not one of 4 to 9"),
    };
    let mut s = State::new(input, config);
    // deflate.c:1033-1046: the method and window, the level's flags, then the check that makes the two a multiple
    // of 31.
    let flags = match level {
        ..2 => 0,
        2..6 => 1,
        6 => 2,
        _ => 3,
    };
    let mut header: u32 = ((8 + ((W_BITS - 8) << 4)) << 8) | (flags << 6);
    header += 31 - (header % 31);
    s.bits.out.extend_from_slice(&(header as u16).to_be_bytes());
    s.deflate_slow();
    s.bits.out.extend_from_slice(&adler32(1, input).to_be_bytes());
    s.bits.out
}

/// A `GZIPOutputStream` whose `Deflater` is set to `level` (4 to 9) before anything is written, the whole of `input`
/// written and the stream closed: its fixed header (no flags, no time, an unknown OS), the raw deflate of `input`, its
/// CRC-32 and its length, little-endian. Setting the level before the first write gives the stream that level from
/// its start (zlib's `deflateParams` with nothing deflated yet).
pub fn gzip(level: i32, input: &[u8]) -> Vec<u8> {
    let zlib = deflate(level, input);
    let raw = &zlib[2..zlib.len() - 4];
    let mut out = Vec::with_capacity(raw.len() + 18);
    out.extend_from_slice(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff]);
    out.extend_from_slice(raw);
    out.extend_from_slice(&crc32(0, input).to_le_bytes());
    out.extend_from_slice(&(input.len() as u32).to_le_bytes());
    out
}

/// `CRC32.update` from `crc`, `getValue`'s value before it: 0 for a new one.
pub fn crc32(crc: u32, bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0u32; 256];
        let mut n = 0;
        while n < 256 {
            let mut c = n as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                k += 1;
            }
            t[n] = c;
            n += 1;
        }
        t
    };
    let mut c = !crc;
    for &b in bytes {
        c = TABLE[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

/// `Adler32.update` from `adler`: 1 for a new one.
pub fn adler32(adler: u32, bytes: &[u8]) -> u32 {
    const BASE: u32 = 65521;
    let (mut a, mut b) = (adler & 0xffff, adler >> 16);
    for chunk in bytes.chunks(5552) {
        for &x in chunk {
            a += u32::from(x);
            b += a;
        }
        a %= BASE;
        b %= BASE;
    }
    (b << 16) | a
}

const W_BITS: u32 = 15;
const W_SIZE: usize = 1 << W_BITS;
const W_MASK: usize = W_SIZE - 1;
/// The memory level of 8: hash bits `8 + 7`, and `1 << (8 + 6)` symbols a block (deflate.c:453, :464).
const HASH_BITS: u32 = 15;
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MASK: u32 = HASH_SIZE as u32 - 1;
const HASH_SHIFT: u32 = HASH_BITS.div_ceil(MIN_MATCH as u32);
const LIT_BUFSIZE: usize = 1 << 14;
const SYM_END: usize = LIT_BUFSIZE - 1;
const WINDOW_SIZE: usize = 2 * W_SIZE;

const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const MIN_LOOKAHEAD: usize = MAX_MATCH + MIN_MATCH + 1;
const MAX_DIST: usize = W_SIZE - MIN_LOOKAHEAD;
const WIN_INIT: usize = MAX_MATCH;
const TOO_FAR: usize = 4096;

const LENGTH_CODES: usize = 29;
const LITERALS: usize = 256;
const L_CODES: usize = LITERALS + 1 + LENGTH_CODES;
const D_CODES: usize = 30;
const BL_CODES: usize = 19;
const HEAP_SIZE: usize = 2 * L_CODES + 1;
const MAX_BITS: usize = 15;
const MAX_BL_BITS: usize = 7;
const END_BLOCK: usize = 256;
const REP_3_6: usize = 16;
const REPZ_3_10: usize = 17;
const REPZ_11_138: usize = 18;

const EXTRA_LBITS: [i32; LENGTH_CODES] =
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const EXTRA_DBITS: [i32; D_CODES] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const EXTRA_BLBITS: [i32; BL_CODES] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];
const BL_ORDER: [usize; BL_CODES] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

#[derive(Clone, Copy)]
struct Config {
    good: usize,
    lazy: usize,
    nice: usize,
    chain: u32,
}

/// zlib's `ct_data`: `fc` is a node's frequency and then its code, `dl` its parent and then its bit length, the two
/// unions zlib overlays.
#[derive(Clone, Copy, Default)]
struct Ct {
    fc: u16,
    dl: u16,
}

/// `tr_static_init`'s tables (trees.c:295).
struct Tables {
    static_ltree: [Ct; L_CODES + 2],
    static_dtree: [Ct; D_CODES],
    dist_code: [u8; 512],
    length_code: [u8; MAX_MATCH - MIN_MATCH + 1],
    base_length: [i32; LENGTH_CODES],
    base_dist: [i32; D_CODES],
}

impl Tables {
    fn new() -> Tables {
        let mut t = Tables {
            static_ltree: [Ct::default(); L_CODES + 2],
            static_dtree: [Ct::default(); D_CODES],
            dist_code: [0; 512],
            length_code: [0; MAX_MATCH - MIN_MATCH + 1],
            base_length: [0; LENGTH_CODES],
            base_dist: [0; D_CODES],
        };
        let mut length = 0usize;
        let mut code = 0usize;
        while code < LENGTH_CODES - 1 {
            t.base_length[code] = length as i32;
            for _ in 0..(1 << EXTRA_LBITS[code]) {
                t.length_code[length] = code as u8;
                length += 1;
            }
            code += 1;
        }
        // trees.c:330: length 255 (match length 258) has code 28 of its own.
        t.length_code[length - 1] = code as u8;
        let mut dist = 0usize;
        code = 0;
        while code < 16 {
            t.base_dist[code] = dist as i32;
            for _ in 0..(1 << EXTRA_DBITS[code]) {
                t.dist_code[dist] = code as u8;
                dist += 1;
            }
            code += 1;
        }
        dist >>= 7;
        while code < D_CODES {
            t.base_dist[code] = (dist << 7) as i32;
            for _ in 0..(1 << (EXTRA_DBITS[code] - 7)) {
                t.dist_code[256 + dist] = code as u8;
                dist += 1;
            }
            code += 1;
        }
        let mut bl_count = [0u16; MAX_BITS + 1];
        for (n, ct) in t.static_ltree.iter_mut().enumerate() {
            let len = match n {
                0..=143 => 8,
                144..=255 => 9,
                256..=279 => 7,
                _ => 8,
            };
            ct.dl = len;
            bl_count[len as usize] += 1;
        }
        gen_codes(&mut t.static_ltree, L_CODES + 1, &bl_count);
        for (n, ct) in t.static_dtree.iter_mut().enumerate() {
            ct.dl = 5;
            ct.fc = bi_reverse(n as u32, 5) as u16;
        }
        t
    }

    fn d_code(&self, dist: usize) -> usize {
        usize::from(if dist < 256 { self.dist_code[dist] } else { self.dist_code[256 + (dist >> 7)] })
    }
}

/// A tree's `static_tree_desc` (trees.c:117).
struct StaticDesc<'a> {
    stree: Option<&'a [Ct]>,
    extra: &'a [i32],
    extra_base: usize,
    elems: usize,
    max_length: usize,
}

/// The pending output and its bit buffer: `bi_buf` holds up to 16 bits, flushed two bytes at a time (trees.c:274).
struct Bits {
    out: Vec<u8>,
    bi_buf: u16,
    bi_valid: i32,
}

impl Bits {
    /// `send_bits` (trees.c:274). The buffer may hold 16 bits after a send, so the value is shifted as C's `int`.
    fn send_bits(&mut self, value: i32, length: i32) {
        let shifted = (u32::from(value as u16) << self.bi_valid) as u16;
        if self.bi_valid > 16 - length {
            self.bi_buf |= shifted;
            self.put_short(self.bi_buf);
            self.bi_buf = (value as u16) >> (16 - self.bi_valid);
            self.bi_valid += length - 16;
        } else {
            self.bi_buf |= shifted;
            self.bi_valid += length;
        }
    }

    fn send_code(&mut self, c: usize, tree: &[Ct]) {
        self.send_bits(i32::from(tree[c].fc), i32::from(tree[c].dl));
    }

    fn put_short(&mut self, w: u16) {
        self.out.extend_from_slice(&w.to_le_bytes());
    }

    fn bi_windup(&mut self) {
        if self.bi_valid > 8 {
            self.put_short(self.bi_buf);
        } else if self.bi_valid > 0 {
            self.out.push(self.bi_buf as u8);
        }
        self.bi_buf = 0;
        self.bi_valid = 0;
    }
}

/// What `build_tree` works in, apart from the tree (`deflate_state`'s heap, depth, `bl_count` and lengths).
struct Heap {
    heap: [i32; HEAP_SIZE],
    heap_len: usize,
    heap_max: usize,
    depth: [u8; HEAP_SIZE],
    bl_count: [u16; MAX_BITS + 1],
    opt_len: u64,
    static_len: u64,
}

struct State<'a> {
    input: &'a [u8],
    next_in: usize,
    config: Config,
    window: Vec<u8>,
    prev: Vec<u16>,
    head: Vec<u16>,
    high_water: usize,
    ins_h: u32,
    strstart: usize,
    block_start: i64,
    lookahead: usize,
    insert: usize,
    match_length: usize,
    prev_length: usize,
    match_available: bool,
    match_start: usize,
    prev_match: usize,
    /// The block's symbols: a distance, none for a literal, and the literal or the length less 3.
    syms: Vec<(u16, u8)>,
    dyn_ltree: [Ct; HEAP_SIZE],
    dyn_dtree: [Ct; 2 * D_CODES + 1],
    bl_tree: [Ct; 2 * BL_CODES + 1],
    l_max_code: usize,
    d_max_code: usize,
    h: Heap,
    bits: Bits,
    t: Tables,
}

impl<'a> State<'a> {
    fn new(input: &'a [u8], config: Config) -> State<'a> {
        let mut s = State {
            input,
            next_in: 0,
            config,
            window: vec![0; WINDOW_SIZE],
            prev: vec![0; W_SIZE],
            head: vec![0; HASH_SIZE],
            high_water: 0,
            ins_h: 0,
            strstart: 0,
            block_start: 0,
            lookahead: 0,
            insert: 0,
            match_length: MIN_MATCH - 1,
            prev_length: MIN_MATCH - 1,
            match_available: false,
            match_start: 0,
            prev_match: 0,
            syms: Vec::with_capacity(SYM_END),
            dyn_ltree: [Ct::default(); HEAP_SIZE],
            dyn_dtree: [Ct::default(); 2 * D_CODES + 1],
            bl_tree: [Ct::default(); 2 * BL_CODES + 1],
            l_max_code: 0,
            d_max_code: 0,
            h: Heap {
                heap: [0; HEAP_SIZE],
                heap_len: 0,
                heap_max: 0,
                depth: [0; HEAP_SIZE],
                bl_count: [0; MAX_BITS + 1],
                opt_len: 0,
                static_len: 0,
            },
            bits: Bits { out: Vec::new(), bi_buf: 0, bi_valid: 0 },
            t: Tables::new(),
        };
        s.init_block();
        s
    }

    fn update_hash(&mut self, c: u8) {
        self.ins_h = ((self.ins_h << HASH_SHIFT) ^ u32::from(c)) & HASH_MASK;
    }

    /// `INSERT_STRING` (deflate.c:160): the chain's head before `at` joined it.
    fn insert_string(&mut self, at: usize) -> usize {
        self.update_hash(self.window[at + MIN_MATCH - 1]);
        let head = self.head[self.ins_h as usize];
        self.prev[at & W_MASK] = head;
        self.head[self.ins_h as usize] = at as u16;
        usize::from(head)
    }

    /// `slide_hash` (deflate.c:187).
    fn slide_hash(&mut self) {
        for p in self.head.iter_mut().chain(self.prev.iter_mut()) {
            *p = if usize::from(*p) >= W_SIZE { *p - W_SIZE as u16 } else { 0 };
        }
    }

    /// `fill_window` (deflate.c:252).
    fn fill_window(&mut self) {
        loop {
            let mut more = WINDOW_SIZE - self.lookahead - self.strstart;
            if self.strstart >= W_SIZE + MAX_DIST {
                self.window.copy_within(W_SIZE..2 * W_SIZE - more, 0);
                self.match_start = self.match_start.wrapping_sub(W_SIZE);
                self.strstart -= W_SIZE;
                self.block_start -= W_SIZE as i64;
                if self.insert > self.strstart {
                    self.insert = self.strstart;
                }
                self.slide_hash();
                more += W_SIZE;
            }
            if self.next_in == self.input.len() {
                break;
            }
            let n = more.min(self.input.len() - self.next_in);
            let at = self.strstart + self.lookahead;
            self.window[at..at + n].copy_from_slice(&self.input[self.next_in..self.next_in + n]);
            self.next_in += n;
            self.lookahead += n;
            if self.lookahead + self.insert >= MIN_MATCH {
                let mut str = self.strstart - self.insert;
                self.ins_h = u32::from(self.window[str]);
                self.update_hash(self.window[str + 1]);
                while self.insert > 0 {
                    self.update_hash(self.window[str + MIN_MATCH - 1]);
                    self.prev[str & W_MASK] = self.head[self.ins_h as usize];
                    self.head[self.ins_h as usize] = str as u16;
                    str += 1;
                    self.insert -= 1;
                    if self.lookahead + self.insert < MIN_MATCH {
                        break;
                    }
                }
            }
            if !(self.lookahead < MIN_LOOKAHEAD && self.next_in != self.input.len()) {
                break;
            }
        }
        // deflate.c:347: the bytes past the data that a match may read are zeros, never what a slide left.
        if self.high_water < WINDOW_SIZE {
            let curr = self.strstart + self.lookahead;
            if self.high_water < curr {
                let init = (WINDOW_SIZE - curr).min(WIN_INIT);
                self.window[curr..curr + init].fill(0);
                self.high_water = curr + init;
            } else if self.high_water < curr + WIN_INIT {
                let init = (curr + WIN_INIT - self.high_water).min(WINDOW_SIZE - self.high_water);
                self.window[self.high_water..self.high_water + init].fill(0);
                self.high_water += init;
            }
        }
    }

    /// `longest_match` (deflate.c:1389), comparing a byte at a time.
    fn longest_match(&mut self, mut cur_match: usize) -> usize {
        let mut chain_length = self.config.chain;
        let scan = self.strstart;
        let mut best_len = self.prev_length;
        let mut nice_match = self.config.nice;
        let limit = self.strstart.saturating_sub(MAX_DIST);
        let strend = scan + MAX_MATCH;
        let w = &self.window;
        let mut scan_end1 = w[scan + best_len - 1];
        let mut scan_end = w[scan + best_len];
        if self.prev_length >= self.config.good {
            chain_length >>= 2;
        }
        if nice_match > self.lookahead {
            nice_match = self.lookahead;
        }
        loop {
            let m = cur_match;
            if w[m + best_len] == scan_end
                && w[m + best_len - 1] == scan_end1
                && w[m] == w[scan]
                && w[m + 1] == w[scan + 1]
            {
                let (mut sc, mut mt) = (scan + 2, m + 2);
                'compare: loop {
                    for _ in 0..8 {
                        sc += 1;
                        mt += 1;
                        if w[sc] != w[mt] {
                            break 'compare;
                        }
                    }
                    if sc >= strend {
                        break;
                    }
                }
                let len = MAX_MATCH - (strend - sc);
                if len > best_len {
                    self.match_start = cur_match;
                    best_len = len;
                    if len >= nice_match {
                        break;
                    }
                    scan_end1 = w[scan + best_len - 1];
                    scan_end = w[scan + best_len];
                }
            }
            cur_match = usize::from(self.prev[cur_match & W_MASK]);
            if cur_match <= limit {
                break;
            }
            chain_length -= 1;
            if chain_length == 0 {
                break;
            }
        }
        best_len.min(self.lookahead)
    }

    /// `_tr_tally_lit` and `_tr_tally_dist` (deflate.h:357): whether the block is full.
    fn tally(&mut self, dist: usize, lc: usize) -> bool {
        self.syms.push((dist as u16, lc as u8));
        if dist == 0 {
            self.dyn_ltree[lc].fc += 1;
        } else {
            self.dyn_ltree[usize::from(self.t.length_code[lc]) + LITERALS + 1].fc += 1;
            self.dyn_dtree[self.t.d_code(dist - 1)].fc += 1;
        }
        self.syms.len() == SYM_END
    }

    /// `FLUSH_BLOCK_ONLY` (deflate.c:1630).
    fn flush_block(&mut self, last: bool) {
        let stored = (self.strstart as i64 - self.block_start) as usize;
        let buf = (self.block_start >= 0).then_some(self.block_start as usize);
        self.tr_flush_block(buf, stored, last);
        self.block_start = self.strstart as i64;
    }

    /// `deflate_slow` (deflate.c:1956) with `Z_FINISH` and room for all the output.
    fn deflate_slow(&mut self) {
        loop {
            if self.lookahead < MIN_LOOKAHEAD {
                self.fill_window();
                if self.lookahead == 0 {
                    break;
                }
            }
            let mut hash_head = 0;
            if self.lookahead >= MIN_MATCH {
                hash_head = self.insert_string(self.strstart);
            }
            self.prev_length = self.match_length;
            self.prev_match = self.match_start;
            self.match_length = MIN_MATCH - 1;
            if hash_head != 0 && self.prev_length < self.config.lazy && self.strstart - hash_head <= MAX_DIST {
                self.match_length = self.longest_match(hash_head);
                if self.match_length <= 5
                    && self.match_length == MIN_MATCH
                    && self.strstart - self.match_start > TOO_FAR
                {
                    self.match_length = MIN_MATCH - 1;
                }
            }
            if self.prev_length >= MIN_MATCH && self.match_length <= self.prev_length {
                let max_insert = self.strstart + self.lookahead - MIN_MATCH;
                let flush = self.tally(self.strstart - 1 - self.prev_match, self.prev_length - MIN_MATCH);
                self.lookahead -= self.prev_length - 1;
                self.prev_length -= 2;
                loop {
                    self.strstart += 1;
                    if self.strstart <= max_insert {
                        self.insert_string(self.strstart);
                    }
                    self.prev_length -= 1;
                    if self.prev_length == 0 {
                        break;
                    }
                }
                self.match_available = false;
                self.match_length = MIN_MATCH - 1;
                self.strstart += 1;
                if flush {
                    self.flush_block(false);
                }
            } else if self.match_available {
                let flush = self.tally(0, usize::from(self.window[self.strstart - 1]));
                if flush {
                    self.flush_block(false);
                }
                self.strstart += 1;
                self.lookahead -= 1;
            } else {
                self.match_available = true;
                self.strstart += 1;
                self.lookahead -= 1;
            }
        }
        if self.match_available {
            self.tally(0, usize::from(self.window[self.strstart - 1]));
            self.match_available = false;
        }
        self.insert = self.strstart.min(MIN_MATCH - 1);
        self.flush_block(true);
    }

    /// `init_block` (trees.c:440).
    fn init_block(&mut self) {
        for ct in &mut self.dyn_ltree[..L_CODES] {
            ct.fc = 0;
        }
        for ct in &mut self.dyn_dtree[..D_CODES] {
            ct.fc = 0;
        }
        for ct in &mut self.bl_tree[..BL_CODES] {
            ct.fc = 0;
        }
        self.dyn_ltree[END_BLOCK].fc = 1;
        self.h.opt_len = 0;
        self.h.static_len = 0;
        self.syms.clear();
    }

    /// `_tr_flush_block` (trees.c:997) at a level above 0 and the default strategy.
    fn tr_flush_block(&mut self, buf: Option<usize>, stored_len: usize, last: bool) {
        let l_desc = StaticDesc {
            stree: Some(&self.t.static_ltree),
            extra: &EXTRA_LBITS,
            extra_base: LITERALS + 1,
            elems: L_CODES,
            max_length: MAX_BITS,
        };
        self.l_max_code = build_tree(&mut self.h, &mut self.dyn_ltree, &l_desc);
        let d_desc = StaticDesc {
            stree: Some(&self.t.static_dtree),
            extra: &EXTRA_DBITS,
            extra_base: 0,
            elems: D_CODES,
            max_length: MAX_BITS,
        };
        self.d_max_code = build_tree(&mut self.h, &mut self.dyn_dtree, &d_desc);
        let max_blindex = self.build_bl_tree();
        let mut opt_lenb = self.h.opt_len.wrapping_add(3 + 7) >> 3;
        let static_lenb = self.h.static_len.wrapping_add(3 + 7) >> 3;
        if static_lenb <= opt_lenb {
            opt_lenb = static_lenb;
        }
        let last_bit = i32::from(last);
        if let Some(start) = buf.filter(|_| stored_len as u64 + 4 <= opt_lenb) {
            // _tr_stored_block (trees.c:860).
            self.bits.send_bits(last_bit, 3);
            self.bits.bi_windup();
            self.bits.put_short(stored_len as u16);
            self.bits.put_short(!(stored_len as u16));
            self.bits.out.extend_from_slice(&self.window[start..start + stored_len]);
        } else if static_lenb == opt_lenb {
            self.bits.send_bits((1 << 1) + last_bit, 3);
            compress_block(&mut self.bits, &self.syms, &self.t.static_ltree, &self.t.static_dtree, &self.t);
        } else {
            self.bits.send_bits((2 << 1) + last_bit, 3);
            self.send_all_trees(self.l_max_code + 1, self.d_max_code + 1, max_blindex + 1);
            compress_block(&mut self.bits, &self.syms, &self.dyn_ltree, &self.dyn_dtree, &self.t);
        }
        self.init_block();
        if last {
            self.bits.bi_windup();
        }
    }

    /// `build_bl_tree` (trees.c:800).
    fn build_bl_tree(&mut self) -> usize {
        scan_tree(&mut self.bl_tree, &mut self.dyn_ltree, self.l_max_code);
        scan_tree(&mut self.bl_tree, &mut self.dyn_dtree, self.d_max_code);
        let bl_desc =
            StaticDesc { stree: None, extra: &EXTRA_BLBITS, extra_base: 0, elems: BL_CODES, max_length: MAX_BL_BITS };
        build_tree(&mut self.h, &mut self.bl_tree, &bl_desc);
        let mut max_blindex = BL_CODES - 1;
        while max_blindex >= 3 {
            if self.bl_tree[BL_ORDER[max_blindex]].dl != 0 {
                break;
            }
            max_blindex -= 1;
        }
        self.h.opt_len = self.h.opt_len.wrapping_add(3 * (max_blindex as u64 + 1) + 5 + 5 + 4);
        max_blindex
    }

    /// `send_all_trees` (trees.c:833).
    fn send_all_trees(&mut self, lcodes: usize, dcodes: usize, blcodes: usize) {
        self.bits.send_bits(lcodes as i32 - 257, 5);
        self.bits.send_bits(dcodes as i32 - 1, 5);
        self.bits.send_bits(blcodes as i32 - 4, 4);
        for &order in &BL_ORDER[..blcodes] {
            self.bits.send_bits(i32::from(self.bl_tree[order].dl), 3);
        }
        send_tree(&mut self.bits, &self.bl_tree, &self.dyn_ltree, lcodes - 1);
        send_tree(&mut self.bits, &self.bl_tree, &self.dyn_dtree, dcodes - 1);
    }
}

fn bi_reverse(mut code: u32, mut len: i32) -> u32 {
    let mut res = 0;
    loop {
        res |= code & 1;
        code >>= 1;
        res <<= 1;
        len -= 1;
        if len <= 0 {
            break;
        }
    }
    res >> 1
}

/// `gen_codes` (trees.c:203).
fn gen_codes(tree: &mut [Ct], max_code: usize, bl_count: &[u16; MAX_BITS + 1]) {
    let mut next_code = [0u16; MAX_BITS + 1];
    let mut code: u32 = 0;
    for bits in 1..=MAX_BITS {
        code = (code + u32::from(bl_count[bits - 1])) << 1;
        next_code[bits] = code as u16;
    }
    for ct in &mut tree[..=max_code] {
        let len = usize::from(ct.dl);
        if len == 0 {
            continue;
        }
        ct.fc = bi_reverse(u32::from(next_code[len]), len as i32) as u16;
        next_code[len] = next_code[len].wrapping_add(1);
    }
}

/// zlib's `smaller` (trees.c:499).
fn smaller(tree: &[Ct], n: i32, m: i32, depth: &[u8; HEAP_SIZE]) -> bool {
    let (n, m) = (n as usize, m as usize);
    tree[n].fc < tree[m].fc || (tree[n].fc == tree[m].fc && depth[n] <= depth[m])
}

/// `pqdownheap` (trees.c:509).
fn pqdownheap(h: &mut Heap, tree: &[Ct], mut k: usize) {
    let v = h.heap[k];
    let mut j = k << 1;
    while j <= h.heap_len {
        if j < h.heap_len && smaller(tree, h.heap[j + 1], h.heap[j], &h.depth) {
            j += 1;
        }
        if smaller(tree, v, h.heap[j], &h.depth) {
            break;
        }
        h.heap[k] = h.heap[j];
        k = j;
        j <<= 1;
    }
    h.heap[k] = v;
}

/// `gen_bitlen` (trees.c:540).
fn gen_bitlen(h: &mut Heap, tree: &mut [Ct], max_code: usize, desc: &StaticDesc) {
    let mut overflow = 0i32;
    h.bl_count = [0; MAX_BITS + 1];
    tree[h.heap[h.heap_max] as usize].dl = 0;
    let mut hh = h.heap_max + 1;
    while hh < HEAP_SIZE {
        let n = h.heap[hh] as usize;
        let mut bits = usize::from(tree[usize::from(tree[n].dl)].dl) + 1;
        if bits > desc.max_length {
            bits = desc.max_length;
            overflow += 1;
        }
        tree[n].dl = bits as u16;
        hh += 1;
        if n > max_code {
            continue;
        }
        h.bl_count[bits] += 1;
        let xbits = if n >= desc.extra_base { desc.extra[n - desc.extra_base] } else { 0 };
        let f = u64::from(tree[n].fc);
        h.opt_len = h.opt_len.wrapping_add(f * (bits as u64 + xbits as u64));
        if let Some(stree) = desc.stree {
            h.static_len = h.static_len.wrapping_add(f * (u64::from(stree[n].dl) + xbits as u64));
        }
    }
    if overflow == 0 {
        return;
    }
    loop {
        let mut bits = desc.max_length - 1;
        while h.bl_count[bits] == 0 {
            bits -= 1;
        }
        h.bl_count[bits] -= 1;
        h.bl_count[bits + 1] += 2;
        h.bl_count[desc.max_length] -= 1;
        overflow -= 2;
        if overflow <= 0 {
            break;
        }
    }
    let mut bits = desc.max_length;
    while bits != 0 {
        let mut n = h.bl_count[bits];
        while n != 0 {
            hh -= 1;
            let m = h.heap[hh] as usize;
            if m > max_code {
                continue;
            }
            if usize::from(tree[m].dl) != bits {
                h.opt_len = h.opt_len.wrapping_add(
                    (bits as u64).wrapping_sub(u64::from(tree[m].dl)).wrapping_mul(u64::from(tree[m].fc)),
                );
                tree[m].dl = bits as u16;
            }
            n -= 1;
        }
        bits -= 1;
    }
}

/// `build_tree` (trees.c:627): the tree's largest code of a symbol that occurs.
fn build_tree(h: &mut Heap, tree: &mut [Ct], desc: &StaticDesc) -> usize {
    let elems = desc.elems;
    let mut max_code: i32 = -1;
    h.heap_len = 0;
    h.heap_max = HEAP_SIZE;
    for (n, ct) in tree[..elems].iter_mut().enumerate() {
        if ct.fc != 0 {
            h.heap_len += 1;
            h.heap[h.heap_len] = n as i32;
            max_code = n as i32;
            h.depth[n] = 0;
        } else {
            ct.dl = 0;
        }
    }
    // trees.c:655: at least two codes, so that one bit is sent.
    while h.heap_len < 2 {
        let node = if max_code < 2 {
            max_code += 1;
            max_code as usize
        } else {
            0
        };
        h.heap_len += 1;
        h.heap[h.heap_len] = node as i32;
        tree[node].fc = 1;
        h.depth[node] = 0;
        h.opt_len = h.opt_len.wrapping_sub(1);
        if let Some(stree) = desc.stree {
            h.static_len = h.static_len.wrapping_sub(u64::from(stree[node].dl));
        }
    }
    let max_code = max_code as usize;
    for n in (1..=h.heap_len / 2).rev() {
        pqdownheap(h, tree, n);
    }
    let mut node = elems;
    loop {
        // pqremove
        let n = h.heap[1];
        h.heap[1] = h.heap[h.heap_len];
        h.heap_len -= 1;
        pqdownheap(h, tree, 1);
        let m = h.heap[1];
        h.heap_max -= 1;
        h.heap[h.heap_max] = n;
        h.heap_max -= 1;
        h.heap[h.heap_max] = m;
        let (nu, mu) = (n as usize, m as usize);
        tree[node].fc = tree[nu].fc.wrapping_add(tree[mu].fc);
        h.depth[node] = h.depth[nu].max(h.depth[mu]) + 1;
        tree[nu].dl = node as u16;
        tree[mu].dl = node as u16;
        h.heap[1] = node as i32;
        node += 1;
        pqdownheap(h, tree, 1);
        if h.heap_len < 2 {
            break;
        }
    }
    h.heap_max -= 1;
    h.heap[h.heap_max] = h.heap[1];
    gen_bitlen(h, tree, max_code, desc);
    let bl_count = h.bl_count;
    gen_codes(tree, max_code, &bl_count);
    max_code
}

/// The run-length state `scan_tree` and `send_tree` share (trees.c:712, :753).
fn next_counts(nextlen: u16, curlen: u16) -> (u32, u32) {
    if nextlen == 0 {
        (138, 3)
    } else if curlen == nextlen {
        (6, 3)
    } else {
        (7, 4)
    }
}

/// `scan_tree` (trees.c:712): the bit length codes' frequencies of `tree`'s lengths.
fn scan_tree(bl_tree: &mut [Ct], tree: &mut [Ct], max_code: usize) {
    let mut prevlen: i32 = -1;
    let mut nextlen = tree[0].dl;
    let mut count: u32 = 0;
    let (mut max_count, mut min_count) = if nextlen == 0 { (138, 3) } else { (7, 4) };
    tree[max_code + 1].dl = 0xffff;
    for n in 0..=max_code {
        let curlen = nextlen;
        nextlen = tree[n + 1].dl;
        count += 1;
        if count < max_count && curlen == nextlen {
            continue;
        } else if count < min_count {
            bl_tree[usize::from(curlen)].fc = bl_tree[usize::from(curlen)].fc.wrapping_add(count as u16);
        } else if curlen != 0 {
            if i32::from(curlen) != prevlen {
                bl_tree[usize::from(curlen)].fc += 1;
            }
            bl_tree[REP_3_6].fc += 1;
        } else if count <= 10 {
            bl_tree[REPZ_3_10].fc += 1;
        } else {
            bl_tree[REPZ_11_138].fc += 1;
        }
        count = 0;
        prevlen = i32::from(curlen);
        (max_count, min_count) = next_counts(nextlen, curlen);
    }
}

/// `send_tree` (trees.c:753).
fn send_tree(bits: &mut Bits, bl_tree: &[Ct], tree: &[Ct], max_code: usize) {
    let mut prevlen: i32 = -1;
    let mut nextlen = tree[0].dl;
    let mut count: u32 = 0;
    let (mut max_count, mut min_count) = if nextlen == 0 { (138, 3) } else { (7, 4) };
    for n in 0..=max_code {
        let curlen = nextlen;
        nextlen = tree[n + 1].dl;
        count += 1;
        if count < max_count && curlen == nextlen {
            continue;
        } else if count < min_count {
            for _ in 0..count {
                bits.send_code(usize::from(curlen), bl_tree);
            }
        } else if curlen != 0 {
            if i32::from(curlen) != prevlen {
                bits.send_code(usize::from(curlen), bl_tree);
                count -= 1;
            }
            bits.send_code(REP_3_6, bl_tree);
            bits.send_bits(count as i32 - 3, 2);
        } else if count <= 10 {
            bits.send_code(REPZ_3_10, bl_tree);
            bits.send_bits(count as i32 - 3, 3);
        } else {
            bits.send_code(REPZ_11_138, bl_tree);
            bits.send_bits(count as i32 - 11, 7);
        }
        count = 0;
        prevlen = i32::from(curlen);
        (max_count, min_count) = next_counts(nextlen, curlen);
    }
}

/// `compress_block` (trees.c:900).
fn compress_block(bits: &mut Bits, syms: &[(u16, u8)], ltree: &[Ct], dtree: &[Ct], t: &Tables) {
    for &(dist, lc) in syms {
        let (dist, mut lc) = (usize::from(dist), i32::from(lc));
        if dist == 0 {
            bits.send_code(lc as usize, ltree);
        } else {
            let code = usize::from(t.length_code[lc as usize]);
            bits.send_code(code + LITERALS + 1, ltree);
            let extra = EXTRA_LBITS[code];
            if extra != 0 {
                lc -= t.base_length[code];
                bits.send_bits(lc, extra);
            }
            let mut dist = dist - 1;
            let code = t.d_code(dist);
            bits.send_code(code, dtree);
            let extra = EXTRA_DBITS[code];
            if extra != 0 {
                dist -= t.base_dist[code] as usize;
                bits.send_bits(dist as i32, extra);
            }
        }
    }
    bits.send_code(END_BLOCK, ltree);
}
