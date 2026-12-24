//! Raw deflate as `java.util.zip.Deflater(DEFAULT_COMPRESSION, true)` writes it, given all of its input and told to
//! finish: zlib's `deflate` (`deflate.c`, `trees.c`) at level 6, a 32 KiB window, memory level 8 and the default
//! strategy, which is `deflate_slow`'s lazy matching. Every step is zlib's, so the bytes are the JDK's: whether a frame
//! is sent deflated turns on their count.

use std::sync::OnceLock;

const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const MIN_LOOKAHEAD: usize = MAX_MATCH + MIN_MATCH + 1;
const W_SIZE: usize = 1 << 15;
const W_MASK: usize = W_SIZE - 1;
const WINDOW_SIZE: usize = 2 * W_SIZE;
const MAX_DIST: usize = W_SIZE - MIN_LOOKAHEAD;
const WIN_INIT: usize = MAX_MATCH;
const HASH_BITS: usize = 8 + 7;
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MASK: usize = HASH_SIZE - 1;
const HASH_SHIFT: usize = HASH_BITS.div_ceil(MIN_MATCH);
const LIT_BUFSIZE: usize = 1 << (8 + 6);
/// The symbols a block holds before it is flushed (`sym_end`).
const SYM_END: usize = LIT_BUFSIZE - 1;
const TOO_FAR: usize = 4096;
const NIL: usize = 0;

/// Level 6 of `configuration_table`.
const GOOD_MATCH: usize = 8;
const MAX_LAZY: usize = 16;
const NICE_MATCH: usize = 128;
const MAX_CHAIN: usize = 128;

const LENGTH_CODES: usize = 29;
const LITERALS: usize = 256;
const L_CODES: usize = LITERALS + 1 + LENGTH_CODES;
const D_CODES: usize = 30;
const BL_CODES: usize = 19;
const HEAP_SIZE: usize = 2 * L_CODES + 1;
const MAX_BITS: usize = 15;
const MAX_BL_BITS: i32 = 7;
const END_BLOCK: usize = 256;
const REP_3_6: usize = 16;
const REPZ_3_10: usize = 17;
const REPZ_11_138: usize = 18;
const BUF_SIZE: i32 = 16;

const EXTRA_LBITS: [u8; LENGTH_CODES] =
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const EXTRA_DBITS: [u8; D_CODES] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const EXTRA_BLBITS: [u8; BL_CODES] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];
const BL_ORDER: [usize; BL_CODES] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// `ct_data`: a tree node's frequency or code (`fc`), and its father or code length (`dl`), each of the two in one
/// field as zlib's unions hold them, so writing a length overwrites a father.
#[derive(Clone, Copy, Default)]
struct Ct {
    fc: u16,
    dl: u16,
}

/// `tr_static_init`'s tables.
struct Tables {
    static_ltree: [Ct; L_CODES + 2],
    static_dtree: [Ct; D_CODES],
    dist_code: [u8; 512],
    length_code: [u8; MAX_MATCH - MIN_MATCH + 1],
    base_length: [i32; LENGTH_CODES],
    base_dist: [i32; D_CODES],
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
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
            for _ in 0..1 << EXTRA_LBITS[code] {
                t.length_code[length] = code as u8;
                length += 1;
            }
            code += 1;
        }
        t.length_code[length - 1] = code as u8;
        let mut dist = 0usize;
        code = 0;
        while code < 16 {
            t.base_dist[code] = dist as i32;
            for _ in 0..1 << EXTRA_DBITS[code] {
                t.dist_code[dist] = code as u8;
                dist += 1;
            }
            code += 1;
        }
        dist >>= 7;
        while code < D_CODES {
            t.base_dist[code] = (dist << 7) as i32;
            for _ in 0..1 << (EXTRA_DBITS[code] - 7) {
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
    })
}

fn d_code(t: &Tables, dist: usize) -> usize {
    usize::from(if dist < 256 { t.dist_code[dist] } else { t.dist_code[256 + (dist >> 7)] })
}

