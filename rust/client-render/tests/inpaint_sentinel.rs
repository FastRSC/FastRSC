//! The seams filled pixel for pixel as eight whole-image passes fill them, whatever the gaps.

use fastrsc_client_render::render::world_renderer::{SENTINEL as S, inpaint_sentinel};
use fastrsc_java::random::{Lcg, Random};

#[test]
fn fills_as_whole_image_passes_do() {
    let mut random = Lcg::new(11);
    for t in 0..200 {
        let w = 1 + random.next_int_bound(60) as usize;
        let h = 1 + random.next_int_bound(40) as usize;
        let offset = random.next_int_bound(3) as usize * w;
        let mut px = vec![0i32; offset + w * h + random.next_int_bound(5) as usize];
        let gaps = random.next_double();
        for p in px.iter_mut() {
            *p = if random.next_double() < gaps { S } else { random.next_int_bound(0x1000000) };
        }
        if t % 4 == 0 {
            // A block left undrawn, as beyond the land's edge.
            let bx = random.next_int_bound(w as i32) as usize;
            let by = random.next_int_bound(h as i32) as usize;
            for y in by..h {
                px[offset + y * w + bx..offset + y * w + w].fill(S);
            }
        }
        let mut expected = px.clone();
        whole_image_passes(&mut expected, offset, w, h);
        inpaint_sentinel(&mut px, offset, w, h);
        assert_eq!(expected, px, "image {t}, {w}x{h}");
    }
}

/// Eight passes, each over every pixel of a copy of the image as the pass before left it.
fn whole_image_passes(px: &mut [i32], offset: usize, w: usize, h: usize) {
    for _ in 0..8 {
        let src = px[offset..offset + w * h].to_vec();
        let mut changed = false;
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let i = (y * w as i32 + x) as usize;
                if src[i] != S {
                    continue;
                }
                let (mut r, mut g, mut b, mut n) = (0, 0, 0, 0);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let nx = x + dx;
                        let ny = y + dy;
                        if (dx == 0 && dy == 0)
                            || nx < 0
                            || nx >= w as i32
                            || ny < 0
                            || ny >= h as i32
                            || src[(ny * w as i32 + nx) as usize] == S
                        {
                            continue;
                        }
                        let c = src[(ny * w as i32 + nx) as usize];
                        r += (c >> 16) & 0xFF;
                        g += (c >> 8) & 0xFF;
                        b += c & 0xFF;
                        n += 1;
                    }
                }
                if n >= 1 {
                    px[offset + i] = ((r / n) << 16) | ((g / n) << 8) | (b / n);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}
