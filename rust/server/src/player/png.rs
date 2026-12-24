//! A PNG file's pixels as the JDK's `ImageIO.read` and `BufferedImage.getRGB` give them, for the pictures
//! [`super::captcha`] reads: a prerendered sleep word's and a kept one's. Eight bits a sample or fewer, not
//! interlaced; what else the JDK reads (sixteen bits a sample, an interlaced file, a transparent colour of a file
//! without a palette, the other formats) is refused by name.

use super::captcha::{Picture, Reader};
use crate::fault::Fault;
use std::io::Read;

const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// What reads a picture file: a PNG's pixels; none for a file that is no picture, or a PNG that does not read
/// through, which the JDK's reader throws at.
pub struct PngReader;

impl Reader for PngReader {
    fn read(&self, file: &[u8]) -> Result<Option<Picture>, Fault> {
        if !file.starts_with(&SIGNATURE) {
            return match other_format(file) {
                Some(format) => Err(not_read(&format!("a {format} file"))),
                None => Ok(None),
            };
        }
        match decode(file) {
            Ok(picture) => Ok(Some(picture)),
            Err(Refused::NotBuilt(what)) => Err(not_read(what)),
            Err(Refused::Broken) => Ok(None),
        }
    }
}

fn not_read(what: &str) -> Fault {
    Fault::not_built(format!(
        "Captcha.runLength: ImageIO's reading of {what} is not built; a sleep word's picture is an 8-bit PNG, not interlaced"
    ))
}

/// The other formats the JDK's `ImageIO` reads, by their first bytes.
fn other_format(file: &[u8]) -> Option<&'static str> {
    if file.starts_with(b"GIF8") {
        Some("GIF")
    } else if file.starts_with(&[0xff, 0xd8]) {
        Some("JPEG")
    } else if file.starts_with(b"BM") {
        Some("BMP")
    } else if file.starts_with(b"II*\0") || file.starts_with(b"MM\0*") {
        Some("TIFF")
    } else {
        None
    }
}

enum Refused {
    NotBuilt(&'static str),
    Broken,
}

fn decode(file: &[u8]) -> Result<Picture, Refused> {
    let mut at = SIGNATURE.len();
    let mut header: Option<(usize, usize, u8, u8)> = None;
    let mut palette: Vec<u8> = Vec::new();
    let mut alpha: Option<Vec<u8>> = None;
    let mut data: Vec<u8> = Vec::new();
    loop {
        let head = file.get(at..at + 8).ok_or(Refused::Broken)?;
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let body = file.get(at + 8..at + 8 + length).ok_or(Refused::Broken)?;
        match &head[4..8] {
            b"IHDR" => {
                if length != 13 {
                    return Err(Refused::Broken);
                }
                let width = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
                let height = u32::from_be_bytes([body[4], body[5], body[6], body[7]]) as usize;
                if width == 0 || height == 0 || width > 1 << 16 || height > 1 << 16 {
                    return Err(Refused::Broken);
                }
                if body[12] != 0 {
                    return Err(Refused::NotBuilt("an interlaced PNG"));
                }
                if body[8] == 16 {
                    return Err(Refused::NotBuilt("a PNG of sixteen bits a sample"));
                }
                header = Some((width, height, body[8], body[9]));
            }
            b"PLTE" => palette = body.to_vec(),
            b"tRNS" => alpha = Some(body.to_vec()),
            b"IDAT" => data.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + length;
    }
    let (width, height, depth, colour) = header.ok_or(Refused::Broken)?;
    let channels = match (colour, depth) {
        (0, 1 | 2 | 4 | 8) | (3, 1 | 2 | 4 | 8) => 1,
        (2, 8) => 3,
        (4, 8) => 2,
        (6, 8) => 4,
        _ => return Err(Refused::Broken),
    };
    if alpha.is_some() && colour != 3 {
        return Err(Refused::NotBuilt("a PNG with a transparent colour and no palette"));
    }
    if colour == 3 && palette.is_empty() {
        return Err(Refused::Broken);
    }
    let stride = (width * channels * usize::from(depth)).div_ceil(8);
    let mut raw = Vec::with_capacity((stride + 1) * height);
    flate2::read::ZlibDecoder::new(&data[..])
        .take(((stride + 1) * height) as u64)
        .read_to_end(&mut raw)
        .map_err(|_| Refused::Broken)?;
    if raw.len() != (stride + 1) * height {
        return Err(Refused::Broken);
    }
    let bpp = (channels * usize::from(depth)).div_ceil(8);
    let mut rows = vec![0u8; stride * height];
    for y in 0..height {
        let filter = raw[y * (stride + 1)];
        let line = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let left = if x >= bpp { rows[y * stride + x - bpp] } else { 0 };
            let up = if y > 0 { rows[(y - 1) * stride + x] } else { 0 };
            let corner = if x >= bpp && y > 0 { rows[(y - 1) * stride + x - bpp] } else { 0 };
            let predicted = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, corner),
                _ => return Err(Refused::Broken),
            };
            rows[y * stride + x] = line[x].wrapping_add(predicted);
        }
    }
    let grey = linear_grey_to_srgb();
    let opaque = |r: u8, g: u8, b: u8| argb(255, r, g, b);
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        let row = &rows[y * stride..(y + 1) * stride];
        for x in 0..width {
            let sample = |channel: usize| -> u8 {
                if depth == 8 {
                    row[x * channels + channel]
                } else {
                    let bit = x * usize::from(depth);
                    (row[bit / 8] >> (8 - usize::from(depth) - bit % 8)) & ((1 << depth) - 1)
                }
            };
            out.push(match colour {
                // Fewer than eight bits of grey are an index into an even ramp (`ImageTypeSpecifier.createGrayscale`).
                0 if depth < 8 => {
                    let v = (u32::from(sample(0)) * 255 / ((1 << depth) - 1)) as u8;
                    opaque(v, v, v)
                }
                // Eight are a linear grey, which `getRGB` takes to sRGB (`ComponentColorModel.getRGB`).
                0 => {
                    let v = grey[usize::from(sample(0))];
                    opaque(v, v, v)
                }
                2 => opaque(sample(0), sample(1), sample(2)),
                3 => {
                    let i = usize::from(sample(0));
                    let rgb = palette.get(i * 3..i * 3 + 3).ok_or(Refused::Broken)?;
                    let a = alpha.as_ref().and_then(|a| a.get(i)).copied().unwrap_or(255);
                    argb(a, rgb[0], rgb[1], rgb[2])
                }
                4 => {
                    let v = grey[usize::from(sample(0))];
                    argb(sample(1), v, v, v)
                }
                _ => argb(sample(3), sample(0), sample(1), sample(2)),
            });
        }
    }
    Ok(Picture { width, height, argb: out })
}

fn argb(a: u8, r: u8, g: u8, b: u8) -> i32 {
    i32::from_be_bytes([a, r, g, b])
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i32::from(a), i32::from(b), i32::from(c));
    let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// The JDK's table from a linear sample to sRGB (`ColorModel.getLinearRGB8TosRGB8LUT`).
fn linear_grey_to_srgb() -> [u8; 256] {
    let mut lut = [0u8; 256];
    for (i, out) in lut.iter_mut().enumerate() {
        let input = i as f32 / 255.0;
        let output = if input <= 0.003_130_8 {
            input * 12.92
        } else {
            1.055 * (f64::from(input).powf(1.0 / 2.4) as f32) - 0.055
        };
        *out = (output * 255.0 + 0.5).floor() as u8;
    }
    lut
}