/// `static_tree_desc`.
struct Desc {
    static_tree: Option<&'static [Ct]>,
    extra_bits: &'static [u8],
    extra_base: usize,
    elems: usize,
    max_length: i32,
}

/// The output: the pending bytes and the bits not yet a byte (`bi_buf`, `bi_valid`).
struct Out {
    pending: Vec<u8>,
    bi_buf: u16,
    bi_valid: i32,
}

impl Out {
    fn put_byte(&mut self, b: u8) {
        self.pending.push(b);
    }

    fn put_short(&mut self, w: u16) {
        self.pending.push(w as u8);
        self.pending.push((w >> 8) as u8);
    }

    fn send_bits(&mut self, value: i32, length: i32) {
        if self.bi_valid > BUF_SIZE - length {
            self.bi_buf |= ((value as u16 as u32) << self.bi_valid) as u16;
            self.put_short(self.bi_buf);
            self.bi_buf = ((value as u16 as u32) >> (BUF_SIZE - self.bi_valid)) as u16;
            self.bi_valid += length - BUF_SIZE;
        } else {
            self.bi_buf |= ((value as u16 as u32) << self.bi_valid) as u16;
            self.bi_valid += length;
        }
    }

    fn send_code(&mut self, c: usize, tree: &[Ct]) {
        self.send_bits(i32::from(tree[c].fc), i32::from(tree[c].dl));
    }

    fn bi_flush(&mut self) {
        if self.bi_valid == 16 {
            self.put_short(self.bi_buf);
            self.bi_buf = 0;
            self.bi_valid = 0;
        } else if self.bi_valid >= 8 {
            self.put_byte(self.bi_buf as u8);
            self.bi_buf >>= 8;
            self.bi_valid -= 8;
        }
    }

    fn bi_windup(&mut self) {
        if self.bi_valid > 8 {
            self.put_short(self.bi_buf);
        } else if self.bi_valid > 0 {
            self.put_byte(self.bi_buf as u8);
        }
        self.bi_buf = 0;
        self.bi_valid = 0;
    }
}

fn bi_reverse(mut code: u32, mut len: i32) -> u32 {
    let mut res = 0u32;
    loop {
        res |= code & 1;
        code >>= 1;
        res <<= 1;
        len -= 1;
        if len <= 0 {
            return res >> 1;
        }
    }
}

fn gen_codes(tree: &mut [Ct], max_code: usize, bl_count: &[u16; MAX_BITS + 1]) {
    let mut next_code = [0u16; MAX_BITS + 1];
    let mut code: u32 = 0;
    for bits in 1..=MAX_BITS {
        code = (code + u32::from(bl_count[bits - 1])) << 1;
        next_code[bits] = code as u16;
    }
    for ct in tree.iter_mut().take(max_code + 1) {
        let len = usize::from(ct.dl);
        if len == 0 {
            continue;
        }
        ct.fc = bi_reverse(u32::from(next_code[len]), len as i32) as u16;
        next_code[len] = next_code[len].wrapping_add(1);
    }
}

/// The trees' work space: the heap, the nodes' depths, the code length counts and the block's lengths in bits.
struct Heap {
    heap: [i32; HEAP_SIZE],
    heap_len: usize,
    heap_max: usize,
    depth: [u8; HEAP_SIZE],
    bl_count: [u16; MAX_BITS + 1],
    opt_len: u64,
    static_len: u64,
}

fn smaller(tree: &[Ct], n: usize, m: usize, depth: &[u8]) -> bool {
    tree[n].fc < tree[m].fc || (tree[n].fc == tree[m].fc && depth[n] <= depth[m])
}

impl Heap {
    fn pqdownheap(&mut self, tree: &[Ct], mut k: usize) {
        let v = self.heap[k] as usize;
        let mut j = k << 1;
        while j <= self.heap_len {
            if j < self.heap_len && smaller(tree, self.heap[j + 1] as usize, self.heap[j] as usize, &self.depth) {
                j += 1;
            }
            if smaller(tree, v, self.heap[j] as usize, &self.depth) {
                break;
            }
            self.heap[k] = self.heap[j];
            k = j;
            j <<= 1;
        }
        self.heap[k] = v as i32;
    }

