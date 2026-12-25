//! The Java's AWT painting of a generated sleep word's colourful picture (`Captcha.render`, `Captcha.picture`), and
//! the PNG the JDK writes of it: the letters are the sleep word font's glyphs as AWT draws them, baked into
//! glyphs.txt by SleepGlyphs.java beside it, each pasted where `drawString` puts it; the PNG is `Captcha.Png`'s,
//! deflated by [`fastrsc_java::zip::deflate`], the JDK's zlib. Pure: the same bytes on every host and target.
//!
//! Only the font glyphs.txt was baked from is painted with: [`AwtPainter::paints_with`] says whether a font file is
//! it. The [`super::sleepword_strategies::Lettering`] strategies' pictures, which AWT fills as turned and slanted
//! shapes, are painted by [`lettering::LetteringPainter`].

pub mod lettering;
pub mod outline;
pub mod raster;

use super::captcha::{Painter, Picture};
use super::sleep_image;
use super::sleepword_strategy::Drawn;
use crate::fault::Fault;
use fastrsc_java::zip;

const GLYPHS: &str = include_str!("glyphs.txt");

/// The picture's size: `new BufferedImage(255 - 10, 40, TYPE_INT_RGB)` (Captcha.java:247).
pub const WIDTH: usize = 245;
pub const HEIGHT: usize = 40;

/// Where the first letter is drawn from (Captcha.java:359).
const LEFT: i32 = 10;

/// `Captcha.COLOURS` (Captcha.java:31-33): AWT's green, white, red, pink, cyan, magenta and yellow.
const COLOURS: [u32; 7] = [0x00FF00, 0xFFFFFF, 0xFF0000, 0xFFAFAF, 0x00FFFF, 0xFF00FF, 0xFFFF00];

/// The sizes a font is drawn at, `25 + nextInt(11)` (Captcha.java:389-397), and the characters baked at each.
const SMALLEST: i32 = 25;
const LARGEST: i32 = 35;
const FIRST: u16 = b' ' as u16;
const LAST: u16 = b'~' as u16;
const CHARACTERS: usize = (LAST - FIRST + 1) as usize;

/// One character at one size as `drawString` draws it from a pen: the pixels it sets, from (x, y) off the pen, row
/// after row, bit i of a row the pixel i to the right; and the pen's advance, `FontMetrics.charWidth`.
#[derive(Clone, Debug, Default)]
struct Glyph {
    advance: i32,
    x: i32,
    y: i32,
    width: usize,
    rows: Vec<u64>,
}

/// The painter of the Java's `JvmPlatform`, whose `Captcha` paints with AWT.
pub struct AwtPainter {
    glyphs: Vec<Glyph>,
}

impl Default for AwtPainter {
    fn default() -> AwtPainter {
        AwtPainter::new()
    }
}

impl AwtPainter {
    pub fn new() -> AwtPainter {
        let mut glyphs = vec![Glyph::default(); (LARGEST - SMALLEST + 1) as usize * CHARACTERS];
        let mut read = 0;
        for line in GLYPHS.lines().filter_map(|l| l.strip_prefix("glyph ")) {
            let f: Vec<&str> = line.split(' ').collect();
            let int = |i: usize| -> i32 { f[i].parse().expect("glyphs.txt's numbers") };
            let (size, code) = (int(0), int(1) as u16);
            let width = int(5) as usize;
            let rows: Vec<u64> = f.get(7).map_or(Vec::new(), |rows| {
                rows.split(',')
                    .map(|row| {
                        let packed = u64::from_str_radix(row, 16).expect("glyphs.txt's rows");
                        let padded = row.len() * 4;
                        (0..width).filter(|&x| (packed >> (padded - 1 - x)) & 1 != 0).fold(0, |r, x| r | 1 << x)
                    })
                    .collect()
            });
            assert_eq!(rows.len(), int(6) as usize, "glyphs.txt: size {size}, character {code}");
            glyphs[index(size, code).expect("glyphs.txt's sizes and characters")] =
                Glyph { advance: int(2), x: int(3), y: int(4), width, rows };
            read += 1;
        }
        assert_eq!(read, glyphs.len(), "glyphs.txt holds every size of every character");
        AwtPainter { glyphs }
    }

