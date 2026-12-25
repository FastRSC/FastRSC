//! A letter's outline as the JDK on Linux makes it: `Font.deriveFont(size).deriveFont(tx)
//! .createGlyphVector(frc, letter).getOutline()`, the glyph loaded by the JDK's bundled FreeType unhinted
//! (freetypeScaler.c `getFTOutline`: `FT_LOAD_NO_HINTING | FT_LOAD_NO_BITMAP`) at the size and under the matrix the
//! JDK's scaler context takes from the glyph transform (freetypeScaler.c `createScalerContextNative`), and turned
//! into a path as `getGlyphGeneralPath` does. Only what the sleep word font needs is read: simple glyphs whose points
//! all lie on the curve, in a font that does not round its ppem; any other glyph or font is refused.

use crate::fault::Fault;

/// One step of a path, a `Path2D` segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Close,
}

/// The tables of a TrueType font the outlines are read from.
pub struct Font {
    data: Vec<u8>,
    units_per_em: i64,
    long_loca: bool,
    loca: usize,
    glyf: usize,
    cmap: usize,
    hmtx: usize,
    long_metrics: usize,
    glyphs: usize,
}

/// A glyph in font units: its contours' points, and how far its left edge is from its left side bearing.
struct Glyph {
    contours: Vec<Vec<(i64, i64)>>,
    shift: i64,
}

fn refused(what: impl Into<String>) -> Fault {
    Fault::not_built(format!("SleepwordStrategies.Lettering: {}", what.into()))
}

impl Font {
    pub fn parse(data: &[u8]) -> Result<Font, Fault> {
        let r = Reader(data);
        let tables = r.u16(4)? as usize;
        let find = |tag: &[u8; 4]| -> Result<usize, Fault> {
            (0..tables)
                .map(|i| 12 + 16 * i)
                .find(|&at| data.get(at..at + 4) == Some(&tag[..]))
                .map(|at| r.u32(at + 8).map(|o| o as usize))
                .unwrap_or_else(|| Err(refused(format!("the font has no {} table", String::from_utf8_lossy(tag)))))
        };
        let head = find(b"head")?;
        let maxp = find(b"maxp")?;
        let hhea = find(b"hhea")?;
        let font = Font {
            data: data.to_vec(),
            units_per_em: i64::from(r.u16(head + 18)?),
            long_loca: r.i16(head + 50)? != 0,
            loca: find(b"loca")?,
            glyf: find(b"glyf")?,
            cmap: find(b"cmap")?,
            hmtx: find(b"hmtx")?,
            long_metrics: r.u16(hhea + 34)? as usize,
            glyphs: r.u16(maxp + 4)? as usize,
        };
        // Bit 3 makes FreeType scale by a rounded ppem (ttobjs.c tt_size_reset).
        if r.u16(head + 16)? & 8 != 0 {
            return Err(refused("a font that rounds its ppem is not painted"));
        }
        if font.units_per_em == 0 {
            return Err(refused("a font of no units per em"));
        }
        Ok(font)
    }

    /// The glyph of `c` by the font's Unicode cmap (format 4, Windows' then Unicode's), 0 for none.
    fn glyph_index(&self, c: u16) -> Result<usize, Fault> {
        let r = Reader(&self.data);
        let n = r.u16(self.cmap + 2)? as usize;
        let records: Vec<(u16, u16, usize)> = (0..n)
            .map(|i| {
                let at = self.cmap + 4 + 8 * i;
                Ok((r.u16(at)?, r.u16(at + 2)?, self.cmap + r.u32(at + 4)? as usize))
            })
            .collect::<Result<_, Fault>>()?;
        let table = records
            .iter()
            .find(|&&(p, e, _)| p == 3 && e == 1)
            .or_else(|| records.iter().find(|&&(p, _, _)| p == 0))
            .map(|&(_, _, at)| at)
            .ok_or_else(|| refused("the font has no Unicode cmap"))?;
        if r.u16(table)? != 4 {
            return Err(refused("a cmap other than format 4"));
        }
        let segments = r.u16(table + 6)? as usize / 2;
        let ends = table + 14;
        let starts = ends + 2 * segments + 2;
        let deltas = starts + 2 * segments;
        let offsets = deltas + 2 * segments;
        for i in 0..segments {
            let end = r.u16(ends + 2 * i)?;
            if end < c {
                continue;
            }
            let start = r.u16(starts + 2 * i)?;
            if start > c {
                return Ok(0);
            }
            let delta = r.u16(deltas + 2 * i)?;
            let offset = r.u16(offsets + 2 * i)? as usize;
            if offset == 0 {
                return Ok(usize::from(c.wrapping_add(delta)));
            }
            let g = r.u16(offsets + 2 * i + offset + 2 * usize::from(c - start))?;
            return Ok(if g == 0 { 0 } else { usize::from(g.wrapping_add(delta)) });
        }
        Ok(0)
    }