    fn gen_bitlen(&mut self, tree: &mut [Ct], max_code: usize, desc: &Desc) {
        let max_length = desc.max_length;
        let mut overflow = 0;
        self.bl_count = [0; MAX_BITS + 1];
        let root = self.heap[self.heap_max] as usize;
        tree[root].dl = 0;
        let mut h = self.heap_max + 1;
        while h < HEAP_SIZE {
            let n = self.heap[h] as usize;
            let mut bits = i32::from(tree[usize::from(tree[n].dl)].dl) + 1;
            if bits > max_length {
                bits = max_length;
                overflow += 1;
            }
            tree[n].dl = bits as u16;
            h += 1;
            if n > max_code {
                continue;
            }
            self.bl_count[bits as usize] += 1;
            let xbits = if n >= desc.extra_base { i32::from(desc.extra_bits[n - desc.extra_base]) } else { 0 };
            let f = u64::from(tree[n].fc);
            self.opt_len = self.opt_len.wrapping_add(f * (bits + xbits) as u64);
            if let Some(stree) = desc.static_tree {
                self.static_len = self.static_len.wrapping_add(f * (i32::from(stree[n].dl) + xbits) as u64);
            }
        }
        if overflow == 0 {
            return;
        }
        loop {
            let mut bits = (max_length - 1) as usize;
            while self.bl_count[bits] == 0 {
                bits -= 1;
            }
            self.bl_count[bits] -= 1;
            self.bl_count[bits + 1] += 2;
            self.bl_count[max_length as usize] -= 1;
            overflow -= 2;
            if overflow <= 0 {
                break;
            }
        }
        let mut h = HEAP_SIZE;
        let mut bits = max_length as usize;
        while bits != 0 {
            let mut n = self.bl_count[bits];
            while n != 0 {
                h -= 1;
                let m = self.heap[h] as usize;
                if m > max_code {
                    continue;
                }
                if usize::from(tree[m].dl) != bits {
                    let delta = (bits as u64).wrapping_sub(u64::from(tree[m].dl)).wrapping_mul(u64::from(tree[m].fc));
                    self.opt_len = self.opt_len.wrapping_add(delta);
                    tree[m].dl = bits as u16;
                }
                n -= 1;
            }
            bits -= 1;
        }
    }

    /// `build_tree`: the tree's codes; its largest code of a symbol that occurs.
    fn build_tree(&mut self, tree: &mut [Ct], desc: &Desc) -> usize {
        let elems = desc.elems;
        let mut max_code: i32 = -1;
        self.heap_len = 0;
        self.heap_max = HEAP_SIZE;
        for (n, ct) in tree.iter_mut().enumerate().take(elems) {
            if ct.fc != 0 {
                self.heap_len += 1;
                self.heap[self.heap_len] = n as i32;
                max_code = n as i32;
                self.depth[n] = 0;
            } else {
                ct.dl = 0;
            }
        }
        while self.heap_len < 2 {
            let node = if max_code < 2 {
                max_code += 1;
                max_code as usize
            } else {
                0
            };
            self.heap_len += 1;
            self.heap[self.heap_len] = node as i32;
            tree[node].fc = 1;
            self.depth[node] = 0;
            self.opt_len = self.opt_len.wrapping_sub(1);
            if let Some(stree) = desc.static_tree {
                self.static_len = self.static_len.wrapping_sub(u64::from(stree[node].dl));
            }
        }
        let max_code = max_code as usize;
        for n in (1..=self.heap_len / 2).rev() {
            self.pqdownheap(tree, n);
        }
        let mut node = elems;
        loop {
            let n = self.heap[1] as usize;
            self.heap[1] = self.heap[self.heap_len];
            self.heap_len -= 1;
            self.pqdownheap(tree, 1);
            let m = self.heap[1] as usize;
            self.heap_max -= 1;
            self.heap[self.heap_max] = n as i32;
            self.heap_max -= 1;
            self.heap[self.heap_max] = m as i32;
            tree[node].fc = tree[n].fc.wrapping_add(tree[m].fc);
            self.depth[node] = self.depth[n].max(self.depth[m]) + 1;
            tree[n].dl = node as u16;
            tree[m].dl = node as u16;
            self.heap[1] = node as i32;
            node += 1;
            self.pqdownheap(tree, 1);
            if self.heap_len < 2 {
                break;
            }
        }
        self.heap_max -= 1;
        self.heap[self.heap_max] = self.heap[1];
        self.gen_bitlen(tree, max_code, desc);
        gen_codes(tree, max_code, &self.bl_count);
        max_code
    }
}

