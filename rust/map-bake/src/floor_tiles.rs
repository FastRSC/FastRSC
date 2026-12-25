//! `FloorTiles`: a floor image cut into [`PX`]-pixel square tiles, `<image>.tiles/<level>/<column>_<row>.png`, level
//! 0 at full size and each next one half the last, until one tile holds the whole.

use std::io;
use std::path::Path;

use fastrsc_map2d::Argb;
use fastrsc_map2d::map_preview;

pub const PX: usize = 512;

/// The tiles' directory of an image's path.
pub fn dir(image_file: &str) -> String {
    let stem = image_file.strip_suffix(".png").unwrap_or_else(|| panic!("not a PNG: {image_file}"));
    format!("{stem}.tiles")
}

pub fn levels(mut w: usize, mut h: usize) -> i32 {
    let mut n = 1;
    while w > PX || h > PX {
        w = w.div_ceil(2);
        h = h.div_ceil(2);
        n += 1;
    }
    n
}

/// Every level's tiles of `img`, each written into every one of `dirs`.
pub fn write(img: &Argb, dirs: &[&Path]) -> io::Result<()> {
    let mut level = std::borrow::Cow::Borrowed(img);
    for k in 0..levels(img.width, img.height) {
        if k > 0 {
            level = std::borrow::Cow::Owned(half(&level));
        }
        let mut outs = Vec::new();
        for d in dirs {
            let out = d.join(k.to_string());
            std::fs::create_dir_all(&out)?;
            outs.push(out);
        }
        for t in tiles(level.width, level.height) {
            let png = map_preview::png(&cut(&level, &t));
            for out in &outs {
                std::fs::write(out.join(format!("{}_{}.png", t.column, t.row)), &png)?;
            }
        }
    }
    Ok(())
}

pub struct Tile {
    pub column: usize,
    pub row: usize,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// The tiles covering a `w` by `h` image, row by row.
pub fn tiles(w: usize, h: usize) -> Vec<Tile> {
    let mut out = Vec::new();
    let mut row = 0;
    while row * PX < h {
        let mut column = 0;
        while column * PX < w {
            let (x, y) = (column * PX, row * PX);
            out.push(Tile { column, row, x, y, w: PX.min(w - x), h: PX.min(h - y) });
            column += 1;
        }
        row += 1;
    }
    out
}

fn cut(img: &Argb, t: &Tile) -> Argb {
    let mut px = Vec::with_capacity(t.w * t.h);
    for y in 0..t.h {
        let at = (t.y + y) * img.width + t.x;
        px.extend_from_slice(&img.px[at..at + t.w]);
    }
    Argb { width: t.w, height: t.h, px }
}

/// The image at half its size, each pixel the alpha-weighted mean of the up to four it covers, each mean rounded half
/// up, and its alpha the mean of theirs; a pixel all four of whose are clear stays clear.
pub fn half(img: &Argb) -> Argb {
    let (w, h) = (img.width, img.height);
    let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
    let src = &img.px;
    let mut dst = vec![0u32; hw * hh];
    for y in 0..hh {
        let below = 2 * y + 1 < h;
        for x in 0..hw {
            let right = 2 * x + 1 < w;
            let i = 2 * y * w + 2 * x;
            let p = [
                src[i],
                if right { src[i + 1] } else { 0 },
                if below { src[i + w] } else { 0 },
                if right && below { src[i + w + 1] } else { 0 },
            ];
            let n: u32 = (if right { 2 } else { 1 }) * (if below { 2 } else { 1 });
            let alpha = p.map(|q| q >> 24);
            let a: u32 = alpha.iter().sum();
            if a == 0 {
                continue;
            }
            let channel = |shift: u32| -> u32 { p.iter().zip(alpha).map(|(q, qa)| ((q >> shift) & 0xFF) * qa).sum() };
            let (r, g, b) = (channel(16), channel(8), channel(0));
            dst[y * hw + x] = (((2 * a + n) / (2 * n)) << 24)
                | (((2 * r + a) / (2 * a)) << 16)
                | (((2 * g + a) / (2 * a)) << 8)
                | ((2 * b + a) / (2 * a));
        }
    }
    Argb { width: hw, height: hh, px: dst }
}

#[cfg(test)]
mod tests {
    //! `FloorTilesTest.java`.

    use super::*;

    #[test]
    fn levels_halve_until_the_image_fits_one_tile() {
        assert_eq!(1, levels(PX, PX));
        assert_eq!(2, levels(PX + 1, 10));
        // A walls-lines floor: 6048 by 5664, then 3024, 1512, 756, 378.
        assert_eq!(5, levels(6048, 5664));
    }

    #[test]
    fn tiles_cover_the_level_from_its_top_left_the_last_ones_narrower() {
        let tiles = tiles(PX * 2 + 3, PX);
        assert_eq!(3, tiles.len());
        let t = &tiles[2];
        assert_eq!((2, 0, PX * 2, 0, 3, PX), (t.column, t.row, t.x, t.y, t.w, t.h));
    }

    #[test]
    fn half_is_the_alpha_weighted_mean_rounded_up() {
        let img = Argb { width: 3, height: 1, px: vec![0xFFFF_0000, 0x0000_0000, 0x8000_00FF] };
        let half = half(&img);
        assert_eq!(2, half.width);
        // Red over a clear pixel: still red, half as opaque, never darkened toward the clear pixel's black.
        assert_eq!(0x80FF_0000, half.px[0]);
        assert_eq!(0x8000_00FF, half.px[1]);
    }
}