    /// Glyph `g` as FreeType's TrueType loader reads it (ttgload.c `TT_Load_Simple_Glyph`).
    fn glyph(&self, g: usize) -> Result<Glyph, Fault> {
        let r = Reader(&self.data);
        if g >= self.glyphs {
            return Err(refused(format!("glyph {g} of a font of {}", self.glyphs)));
        }
        let (from, to) = if self.long_loca {
            (r.u32(self.loca + 4 * g)? as usize, r.u32(self.loca + 4 * g + 4)? as usize)
        } else {
            (2 * r.u16(self.loca + 2 * g)? as usize, 2 * r.u16(self.loca + 2 * g + 2)? as usize)
        };
        let lsb_at = if g < self.long_metrics {
            self.hmtx + 4 * g + 2
        } else {
            self.hmtx + 4 * self.long_metrics + 2 * (g - self.long_metrics)
        };
        let lsb = i64::from(r.i16(lsb_at)?);
        if from == to {
            return Ok(Glyph { contours: Vec::new(), shift: 0 });
        }
        let at = self.glyf + from;
        let contours = r.i16(at)?;
        if contours < 0 {
            return Err(refused(format!("glyph {g} is composite")));
        }
        let x_min = i64::from(r.i16(at + 2)?);
        let mut ends = Vec::with_capacity(contours as usize);
        for i in 0..contours as usize {
            ends.push(r.u16(at + 10 + 2 * i)? as usize);
        }
        let points = ends.last().map_or(0, |&e| e + 1);
        let instructions = at + 10 + 2 * contours as usize;
        let mut p = instructions + 2 + r.u16(instructions)? as usize;
        let mut flags = Vec::with_capacity(points);
        while flags.len() < points {
            let f = r.u8(p)?;
            p += 1;
            flags.push(f);
            if f & 8 != 0 {
                let repeat = r.u8(p)?;
                p += 1;
                for _ in 0..repeat {
                    flags.push(f);
                }
            }
        }
        flags.truncate(points);
        if flags.iter().any(|f| f & 1 == 0) {
            return Err(refused(format!("glyph {g} has points off the curve")));
        }
        let mut read = |short: u8, same: u8| -> Result<Vec<i64>, Fault> {
            let mut v = 0i64;
            let mut out = Vec::with_capacity(points);
            for &f in &flags {
                if f & short != 0 {
                    let d = i64::from(r.u8(p)?);
                    p += 1;
                    v += if f & same != 0 { d } else { -d };
                } else if f & same == 0 {
                    v += i64::from(r.i16(p)?);
                    p += 2;
                }
                out.push(v);
            }
            Ok(out)
        };
        let xs = read(2, 16)?;
        let ys = read(4, 32)?;
        let mut out = Vec::with_capacity(ends.len());
        let mut first = 0;
        for &end in &ends {
            if end < first || end >= points {
                return Err(refused(format!("glyph {g}'s contours are not in order")));
            }
            out.push((first..=end).map(|i| (xs[i], ys[i])).collect());
            first = end + 1;
        }
        Ok(Glyph { contours: out, shift: x_min - lsb })
    }