fn scan_tree(bl_tree: &mut [Ct], tree: &mut [Ct], max_code: usize) {
    let mut prevlen: i32 = -1;
    let mut nextlen = i32::from(tree[0].dl);
    let mut count = 0;
    let (mut max_count, mut min_count) = if nextlen == 0 { (138, 3) } else { (7, 4) };
    tree[max_code + 1].dl = 0xffff;
    for n in 0..=max_code {
        let curlen = nextlen;
        nextlen = i32::from(tree[n + 1].dl);
        count += 1;
        if count < max_count && curlen == nextlen {
            continue;
        } else if count < min_count {
            bl_tree[curlen as usize].fc += count as u16;
        } else if curlen != 0 {
            if curlen != prevlen {
                bl_tree[curlen as usize].fc += 1;
            }
            bl_tree[REP_3_6].fc += 1;
        } else if count <= 10 {
            bl_tree[REPZ_3_10].fc += 1;
        } else {
            bl_tree[REPZ_11_138].fc += 1;
        }
        count = 0;
        prevlen = curlen;
        (max_count, min_count) = if nextlen == 0 {
            (138, 3)
        } else if curlen == nextlen {
            (6, 3)
        } else {
            (7, 4)
        };
    }
}

fn send_tree(out: &mut Out, bl_tree: &[Ct], tree: &[Ct], max_code: usize) {
    let mut prevlen: i32 = -1;
    let mut nextlen = i32::from(tree[0].dl);
    let mut count = 0;
    let (mut max_count, mut min_count) = if nextlen == 0 { (138, 3) } else { (7, 4) };
    for n in 0..=max_code {
        let curlen = nextlen;
        nextlen = i32::from(tree[n + 1].dl);
        count += 1;
        if count < max_count && curlen == nextlen {
            continue;
        } else if count < min_count {
            while count != 0 {
                out.send_code(curlen as usize, bl_tree);
                count -= 1;
            }
        } else if curlen != 0 {
            if curlen != prevlen {
                out.send_code(curlen as usize, bl_tree);
                count -= 1;
            }
            out.send_code(REP_3_6, bl_tree);
            out.send_bits(count - 3, 2);
        } else if count <= 10 {
            out.send_code(REPZ_3_10, bl_tree);
            out.send_bits(count - 3, 3);
        } else {
            out.send_code(REPZ_11_138, bl_tree);
            out.send_bits(count - 11, 7);
        }
        count = 0;
        prevlen = curlen;
        (max_count, min_count) = if nextlen == 0 {
            (138, 3)
        } else if curlen == nextlen {
            (6, 3)
        } else {
            (7, 4)
        };
    }
}

struct Deflater<'a> {
    t: &'static Tables,
    input: &'a [u8],
    next_in: usize,
    window: Vec<u8>,
    prev: Vec<u16>,
    head: Vec<u16>,
    high_water: usize,
    strstart: usize,
    block_start: i64,
    lookahead: usize,
    insert: usize,
    ins_h: usize,
    match_length: usize,
    prev_length: usize,
    match_available: bool,
    match_start: usize,
    prev_match: usize,
    /// The block's symbols: a distance, 0 for a literal, and a literal or a match's length less [`MIN_MATCH`].
    syms: Vec<(u16, u8)>,
    dyn_ltree: [Ct; HEAP_SIZE],
    dyn_dtree: [Ct; 2 * D_CODES + 1],
    bl_tree: [Ct; 2 * BL_CODES + 1],
    heap: Heap,
    out: Out,
}

