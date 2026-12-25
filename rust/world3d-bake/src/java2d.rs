//! What the bakers take from the JDK's imaging beyond the PNG writer: `Graphics.drawImage` of an ARGB image over a
//! cleared ARGB one (Java2D's `IntArgb` to `IntArgb` source-over loop, its 8-bit multiply and divide tables),
//! `Image.getScaledInstance` with `SCALE_AREA_AVERAGING` drawn the same way (`AreaAveragingScaleFilter`), and
//! `Math.hypot` (`StrictMath.hypot`, `FdLibm.Hypot`).

use std::sync::LazyLock;

use fastrsc_client_render::image::IntImage;
use fastrsc_java::number::round_float;

/// `mul8table` and `div8table` of Java2D's `AlphaMath.c`.
struct Tables {
    mul8: Vec<[u8; 256]>,
    div8: Vec<[u8; 256]>,
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let mut mul8 = vec![[0u8; 256]; 256];
    let mut div8 = vec![[0u8; 256]; 256];
    for i in 1..256u32 {
        let inc = (i << 16) + (i << 8) + i;
        let mut val = inc + (1 << 23);
        for j in 1..256 {
            mul8[i as usize][j] = (val >> 24) as u8;
            val += inc;
        }
    }
    for i in 1..256u32 {
        let inc = ((0xffu32 << 24) + i / 2) / i;
        let mut val = 1u32 << 23;
        for j in 0..i {
            div8[i as usize][j as usize] = (val >> 24) as u8;
            val += inc;
        }
        for j in i..256 {
            div8[i as usize][j as usize] = 255;
        }
    }
    Tables { mul8, div8 }
});

/// A non-premultiplied ARGB pixel drawn source-over onto a cleared one: its colour multiplied by its alpha and divided
/// again through the tables where it is translucent.
pub fn over_clear(argb: u32) -> u32 {
    let a = argb >> 24;
    if a == 0 {
        return 0;
    }
    if a == 255 {
        return argb;
    }
    let t = &*TABLES;
    let ch = |shift: u32| {
        let c = (argb >> shift) & 0xff;
        let m = t.mul8[a as usize][c as usize];
        u32::from(t.div8[a as usize][m as usize]) << shift
    };
    (a << 24) | ch(16) | ch(8) | ch(0)
}

/// `dst.getGraphics().drawImage(src, x, y, null)` onto a cleared part of `dst`: every pixel of `src` within `dst`.
pub fn draw_over_clear(dst: &mut IntImage, src: &IntImage, x: i32, y: i32) {
    for sy in 0..src.height as i32 {
        let dy = y + sy;
        if dy < 0 || dy >= dst.height as i32 {
            continue;
        }
        for sx in 0..src.width as i32 {
            let dx = x + sx;
            if dx < 0 || dx >= dst.width as i32 {
                continue;
            }
            let p = over_clear(src.get_rgb(sx as usize, sy as usize));
            let at = dy as usize * dst.width + dx as usize;
            // A pixel of alpha 0 leaves the cleared one as it is.
            if p >> 24 != 0 {
                dst.pixels[at] = p;
            }
        }
    }
}

/// `img.getScaledInstance(w, h, SCALE_AREA_AVERAGING)` drawn onto a cleared `w` by `h` ARGB image: each output pixel
/// the area-weighted average of the source pixels it covers, premultiplied while summed in floats
/// (`AreaAveragingScaleFilter.accumPixels` and `calcRow`), then drawn source-over.
pub fn area_average(img: &IntImage, dest_width: usize, dest_height: usize) -> IntImage {
    let src_width = img.width as i32;
    let src_height = img.height as i32;
    let (dw, dh) = (dest_width as i32, dest_height as i32);
    let mut alphas = vec![0f32; dest_width];
    let mut reds = vec![0f32; dest_width];
    let mut greens = vec![0f32; dest_width];
    let mut blues = vec![0f32; dest_width];
    let mut out = IntImage::new(dest_width, dest_height, true);
    let mut dy = 0;
    let mut dyrem = 0;
    // The source sends its rows one at a time, each a call of `accumPixels` carrying `dy` and `dyrem` over.
    for sy in 0..src_height {
        let mut syrem = dh;
        loop {
            if dyrem == 0 {
                alphas.fill(0.0);
                reds.fill(0.0);
                greens.fill(0.0);
                blues.fill(0.0);
                dyrem = src_height;
            }
            let amty = if syrem < dyrem { syrem } else { dyrem };
            let (mut sx, mut dx, mut sxrem, mut dxrem) = (0, 0usize, 0, src_width);
            let (mut a, mut r, mut g, mut b) = (0f32, 0f32, 0f32, 0f32);
            while sx < src_width {
                if sxrem == 0 {
                    sxrem = dw;
                    let rgb = img.get_rgb(sx as usize, sy as usize);
                    a = (rgb >> 24) as f32;
                    r = ((rgb >> 16) & 0xff) as f32;
                    g = ((rgb >> 8) & 0xff) as f32;
                    b = (rgb & 0xff) as f32;
                    if a != 255.0f32 {
                        let ascale = a / 255.0f32;
                        r *= ascale;
                        g *= ascale;
                        b *= ascale;
                    }
                }
                let amtx = if sxrem < dxrem { sxrem } else { dxrem };
                let mult = amtx as f32 * amty as f32;
                alphas[dx] += mult * a;
                reds[dx] += mult * r;
                greens[dx] += mult * g;
                blues[dx] += mult * b;
                sxrem -= amtx;
                if sxrem == 0 {
                    sx += 1;
                }
                dxrem -= amtx;
                if dxrem == 0 {
                    dx += 1;
                    dxrem = src_width;
                }
            }
            dyrem -= amty;
            if dyrem == 0 {
                let row = calc_row(&alphas, &reds, &greens, &blues, src_width, src_height);
                loop {
                    for (x, &p) in row.iter().enumerate() {
                        let p = over_clear(p);
                        if p >> 24 != 0 {
                            out.pixels[dy as usize * dest_width + x] = p;
                        }
                    }
                    dy += 1;
                    syrem -= amty;
                    if !(syrem >= amty && amty == src_height) {
                        break;
                    }
                }
            } else {
                syrem -= amty;
            }
            if syrem == 0 {
                break;
            }
        }
    }
    out
}

