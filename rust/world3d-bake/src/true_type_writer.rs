//! `TrueTypeWriter`: a bitmap font as a TrueType file of square outlines, a pixel [`UNITS_PER_PIXEL`] units, each
//! glyph's lit pixels merged into rectangles.

/// A rectangle of lit pixels, `x, y` its top left in the glyph's bitmap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A glyph: its code point, advance, offsets (`yo` the baseline's depth below its top) and outline.
#[derive(Clone, Debug)]
pub struct GlyphSpec {
    pub code: i32,
    pub adv: i32,
    pub xo: i32,
    pub yo: i32,
    pub rects: Vec<PixelRect>,
}

pub const UNITS_PER_PIXEL: i32 = 64;
pub const EM_PIXELS: i32 = 16;
pub const UNITS_PER_EM: i32 = UNITS_PER_PIXEL * EM_PIXELS;

/// `mergePixels`: each row's runs of lit pixels, a run stacked with the same runs below it.
pub fn merge_pixels(lit: impl Fn(i32, i32) -> bool, w: i32, h: i32) -> Vec<PixelRect> {
    let mut runs: Vec<Vec<[i32; 2]>> = Vec::with_capacity(h as usize);
    for y in 0..h {
        let mut row = Vec::new();
        let mut x = 0;
        while x < w {
            if !lit(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < w && lit(x, y) {
                x += 1;
            }
            row.push([start, x - start]);
        }
        runs.push(row);
    }
    let mut out = Vec::new();
    let mut taken: Vec<Vec<bool>> = runs.iter().map(|r| vec![false; r.len()]).collect();
    for y in 0..h as usize {
        for i in 0..runs[y].len() {
            if taken[y][i] {
                continue;
            }
            let run = runs[y][i];
            let mut height = 1;
            for y2 in y + 1..h as usize {
                let Some(j) = (0..runs[y2].len()).find(|&k| !taken[y2][k] && runs[y2][k] == run) else {
                    break;
                };
                taken[y2][j] = true;
                height += 1;
            }
            out.push(PixelRect { x: run[0], y: y as i32, w: run[1], h: height });
        }
    }
    out
}

/// `build`: the font file.
pub fn build(family: &str, ascent: i32, descent: i32, input: &[GlyphSpec]) -> Vec<u8> {
    let p = UNITS_PER_PIXEL;
    let mut glyphs = input.to_vec();
    glyphs.sort_by_key(|g| g.code);
    let num_glyphs = glyphs.len() + 1;

    let mut glyf_w = W::default();
    let mut loca_offsets = vec![0i32; num_glyphs + 1];
    for (i, g) in glyphs.iter().enumerate() {
        loca_offsets[i + 1] = glyf_w.length();
        glyf_w.bytes(&glyf_entry(g));
    }
    loca_offsets[num_glyphs] = glyf_w.length();
    let glyf = glyf_w.done();

    let mut loca_w = W::default();
    for &o in &loca_offsets {
        loca_w.u32(i64::from(o));
    }
    let loca = loca_w.done();

    let mut advances = vec![0i32; num_glyphs];
    let mut lsbs = vec![0i32; num_glyphs];
    for (i, g) in glyphs.iter().enumerate() {
        advances[i + 1] = g.adv * p;
        lsbs[i + 1] = g.xo * p;
    }
    let mut hmtx_w = W::default();
    for i in 0..num_glyphs {
        hmtx_w.u16(advances[i]).i16(lsbs[i]);
    }
    let hmtx = hmtx_w.done();

    let asc = ascent * p;
    let desc = -descent * p;
    let mut x_max = p;
    for g in &glyphs {
        for r in &g.rects {
            x_max = x_max.max((g.xo + r.x + r.w) * p);
        }
    }

    let mut head = W::default();
    head.u32(0x00010000);
    head.u32(0x00010000);
    // checkSumAdjustment, set once the whole file is written.
    head.u32(0);
    head.u32(0x5F0F3CF5);
    head.u16(0x000B);
    head.u16(UNITS_PER_EM);
    head.u32(0).u32(0);
    head.u32(0).u32(0);
    head.i16(0).i16(desc).i16(x_max).i16(asc);
    head.u16(0);
    head.u16(8);
    head.i16(2);
    // indexToLocFormat: the long loca written above.
    head.i16(1);
    head.i16(0);
    let head_t = head.done();

    let mut hhea = W::default();
    hhea.u32(0x00010000);
    hhea.i16(asc).i16(desc).i16(0);
    hhea.u16(max(&advances));
    hhea.i16(0).i16(0).i16(x_max);
    hhea.i16(1).i16(0).i16(0);
    hhea.i16(0).i16(0).i16(0).i16(0);
    hhea.i16(0);
    hhea.u16(num_glyphs as i32);
    let hhea_t = hhea.done();

    let mut max_points = 4;
    let mut max_contours = 1;
    for g in &glyphs {
        max_points = max_points.max(g.rects.len() as i32 * 4);
        max_contours = max_contours.max(g.rects.len() as i32);
    }
    let mut maxp = W::default();
    maxp.u32(0x00010000);
    maxp.u16(num_glyphs as i32).u16(max_points).u16(max_contours);
    maxp.u16(0).u16(0);
    maxp.u16(2).u16(0);
    maxp.u16(0).u16(0).u16(0);
    maxp.u16(0).u16(0);
    maxp.u16(0).u16(0);
    let maxp_t = maxp.done();

    // Glyph ids follow code-point order, so each run of consecutive code points is one segment.
    let mut segs: Vec<[i32; 3]> = Vec::new();
    for (i, g) in glyphs.iter().enumerate() {
        let code = g.code;
        let id = i as i32 + 1;
        match segs.last_mut() {
            Some(last) if code == last[1] + 1 && ((id - code) & 0xFFFF) == last[2] => last[1] = code,
            _ => segs.push([code, code, (id - code) & 0xFFFF]),
        }
    }
    // The format requires a final 0xFFFF segment.
    segs.push([0xFFFF, 0xFFFF, 1]);
    let seg_count = segs.len() as i32;
    let mut sub = W::default();
    sub.u16(4).u16(16 + seg_count * 8).u16(0);
    sub.u16(seg_count * 2);
    let entry_sel = (f64::from(seg_count).ln() / 2f64.ln()).floor() as i32;
    let search_range = 2 * 2f64.powi(entry_sel) as i32;
    sub.u16(search_range).u16(entry_sel).u16(seg_count * 2 - search_range);
    for s in &segs {
        sub.u16(s[1]);
    }
    sub.u16(0);
    for s in &segs {
        sub.u16(s[0]);
    }
    for s in &segs {
        sub.u16(s[2]);
    }
    for _ in 0..seg_count {
        sub.u16(0);
    }
    let mut cmap = W::default();
    cmap.u16(0).u16(1);
    cmap.u16(3).u16(1).u32(12);
    cmap.bytes(&sub.done());
    let cmap_t = cmap.done();

    let squeezed: String =
        family.chars().filter(|&c| !matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')).collect();
    let names: [(i32, String); 6] = [
        (1, family.to_string()),
        (2, "Regular".to_string()),
        (3, format!("{family}-bitmap")),
        (4, family.to_string()),
        (5, "Version 1.0".to_string()),
        (6, squeezed),
    ];
    let mut name = W::default();
    name.u16(0).u16(names.len() as i32).u16(6 + names.len() as i32 * 12);
    let mut str_off = 0;
    let blobs: Vec<Vec<u8>> = names.iter().map(|(_, s)| utf16be(s)).collect();
    for (i, (id, _)) in names.iter().enumerate() {
        name.u16(3).u16(1).u16(0x0409).u16(*id);
        name.u16(blobs[i].len() as i32).u16(str_off);
        str_off += blobs[i].len() as i32;
    }
    for b in &blobs {
        name.bytes(b);
    }
    let name_t = name.done();

    let mut post = W::default();
    post.u32(0x00030000);
    post.u32(0);
    post.i16(0).i16(0);
    post.u32(1);
    post.u32(0).u32(0).u32(0).u32(0);
    let post_t = post.done();

    let adv_sum: i64 = advances.iter().map(|&a| i64::from(a)).sum();
    let mut os2 = W::default();
    os2.u16(4);
    os2.i16((adv_sum / num_glyphs as i64) as i32);
    os2.u16(700);
    os2.u16(5);
    os2.u16(0);
    os2.i16(p * 5).i16(p * 7).i16(0).i16(0);
    os2.i16(p * 5).i16(p * 7).i16(0).i16(p * 5);
    os2.i16(p).i16(p * 4);
    os2.i16(0);
    for _ in 0..10 {
        os2.u8(0);
    }
    os2.u32(1).u32(0).u32(0).u32(0);
    os2.tag("RSC ");
    os2.u16(0x0040);
    os2.u16(glyphs[0].code);
    os2.u16(glyphs[glyphs.len() - 1].code);
    os2.i16(asc).i16(desc).i16(0);
    os2.u16(asc).u16(descent * p);
    os2.u32(1).u32(0);
    os2.i16(p * 5).i16(asc);
    os2.u16(0x20).u16(0x20);
    os2.u16(1);
    let os2_t = os2.done();

    let tags = ["OS/2", "cmap", "glyf", "head", "hhea", "hmtx", "loca", "maxp", "name", "post"];
    let data: [&[u8]; 10] = [&os2_t, &cmap_t, &glyf, &head_t, &hhea_t, &hmtx, &loca, &maxp_t, &name_t, &post_t];

    let n = tags.len() as i32;
    let entry_selector = (f64::from(n).ln() / 2f64.ln()).floor() as i32;
    let search_range_t = 2f64.powi(entry_selector) as i32 * 16;
    let mut out = W::default();
    out.u32(0x00010000);
    out.u16(n).u16(search_range_t).u16(entry_selector).u16(n * 16 - search_range_t);

    let mut offsets = [0i32; 10];
    let mut offset = 12 + n * 16;
    for i in 0..n as usize {
        offsets[i] = offset;
        offset += data[i].len() as i32 + ((4 - (data[i].len() as i32 % 4)) % 4);
    }
    for i in 0..n as usize {
        out.tag(tags[i]).u32(checksum(data[i])).u32(i64::from(offsets[i])).u32(data[i].len() as i64);
    }
    for d in data {
        out.bytes(d).align4();
    }
    let mut file = out.done();

    let head_offset = offsets[3] as usize;
    // The spec's whole-file checksum, taken while the field is still zero.
    let adj = (0xB1B0AFBAi64 - checksum(&file)) & 0xFFFFFFFF;
    file[head_offset + 8] = (adj >> 24) as u8;
    file[head_offset + 9] = (adj >> 16) as u8;
    file[head_offset + 10] = (adj >> 8) as u8;
    file[head_offset + 11] = adj as u8;
    file
}

#[derive(Default)]
struct W {
    buf: Vec<u8>,
}

impl W {
    fn u8(&mut self, v: i32) -> &mut W {
        self.buf.push(v as u8);
        self
    }

    fn u16(&mut self, v: i32) -> &mut W {
        self.u8(v >> 8).u8(v)
    }

    fn i16(&mut self, v: i32) -> &mut W {
        self.u16(if v < 0 { v + 0x10000 } else { v })
    }

    fn u32(&mut self, v: i64) -> &mut W {
        self.u16(((v as u64 >> 16) & 0xFFFF) as i32).u16((v & 0xFFFF) as i32)
    }

    fn tag(&mut self, s: &str) -> &mut W {
        for &b in &s.as_bytes()[..4] {
            self.u8(i32::from(b));
        }
        self
    }

    fn bytes(&mut self, b: &[u8]) -> &mut W {
        self.buf.extend_from_slice(b);
        self
    }

    fn align4(&mut self) -> &mut W {
        while !self.buf.len().is_multiple_of(4) {
            self.u8(0);
        }
        self
    }

    fn length(&self) -> i32 {
        self.buf.len() as i32
    }

    fn done(&self) -> Vec<u8> {
        self.buf.clone()
    }
}

fn checksum(d: &[u8]) -> i64 {
    let mut sum: i64 = 0;
    let mut i = 0;
    while i < d.len() {
        let at = |k: usize| if k < d.len() { i64::from(d[k]) } else { 0 };
        let v = (i64::from(d[i]) << 24) | (at(i + 1) << 16) | (at(i + 2) << 8) | at(i + 3);
        sum = (sum + v) & 0xFFFFFFFF;
        i += 4;
    }
    sum
}

fn utf16be(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|c| c.to_be_bytes()).collect()
}

fn glyf_entry(g: &GlyphSpec) -> Vec<u8> {
    if g.rects.is_empty() {
        return Vec::new();
    }
    let p = UNITS_PER_PIXEL;
    let n = g.rects.len();
    let x0: Vec<i32> = g.rects.iter().map(|r| (g.xo + r.x) * p).collect();
    let x1: Vec<i32> = g.rects.iter().map(|r| (g.xo + r.x + r.w) * p).collect();
    let y0: Vec<i32> = g.rects.iter().map(|r| (g.yo - r.y - r.h) * p).collect();
    let y1: Vec<i32> = g.rects.iter().map(|r| (g.yo - r.y) * p).collect();
    let mut xs = vec![0; n * 4];
    let mut ys = vec![0; n * 4];
    for i in 0..n {
        xs[i * 4] = x0[i];
        ys[i * 4] = y0[i];
        xs[i * 4 + 1] = x0[i];
        ys[i * 4 + 1] = y1[i];
        xs[i * 4 + 2] = x1[i];
        ys[i * 4 + 2] = y1[i];
        xs[i * 4 + 3] = x1[i];
        ys[i * 4 + 3] = y0[i];
    }
    let mut w = W::default();
    w.i16(n as i32);
    w.i16(min(&x0)).i16(min(&y0)).i16(max(&x1)).i16(max(&y1));
    for i in 0..n {
        w.u16(i as i32 * 4 + 3);
    }
    w.u16(0);
    for _ in 0..xs.len() {
        w.u8(0x01);
    }
    let mut prev = 0;
    for &x in &xs {
        w.i16(x - prev);
        prev = x;
    }
    prev = 0;
    for &y in &ys {
        w.i16(y - prev);
        prev = y;
    }
    w.align4().done()
}

fn min(a: &[i32]) -> i32 {
    a.iter().copied().fold(a[0], i32::min)
}

fn max(a: &[i32]) -> i32 {
    a.iter().copied().fold(a[0], i32::max)
}