/// `input` raw-deflated, as zlib writes it in one stream finished at once.
pub(super) fn deflate(input: &[u8]) -> Vec<u8> {
    let t = tables();
    let mut s = Deflater {
        t,
        input,
        next_in: 0,
        window: vec![0; WINDOW_SIZE],
        prev: vec![0; W_SIZE],
        head: vec![0; HASH_SIZE],
        high_water: 0,
        strstart: 0,
        block_start: 0,
        lookahead: 0,
        insert: 0,
        ins_h: 0,
        match_length: MIN_MATCH - 1,
        prev_length: MIN_MATCH - 1,
        match_available: false,
        match_start: 0,
        prev_match: 0,
        syms: Vec::with_capacity(SYM_END),
        dyn_ltree: [Ct::default(); HEAP_SIZE],
        dyn_dtree: [Ct::default(); 2 * D_CODES + 1],
        bl_tree: [Ct::default(); 2 * BL_CODES + 1],
        heap: Heap {
            heap: [0; HEAP_SIZE],
            heap_len: 0,
            heap_max: 0,
            depth: [0; HEAP_SIZE],
            bl_count: [0; MAX_BITS + 1],
            opt_len: 0,
            static_len: 0,
        },
        out: Out { pending: Vec::with_capacity(input.len() / 2 + 64), bi_buf: 0, bi_valid: 0 },
    };
    s.init_block();
    s.deflate_slow();
    s.out.pending
}