fn calc_row(alphas: &[f32], reds: &[f32], greens: &[f32], blues: &[f32], src_width: i32, src_height: i32) -> Vec<u32> {
    let origmult = src_width as f32 * src_height as f32;
    let mut outpix = vec![0u32; alphas.len()];
    for x in 0..alphas.len() {
        let mut mult = origmult;
        let mut a = round_float(alphas[x] / mult);
        if a <= 0 {
            a = 0;
        } else if a >= 255 {
            a = 255;
        } else {
            mult = alphas[x] / 255f32;
        }
        let c = |v: f32| round_float(v / mult).clamp(0, 255) as u32;
        outpix[x] = (a as u32) << 24 | c(reds[x]) << 16 | c(greens[x]) << 8 | c(blues[x]);
    }
    outpix
}

/// `Math.hypot`: `FdLibm.Hypot.compute`.
pub fn hypot(x: f64, y: f64) -> f64 {
    let hi = |d: f64| (d.to_bits() >> 32) as i32;
    let with_hi = |d: f64, high: i32| f64::from_bits((d.to_bits() & 0xFFFF_FFFF) | ((high as i64 as u64) << 32));
    let mut a = x.abs();
    let mut b = y.abs();
    if !a.is_finite() || !b.is_finite() {
        if a == f64::INFINITY || b == f64::INFINITY {
            return f64::INFINITY;
        }
        return a + b;
    }
    if b > a {
        std::mem::swap(&mut a, &mut b);
    }
    let mut ha = hi(a);
    let mut hb = hi(b);
    if ha.wrapping_sub(hb) > 0x3c00000 {
        return a + b;
    }
    let mut k = 0;
    if a > f64::from_bits(0x5f30_0000_ffff_ffff) {
        ha = ha.wrapping_sub(0x25800000);
        hb = hb.wrapping_sub(0x25800000);
        a *= f64::from_bits(0x1a70_0000_0000_0000);
        b *= f64::from_bits(0x1a70_0000_0000_0000);
        k += 600;
    }
    let mut t1;
    let t2;
    if b < f64::from_bits(0x20b0_0000_0000_0000) {
        if b < f64::MIN_POSITIVE {
            if b == 0.0 {
                return a;
            }
            t1 = f64::from_bits(0x7fd0_0000_0000_0000);
            b *= t1;
            a *= t1;
            k -= 1022;
        } else {
            ha = ha.wrapping_add(0x25800000);
            hb = hb.wrapping_add(0x25800000);
            a *= f64::from_bits(0x6570_0000_0000_0000);
            b *= f64::from_bits(0x6570_0000_0000_0000);
            k -= 600;
        }
    }
    let mut w = a - b;
    if w > b {
        t1 = with_hi(0.0, ha);
        t2 = a - t1;
        w = (t1 * t1 - (b * (-b) - t2 * (a + t1))).sqrt();
    } else {
        a += a;
        let y1 = with_hi(0.0, hb);
        let y2 = b - y1;
        t1 = with_hi(0.0, ha.wrapping_add(0x00100000));
        t2 = a - t1;
        w = (t1 * y1 - (w * (-w) - (t1 * y2 + t2 * b))).sqrt();
    }
    if k != 0 { 2f64.powi(k) * w } else { w }
}
