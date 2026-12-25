//! `SleepwordStrategies.Lettering.paint` (SleepwordStrategies.java:141-209), the plain and noisy sleep words' one-bit
//! pictures as the JDK paints them on Linux: each letter's outline from the font ([`outline`]), filled and, bold,
//! stroked by AWT's rasterisers ([`raster`]) on a strip, squeezed onto the picture, and for a noisy one waved, crossed
//! by lines and specked; and the PNG `ImageIO` writes of it (`SleepImage.png`).

use super::outline::{self, Font, Seg};
use super::raster::{self, Bits, Spans};
use super::{IDAT_MAX, chunk};
use crate::fault::Fault;
use crate::player::captcha::{Painter, Picture};
use crate::player::sleep_image::{self, HEIGHT, WIDTH};
use crate::player::sleepword_strategies::LetteringDrawing;
use crate::player::sleepword_strategy::Drawn;
use fastrsc_java::{number, zip};

/// The strip a word is set on before it is squeezed, and the letters' baseline on it (SleepwordStrategies.java:55-56).
const STRIP: i32 = 1024;
const BASELINE: i32 = 30;

/// The painter of the lettering strategies, with the fonts they draw in, in their order.
pub struct LetteringPainter {
    fonts: Vec<Font>,
}

impl LetteringPainter {
    /// One that draws in `fonts`, the font files' bytes; refuses a font its outlines are not read from.
    pub fn new(fonts: &[Vec<u8>]) -> Result<LetteringPainter, Fault> {
        if fonts.is_empty() {
            return Err(Fault::not_built(
                "SleepwordStrategies.Lettering: with no font it draws in the JDK's own, which depends on the host",
            ));
        }
        Ok(LetteringPainter { fonts: fonts.iter().map(|f| Font::parse(f)).collect::<Result<_, _>>()? })
    }

    /// The picture: white where a letter, a line or a speck is, black elsewhere, its last column black.
    pub fn bits(&self, d: &LetteringDrawing) -> Result<Bits, Fault> {
        let noise = d.wave != 0;
        let mut strip = Bits::new(STRIP, HEIGHT as i32);
        // Graphics2D's stroke, thin until the first bold letter sets a wide one, which every later fill keeps.
        let mut thin = true;
        let mut x = 0i32;
        let mut width = 0i32;
        for (l, c) in d.letters.iter().zip(d.word.encode_utf16()) {
            if x >= STRIP {
                break;
            }
            let font = self.fonts.get(l.font as usize).ok_or_else(|| {
                Fault::not_built(format!("SleepwordStrategies.Lettering: font {} of {}", l.font, self.fonts.len()))
            })?;
            let glyph = font.outline(c, matrix(l.size, l.turn, l.slant))?;
            let (bx, _, bw, _) = outline::bounds(&glyph);
            let tx = f64::from(x - bx);
            let ty = f64::from(BASELINE + l.lift);
            let placed: Vec<Seg> = glyph
                .iter()
                .map(|s| match *s {
                    Seg::Move(px, py) => Seg::Move(px + tx, py + ty),
                    Seg::Line(px, py) => Seg::Line(px + tx, py + ty),
                    Seg::Close => Seg::Close,
                })
                .collect();
            if thin {
                raster::fill_path(&mut strip, &placed)?;
            } else {
                let mut spans = Spans::new(&strip, true);
                spans.append(&placed);
                spans.fill(&mut strip)?;
            }
            if l.bold {
                thin = false;
                raster::stroke(&mut strip, &placed, f64::from(1.5f32))?;
            }
            width = width.max(x + bw + i32::from(l.bold));
            x = (x + bw + l.gap).max(0);
        }
        let width = width.min(STRIP);

        let (w, h) = (WIDTH as i32, HEIGHT as i32);
        let mut out = Bits::new(w, h);
        let room = w - 2 - d.left;
        let drawn = width.min(room);
        for y in 0..h {
            for x in 0..drawn {
                let from = if drawn == width { x } else { (i64::from(x) * i64::from(width) / i64::from(drawn)) as i32 };
                let to = d.left + x;
                let lifted = if noise {
                    let angle = 2.0 * std::f64::consts::PI * f64::from(to) / f64::from(d.period)
                        + f64::from(d.phase) * DEGREES_TO_RADIANS;
                    y - number::round(f64::from(d.wave) * angle.sin()) as i32
                } else {
                    y
                };
                if (0..h).contains(&lifted) && strip.get(from, lifted) {
                    out.set(to, y, true);
                }
            }
        }
        if noise {
            for &[x1, y1, x2, y2] in d.lines.as_chunks::<4>().0 {
                raster::line(&mut out, x1, y1, x2, y2)?;
            }
            for &[x, y] in d.specks.as_chunks::<2>().0 {
                out.set(x, y, true);
            }
            for &[x, y] in d.holes.as_chunks::<2>().0 {
                out.set(x, y, false);
            }
        }
        for y in 0..h {
            out.set(w - 1, y, false);
        }
        Ok(out)
    }
}