impl Deflater<'_> {
    fn update_hash(&mut self, c: u8) {
        self.ins_h = ((self.ins_h << HASH_SHIFT) ^ usize::from(c)) & HASH_MASK;
    }

    /// `INSERT_STRING`: the string at `str` in the hash chains; the chain's head before it.
    fn insert_string(&mut self, str: usize) -> usize {
        self.update_hash(self.window[str + MIN_MATCH - 1]);
        let head = self.head[self.ins_h];
        self.prev[str & W_MASK] = head;
        self.head[self.ins_h] = str as u16;
        usize::from(head)
    }

    fn slide_hash(&mut self) {
        for p in self.head.iter_mut().chain(self.prev.iter_mut()) {
            let m = usize::from(*p);
            *p = if m >= W_SIZE { (m - W_SIZE) as u16 } else { NIL as u16 };
        }
    }

    fn read_buf(&mut self, at: usize, size: usize) -> usize {
        let len = (self.input.len() - self.next_in).min(size);
        self.window[at..at + len].copy_from_slice(&self.input[self.next_in..self.next_in + len]);
        self.next_in += len;
        len
    }

    fn fill_window(&mut self) {
        loop {
            let mut more = WINDOW_SIZE - self.lookahead - self.strstart;
            if self.strstart >= W_SIZE + MAX_DIST {
                self.window.copy_within(W_SIZE..W_SIZE + (W_SIZE - more), 0);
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
            let n = self.read_buf(self.strstart + self.lookahead, more);
            self.lookahead += n;
            if self.lookahead + self.insert >= MIN_MATCH {
                let mut str = self.strstart - self.insert;
                self.ins_h = usize::from(self.window[str]);
                self.update_hash(self.window[str + 1]);
                while self.insert != 0 {
                    self.update_hash(self.window[str + MIN_MATCH - 1]);
                    self.prev[str & W_MASK] = self.head[self.ins_h];
                    self.head[self.ins_h] = str as u16;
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

    fn longest_match(&mut self, mut cur_match: usize) -> usize {
        let mut chain_length = MAX_CHAIN;
        let scan = self.strstart;
        let mut best_len = self.prev_length;
        let mut nice_match = NICE_MATCH;
        let limit = if self.strstart > MAX_DIST { self.strstart - MAX_DIST } else { NIL };
        let strend = self.strstart + MAX_MATCH;
        let w = &self.window;
        let mut scan_end1 = w[scan + best_len - 1];
        let mut scan_end = w[scan + best_len];
        if self.prev_length >= GOOD_MATCH {
            chain_length >>= 2;
        }
        if nice_match > self.lookahead {
            nice_match = self.lookahead;
        }
        loop {
            let m = cur_match;
            if !(w[m + best_len] != scan_end
                || w[m + best_len - 1] != scan_end1
                || w[m] != w[scan]
                || w[m + 1] != w[scan + 1])
            {
                let mut s = scan + 2;
                let mut mm = m + 2;
                'cmp: loop {
                    for _ in 0..8 {
                        s += 1;
                        mm += 1;
                        if w[s] != w[mm] {
                            break 'cmp;
                        }
                    }
                    if s >= strend {
                        break;
                    }
                }
                let len = MAX_MATCH - (strend - s);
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

    fn tally_lit(&mut self, c: u8) -> bool {
        self.syms.push((0, c));
        self.dyn_ltree[usize::from(c)].fc += 1;
        self.syms.len() == SYM_END
    }

    fn tally_dist(&mut self, distance: usize, length: usize) -> bool {
        self.syms.push((distance as u16, length as u8));
        let dist = distance - 1;
        self.dyn_ltree[usize::from(self.t.length_code[length]) + LITERALS + 1].fc += 1;
        self.dyn_dtree[d_code(self.t, dist)].fc += 1;
        self.syms.len() == SYM_END
    }

    /// `deflate_slow` told to finish: matches taken lazily, and the last block flushed.
    fn deflate_slow(&mut self) {
        loop {
            if self.lookahead < MIN_LOOKAHEAD {
                self.fill_window();
                if self.lookahead == 0 {
                    break;
                }
            }
            let mut hash_head = NIL;
            if self.lookahead >= MIN_MATCH {
                hash_head = self.insert_string(self.strstart);
            }
            self.prev_length = self.match_length;
            self.prev_match = self.match_start;
            self.match_length = MIN_MATCH - 1;
            if hash_head != NIL && self.prev_length < MAX_LAZY && self.strstart - hash_head <= MAX_DIST {
                self.match_length = self.longest_match(hash_head);
                if self.match_length <= 5
                    && self.match_length == MIN_MATCH
                    && self.strstart.wrapping_sub(self.match_start) > TOO_FAR
                {
                    self.match_length = MIN_MATCH - 1;
                }
            }
            if self.prev_length >= MIN_MATCH && self.match_length <= self.prev_length {
                let max_insert = self.strstart + self.lookahead - MIN_MATCH;
                let bflush = self.tally_dist(self.strstart - 1 - self.prev_match, self.prev_length - MIN_MATCH);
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
                if bflush {
                    self.flush_block(false);
                }
            } else if self.match_available {
                let bflush = self.tally_lit(self.window[self.strstart - 1]);
                if bflush {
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
            self.tally_lit(self.window[self.strstart - 1]);
            self.match_available = false;
        }
        self.insert = self.strstart.min(MIN_MATCH - 1);
        self.flush_block(true);
    }

    /// `FLUSH_BLOCK_ONLY`: the block from `block_start` to `strstart`, then the whole bytes out.
    fn flush_block(&mut self, last: bool) {
        let buf = if self.block_start >= 0 { Some(self.block_start as usize) } else { None };
        let stored_len = (self.strstart as i64 - self.block_start) as u64;
        self.tr_flush_block(buf, stored_len, last);
        self.block_start = self.strstart as i64;
        self.out.bi_flush();
    }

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
        self.heap.opt_len = 0;
        self.heap.static_len = 0;
        self.syms.clear();
    }

    fn tr_flush_block(&mut self, buf: Option<usize>, stored_len: u64, last: bool) {
        let t = self.t;
        let l_desc = Desc {
            static_tree: Some(&t.static_ltree),
            extra_bits: &EXTRA_LBITS,
            extra_base: LITERALS + 1,
            elems: L_CODES,
            max_length: MAX_BITS as i32,
        };
        let d_desc = Desc {
            static_tree: Some(&t.static_dtree),
            extra_bits: &EXTRA_DBITS,
            extra_base: 0,
            elems: D_CODES,
            max_length: MAX_BITS as i32,
        };
        let bl_desc = Desc {
            static_tree: None,
            extra_bits: &EXTRA_BLBITS,
            extra_base: 0,
            elems: BL_CODES,
            max_length: MAX_BL_BITS,
        };
        let l_max = self.heap.build_tree(&mut self.dyn_ltree, &l_desc);
        let d_max = self.heap.build_tree(&mut self.dyn_dtree, &d_desc);
        scan_tree(&mut self.bl_tree, &mut self.dyn_ltree, l_max);
        scan_tree(&mut self.bl_tree, &mut self.dyn_dtree, d_max);
        self.heap.build_tree(&mut self.bl_tree, &bl_desc);
        let mut max_blindex = BL_CODES - 1;
        while max_blindex >= 3 {
            if self.bl_tree[BL_ORDER[max_blindex]].dl != 0 {
                break;
            }
            max_blindex -= 1;
        }
        self.heap.opt_len = self.heap.opt_len.wrapping_add(3 * (max_blindex as u64 + 1) + 5 + 5 + 4);
        let mut opt_lenb = self.heap.opt_len.wrapping_add(3 + 7) >> 3;
        let static_lenb = self.heap.static_len.wrapping_add(3 + 7) >> 3;
        if static_lenb <= opt_lenb {
            opt_lenb = static_lenb;
        }
        let last_bit = i32::from(last);
        match buf {
            Some(at) if stored_len + 4 <= opt_lenb => {
                self.out.send_bits(last_bit, 3);
                self.out.bi_windup();
                self.out.put_short(stored_len as u16);
                self.out.put_short(!(stored_len as u16));
                let len = stored_len as usize;
                self.out.pending.extend_from_slice(&self.window[at..at + len]);
            }
            _ if static_lenb == opt_lenb => {
                self.out.send_bits((1 << 1) + last_bit, 3);
                self.compress_block(&t.static_ltree, &t.static_dtree);
            }
            _ => {
                self.out.send_bits((2 << 1) + last_bit, 3);
                let (lcodes, dcodes, blcodes) = (l_max + 1, d_max + 1, max_blindex + 1);
                self.out.send_bits(lcodes as i32 - 257, 5);
                self.out.send_bits(dcodes as i32 - 1, 5);
                self.out.send_bits(blcodes as i32 - 4, 4);
                for &at in &BL_ORDER[..blcodes] {
                    self.out.send_bits(i32::from(self.bl_tree[at].dl), 3);
                }
                send_tree(&mut self.out, &self.bl_tree, &self.dyn_ltree, lcodes - 1);
                send_tree(&mut self.out, &self.bl_tree, &self.dyn_dtree, dcodes - 1);
                let (ltree, dtree) = (self.dyn_ltree, self.dyn_dtree);
                self.compress_block(&ltree, &dtree);
            }
        }
        self.init_block();
        if last {
            self.out.bi_windup();
        }
    }

    fn compress_block(&mut self, ltree: &[Ct], dtree: &[Ct]) {
        let t = self.t;
        for &(dist, lc) in &self.syms {
            let (dist, lc) = (usize::from(dist), usize::from(lc));
            if dist == 0 {
                self.out.send_code(lc, ltree);
                continue;
            }
            let code = usize::from(t.length_code[lc]);
            self.out.send_code(code + LITERALS + 1, ltree);
            let extra = i32::from(EXTRA_LBITS[code]);
            if extra != 0 {
                self.out.send_bits(lc as i32 - t.base_length[code], extra);
            }
            let dist = dist - 1;
            let code = d_code(t, dist);
            self.out.send_code(code, dtree);
            let extra = i32::from(EXTRA_DBITS[code]);
            if extra != 0 {
                self.out.send_bits(dist as i32 - t.base_dist[code], extra);
            }
        }
        self.out.send_code(END_BLOCK, ltree);
    }
}
