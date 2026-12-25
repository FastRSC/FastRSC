//! The PNG and JPEG writers against the JDK's (tests/java/ImageVectors.java): every file byte for byte.

use fastrsc_imageio::{Image, Raster, jpeg, png, png_with_quality};
use fastrsc_java::{Lcg, Random};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

/// `ImageVectors.argb`.
fn argb(kind: &str, w: usize, h: usize, seed: i64) -> Vec<u32> {
    let mut r = Lcg::new(seed);
    let mut p = vec![0u32; w * h];
    match kind {
        "random" => {
            for x in &mut p {
                *x = r.next_int() as u32;
            }
        }
        "flat" => {
            p.fill(r.next_int() as u32);
            let n = 1 + r.next_int_bound(6);
            for _ in 0..n {
                let x0 = r.next_int_bound(w as i32) as usize;
                let y0 = r.next_int_bound(h as i32) as usize;
                let x1 = x0 + 1 + r.next_int_bound((w - x0) as i32) as usize;
                let y1 = y0 + 1 + r.next_int_bound((h - y0) as i32) as usize;
                let a = match r.next_int_bound(3) {
                    0 => 0,
                    1 => 255,
                    _ => r.next_int_bound(256) as u32,
                };
                let c = (r.next_int() as u32 & 0xFF_FFFF) | (a << 24);
                for y in y0..y1 {
                    p[y * w + x0..y * w + x1].fill(c);
                }
            }
        }
        "gradient" | "noise" => {
            let noise = kind == "noise";
            let r0 = r.next_int_bound(256) as usize;
            let g0 = r.next_int_bound(256) as usize;
            let b0 = r.next_int_bound(256) as usize;
            for y in 0..h {
                for x in 0..w {
                    let mut red = ((r0 + x * 255 / (w - 1).max(1)) & 255) as i32;
                    let mut green = ((g0 + y * 255 / (h - 1).max(1)) & 255) as i32;
                    let mut blue = ((b0 + (x + y) * 3) & 255) as i32;
                    let mut a = ((x + y) * 255 / (w + h - 2).max(1)) as i32;
                    if noise {
                        red = (red + r.next_int_bound(17) - 8).clamp(0, 255);
                        green = (green + r.next_int_bound(17) - 8).clamp(0, 255);
                        blue = (blue + r.next_int_bound(17) - 8).clamp(0, 255);
                        a = 255;
                    }
                    p[y * w + x] = ((a << 24) | (red << 16) | (green << 8) | blue) as u32;
                }
            }
        }
        other => panic!("kind {other}"),
    }
    p
}

/// `ImageVectors.image`'s raster: the ints as they are, or each pixel's bytes in the type's order.
enum Pixels {
    Ints(Vec<u32>),
    Bytes(Vec<u8>),
}

fn pixels(kind: &str, ty: &str, w: usize, h: usize, seed: i64) -> Pixels {
    let p = argb(kind, w, h, seed);
    match ty {
        "INT_ARGB" | "INT_RGB" => Pixels::Ints(p),
        "3BYTE_BGR" => Pixels::Bytes(p.iter().flat_map(|&x| [x as u8, (x >> 8) as u8, (x >> 16) as u8]).collect()),
        "4BYTE_ABGR" => {
            Pixels::Bytes(p.iter().flat_map(|&x| [(x >> 24) as u8, x as u8, (x >> 8) as u8, (x >> 16) as u8]).collect())
        }
        other => panic!("type {other}"),
    }
}

fn image<'a>(ty: &str, w: usize, h: usize, pixels: &'a Pixels) -> Image<'a> {
    let raster = match (ty, pixels) {
        ("INT_ARGB", Pixels::Ints(p)) => Raster::IntArgb(p),
        ("INT_RGB", Pixels::Ints(p)) => Raster::IntRgb(p),
        ("3BYTE_BGR", Pixels::Bytes(p)) => Raster::ThreeByteBgr(p),
        ("4BYTE_ABGR", Pixels::Bytes(p)) => Raster::FourByteAbgr(p),
        _ => panic!("type {ty}"),
    };
    Image { width: w, height: h, raster }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn the_writers_write_the_jdks_files() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/images.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {}", path.display(), e));
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(lines.iter().filter(|l| l[0] == "png").count(), 1152);
    assert_eq!(lines.iter().filter(|l| l[0] == "jpeg").count(), 512);
    let mut failed = Vec::new();
    let mut held: Option<(String, Pixels)> = None;
    for l in &lines {
        let [format, ty, kind, w, h, seed, quality, length, sha, whole] = l[..] else {
            panic!("a line of {}", l.len())
        };
        let (w, h, seed): (usize, usize, i64) = (w.parse().unwrap(), h.parse().unwrap(), seed.parse().unwrap());
        let key = format!("{ty} {kind} {w}x{h} seed {seed}");
        if held.as_ref().is_none_or(|(k, _)| *k != key) {
            held = Some((key.clone(), pixels(kind, ty, w, h, seed)));
        }
        let img = image(ty, w, h, &held.as_ref().unwrap().1);
        let file = match (format, quality) {
            ("png", "default") => png(&img),
            ("png", q) => png_with_quality(&img, q.parse().unwrap()),
            ("jpeg", q) => jpeg(&img, q.parse().unwrap()),
            _ => panic!("format {format}"),
        };
        let ok = file.len().to_string() == length
            && hex(&Sha256::digest(&file)) == sha
            && (whole == "-" || hex(&file) == whole);
        if !ok {
            failed.push(format!("{format} {key} quality {quality}: {} bytes, the JDK's {length}", file.len()));
        }
    }
    assert!(failed.is_empty(), "{} of {} differ:\n{}", failed.len(), lines.len(), failed.join("\n"));
}

#[test]
#[should_panic(expected = "deflate: level 3")]
fn a_quality_past_the_levels_zip_holds_panics() {
    png_with_quality(&Image { width: 1, height: 1, raster: Raster::IntRgb(&[0]) }, 0.62);
}