/// `Math.toRadians`' factor.
const DEGREES_TO_RADIANS: f64 = 0.017453292519943295;

/// The glyph transform, `AffineTransform.getMatrix` (m00, m10, m01, m11), of `deriveFont(size).deriveFont(shape)`,
/// `shape` a rotation by `turn` degrees then a shear of `slant / 4`, scaled by the size (`Font.getTransform`, then
/// `scale(size, size)`): AffineTransform's own arithmetic, a step that leaves the matrix alone taken as it does.
fn matrix(size: i32, turn: i32, slant: i32) -> [f64; 4] {
    let (mut m00, mut m01, mut m10, mut m11) = (1.0f64, 0.0f64, 0.0f64, 1.0f64);
    let mut rotated = false;
    let theta = f64::from(turn) * DEGREES_TO_RADIANS;
    let sin = theta.sin();
    let cos = theta.cos();
    if cos != 1.0 {
        m00 = cos;
        m01 = -sin;
        m10 = sin;
        m11 = cos;
        rotated = true;
    }
    let shx = f64::from(slant) * 0.25;
    if rotated {
        let (a, b) = (m00, m01);
        m00 = a + b * 0.0;
        m01 = a * shx + b;
        let (a, b) = (m10, m11);
        m10 = a + b * 0.0;
        m11 = a * shx + b;
    } else {
        m01 = shx;
    }
    let s = f64::from(size as f32);
    [m00 * s, m10 * s, m01 * s, m11 * s]
}

impl Painter for LetteringPainter {
    fn paint(&self, drawn: &Drawn, custom: bool) -> Result<Vec<u8>, Fault> {
        let Drawn::Lettering(d) = drawn else {
            return Err(Fault::not_built("the lettering painter paints the lettering strategies alone"));
        };
        let bits = self.bits(d)?;
        if custom { Ok(png(&bits)) } else { sleep_image::run_length(&picture(&bits)) }
    }
}

/// The picture as `getRGB` reads it: opaque white and black.
pub fn picture(bits: &Bits) -> Picture {
    let argb = bits.white.iter().map(|&w| if w { -1 } else { 0xFF00_0000u32 as i32 }).collect();
    Picture { width: bits.width as usize, height: bits.height as usize, argb }
}

/// `SleepImage.png`, as `ImageIO` writes a `TYPE_BYTE_BINARY` picture: the signature; IHDR of 1-bit grey, not
/// interlaced; the rows each with filter 0, eight pixels a byte from the most significant bit, deflated at level 4
/// into IDAT chunks of at most 32 KiB; IEND.
pub fn png(bits: &Bits) -> Vec<u8> {
    let (w, h) = (bits.width as usize, bits.height as usize);
    let row = w.div_ceil(8);
    let mut raw = vec![0u8; h * (1 + row)];
    for y in 0..h {
        for x in 0..w {
            if bits.white[y * w + x] {
                raw[y * (1 + row) + 1 + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    let deflated = zip::deflate(4, &raw);
    let mut out = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(w as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(h as u32).to_be_bytes());
    ihdr[8] = 1;
    ihdr[9] = 0;
    chunk(&mut out, b"IHDR", &ihdr);
    for idat in deflated.chunks(IDAT_MAX) {
        chunk(&mut out, b"IDAT", idat);
    }
    chunk(&mut out, b"IEND", &[]);
    out
}