    /// Whether `file` is the font file the glyphs were baked from: its length and CRC-32, glyphs.txt's `font` line.
    pub fn paints_with(file: &[u8]) -> bool {
        let line = GLYPHS.lines().find_map(|l| l.strip_prefix("font ")).expect("glyphs.txt's font");
        let (length, crc) = line.split_once(' ').expect("glyphs.txt's font");
        length == file.len().to_string() && crc == format!("{:08x}", zip::crc32(0, file))
    }

    /// `Captcha.picture` (Captcha.java:343-366): black, then each letter in its colour, in the font its draw picked
    /// at that font's size, on its baseline, the pen moving on by the letter's advance and its gap; what falls
    /// outside the picture is not drawn.
    pub fn picture(&self, sizes: &[i32], drawing: &super::captcha::Drawing) -> Result<Picture, Fault> {
        let mut argb = vec![0xFF00_0000u32 as i32; WIDTH * HEIGHT];
        let mut pen = LEFT;
        for (i, unit) in drawing.word.encode_utf16().enumerate() {
            let colour = COLOURS[drawing.colour[i] as usize] | 0xFF00_0000;
            let size = sizes[drawing.font[i] as usize];
            let glyph = index(size, unit).map(|k| &self.glyphs[k]).ok_or_else(|| {
                Fault::not_built(format!("Captcha.paint: U+{unit:04X} at size {size} is not one of the glyphs baked"))
            })?;
            let top = drawing.baseline[i] + glyph.y;
            for (dy, row) in glyph.rows.iter().enumerate() {
                let y = top + dy as i32;
                if !(0..HEIGHT as i32).contains(&y) {
                    continue;
                }
                for dx in (0..glyph.width).filter(|&dx| (row >> dx) & 1 != 0) {
                    let x = pen + glyph.x + dx as i32;
                    if (0..WIDTH as i32).contains(&x) {
                        argb[y as usize * WIDTH + x as usize] = colour as i32;
                    }
                }
            }
            pen = pen.wrapping_add(glyph.advance).wrapping_add(drawing.gap[i]);
        }
        Ok(Picture { width: WIDTH, height: HEIGHT, argb })
    }
}

impl Painter for AwtPainter {
    /// The custom client's PNG of the picture (`Captcha.render`, and `SleepImage.png`, which writes the same bytes of
    /// it), or an authentic client's run-length image of it (`SleepImage.runLength`).
    fn paint(&self, drawn: &Drawn, custom: bool) -> Result<Vec<u8>, Fault> {
        match drawn {
            Drawn::Colourful { sizes, drawing } => {
                let picture = self.picture(sizes, drawing)?;
                if custom { Ok(png(&picture)) } else { sleep_image::run_length(&picture) }
            }
            Drawn::Lettering(_) => Err(Fault::not_built(
                "SleepwordStrategies.Lettering.paint: the lettering is painted by the lettering painter",
            )),
        }
    }
}

fn index(size: i32, unit: u16) -> Option<usize> {
    ((SMALLEST..=LARGEST).contains(&size) && (FIRST..=LAST).contains(&unit))
        .then(|| (size - SMALLEST) as usize * CHARACTERS + usize::from(unit - FIRST))
}

/// The most bytes of an IDAT chunk (Captcha.java:262).
const IDAT_MAX: usize = 32768;

/// `Captcha.Png.encode` (Captcha.java:270-308), as the JDK's `ImageIO` writes an opaque RGB picture: the signature;
/// IHDR of 8-bit RGB, not interlaced; the rows each with filter 0, deflated at level 4 into IDAT chunks of at most
/// 32 KiB; IEND.
pub fn png(picture: &Picture) -> Vec<u8> {
    let mut raw = Vec::with_capacity(picture.height * (1 + picture.width * 3));
    for row in picture.argb.chunks(picture.width) {
        raw.push(0);
        for &v in row {
            raw.extend_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
    }
    let deflated = zip::deflate(4, &raw);
    let mut out = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(picture.width as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(picture.height as u32).to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 2;
    chunk(&mut out, b"IHDR", &ihdr);
    for idat in deflated.chunks(IDAT_MAX) {
        chunk(&mut out, b"IDAT", idat);
    }
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&zip::crc32(zip::crc32(0, kind), data).to_be_bytes());
}