    /// The outline of `c` under the glyph transform `m` (`AffineTransform.getMatrix`: m00, m10, m01, m11), the
    /// size and the font's own transform in one, as `StandardGlyphVector` hands it to the strike
    /// (StandardGlyphVector.java `initFontData`): per contour a move to its first point, a line to each point after
    /// it and back to the first, and a close (freetypeScaler.c `addToGP`, ftoutln.c `FT_Outline_Decompose`).
    pub fn outline(&self, c: u16, m: [f64; 4]) -> Result<Vec<Seg>, Fault> {
        // createScalerContextNative: the size is the length of the matrix's y column, at least 1.
        let mut ptsz = euclidian(m[2], m[3]);
        if ptsz < 1.0 {
            ptsz = 1.0;
        }
        let size = (ptsz * 64.0) as i64;
        let fixed = |f: f64| -> i64 { ((f / ptsz) as f32 * 65536.0f32) as i64 };
        let xx = fixed(m[0]);
        let yx = -fixed(m[1]);
        let xy = -fixed(m[2]);
        let yy = fixed(m[3]);
        // FT_Set_Char_Size(face, 0, size, 72, 72): FT_Request_Metrics' nominal scales.
        let size = size.max(64);
        let scaled = (size * 72 + 36) / 72;
        let scale = div_fix(scaled, self.units_per_em);
        let glyph = self.glyph(self.glyph_index(c)?)?;
        let shift = mul_fix(glyph.shift, scale);
        let transformed = xx != 0x10000 || yy != 0x10000 || xy != 0 || yx != 0;
        let mut path = Vec::new();
        for contour in &glyph.contours {
            let points: Vec<(f64, f64)> = contour
                .iter()
                .map(|&(x, y)| {
                    let (mut x, mut y) = (mul_fix(x, scale) - shift, mul_fix(y, scale));
                    if transformed {
                        (x, y) = (mul_fix(x, xx) + mul_fix(y, xy), mul_fix(x, yx) + mul_fix(y, yy));
                    }
                    (f64::from(x as f32 / 64.0f32), f64::from(-(y as f32 / 64.0f32)))
                })
                .collect();
            let Some(&(x0, y0)) = points.first() else { continue };
            path.push(Seg::Move(x0, y0));
            for &(x, y) in &points[1..] {
                path.push(Seg::Line(x, y));
            }
            path.push(Seg::Line(x0, y0));
            path.push(Seg::Close);
        }
        Ok(path)
    }
}

/// freetypeScaler.c `euclidianDistance`.
fn euclidian(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    if a == 0.0 {
        return b;
    }
    if b == 0.0 {
        return a;
    }
    (a * a + b * b).sqrt()
}

/// FreeType's `FT_MulFix`: `a * b / 0x10000`, rounded half away from zero.
fn mul_fix(a: i64, b: i64) -> i64 {
    let ab = a * b;
    (ab + 0x8000 - i64::from(ab < 0)) >> 16
}

/// FreeType's `FT_DivFix`: `a * 0x10000 / b`, rounded.
fn div_fix(a: i64, b: i64) -> i64 {
    let negative = (a < 0) != (b < 0);
    let (a, b) = (a.unsigned_abs(), b.unsigned_abs());
    let q = ((a << 16) + (b >> 1)).checked_div(b).map_or(0x7FFF_FFFF, |q| q as i64);
    if negative { -q } else { q }
}

/// The path of a glyph's bounds, `Path2D.getBounds()`: the least and greatest coordinates of its points, floored and
/// ceiled as `RectangularShape.getBounds` does: (x, y, width, height).
pub fn bounds(path: &[Seg]) -> (i32, i32, i32, i32) {
    let mut b: Option<[f64; 4]> = None;
    for s in path {
        if let Seg::Move(x, y) | Seg::Line(x, y) = *s {
            let b = b.get_or_insert([x, x, y, y]);
            b[0] = b[0].min(x);
            b[1] = b[1].max(x);
            b[2] = b[2].min(y);
            b[3] = b[3].max(y);
        }
    }
    let [x0, x1, y0, y1] = b.unwrap_or([0.0; 4]);
    let (w, h) = (x1 - x0, y1 - y0);
    let (fx, fy) = (x0.floor(), y0.floor());
    let (cx, cy) = ((x0 + w).ceil(), (y0 + h).ceil());
    (fx as i32, fy as i32, (cx - fx) as i32, (cy - fy) as i32)
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&self, at: usize) -> Result<[u8; N], Fault> {
        self.0
            .get(at..at + N)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| refused("the font file ends inside a table"))
    }

    fn u8(&self, at: usize) -> Result<u8, Fault> {
        Ok(self.bytes::<1>(at)?[0])
    }

    fn u16(&self, at: usize) -> Result<u16, Fault> {
        Ok(u16::from_be_bytes(self.bytes(at)?))
    }

    fn i16(&self, at: usize) -> Result<i16, Fault> {
        Ok(i16::from_be_bytes(self.bytes(at)?))
    }

    fn u32(&self, at: usize) -> Result<u32, Fault> {
        Ok(u32::from_be_bytes(self.bytes(at)?))
    }
}
