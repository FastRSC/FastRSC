//! `WallsRenderer`: a floor's walls, as the fill (the blocked tiles shaded at [`SCALE`]) or the lines (each wall a
//! 2-pixel line centred on its tile edge at [`LINES_SCALE`]), east to the left as the terrain.

use fastrsc_game_data::world::CollisionMap;
use fastrsc_game_data::world::collision_map::{
    FLOOR_HEIGHT, FULL_BLOCK_A, FULL_BLOCK_B, FULL_BLOCK_C, WALL_EAST, WALL_NORTH, WALL_SOUTH, WALL_WEST, WIDTH,
};

use crate::Argb;
use crate::terrain;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Lines,
    Fill,
    Both,
}

pub const SCALE: usize = terrain::SCALE;
pub const LINES_SCALE: usize = 6;
/// The client's wallColor (World.java:824 at df86308af).
const WALL_ARGB: u32 = 0xFF60_6060;
const BLOCK_ARGB: u32 = 0x6000_0000;
const WATER_OVERLAY_ID: i32 = 11;

/// The pixels `Graphics2D.drawLine` sets with a `BasicStroke(2)`, no antialiasing, for a tile's diagonal from its
/// top-left corner `(0, 0)` to `(6, 6)` ([`DIAG_A`]) and from `(0, 6)` to `(6, 0)` ([`DIAG_B`]), relative to that
/// corner. Java2D's rasterisation of the stroke is the same at every whole-pixel offset, the image's edges clipping
/// it; the vectors' `DiagStamp.java` prints them and checks both.
const DIAG_A: &[(i32, i32)] = &include!("diag_a.in");
const DIAG_B: &[(i32, i32)] = &include!("diag_b.in");

/// The floor's walls at `mult` times the part's scale.
pub fn render(floor: i32, cm: &CollisionMap, part: Part, mult: usize) -> Argb {
    let m = mult.max(1);
    if part == Part::Lines {
        return render_lines_centred(floor, cm, m);
    }
    let s = SCALE * m;
    let w = WIDTH as usize;
    let h = FLOOR_HEIGHT as usize;
    let img_w = w * s;
    let mut img = Argb::new(img_w, h * s);
    let lines = part != Part::Fill;
    let floor_base = floor * FLOOR_HEIGHT;
    for z_local in 0..h {
        let abs_z = floor_base + z_local as i32;
        let pixel_y = z_local * s;
        for x in 0..w {
            let xi = x as i32;
            let pixel_x = (w - 1 - x) * s;
            let f = cm.flags(xi, abs_z) & 0xFF;
            if f == 0 {
                continue;
            }
            if f & FULL_BLOCK_C != 0 && (cm.ground_overlay(xi, abs_z) & 0xFF) - 1 != WATER_OVERLAY_ID {
                for dy in 0..s {
                    let at = (pixel_y + dy) * img_w + pixel_x;
                    img.px[at..at + s].fill(BLOCK_ARGB);
                }
            }
            if !lines {
                continue;
            }
            // The server stamps every wall on both tiles it parts, so drawing north and east edges covers it; south
            // and west only for the floor's outer edge, whose other side is off the map (World.java:556 at df86308af).
            if f & WALL_NORTH != 0 {
                let at = pixel_y * img_w + pixel_x;
                img.px[at..at + s].fill(WALL_ARGB);
            }
            if f & WALL_EAST != 0 {
                for dy in 0..s {
                    img.px[(pixel_y + dy) * img_w + pixel_x + s - 1] = WALL_ARGB;
                }
            }
            if f & WALL_SOUTH != 0 && z_local == h - 1 {
                let at = (pixel_y + s - 1) * img_w + pixel_x;
                img.px[at..at + s].fill(WALL_ARGB);
            }
            if f & WALL_WEST != 0 && x == w - 1 {
                for dy in 0..s {
                    img.px[(pixel_y + dy) * img_w + pixel_x] = WALL_ARGB;
                }
            }
            if f & FULL_BLOCK_A != 0 {
                for i in 0..s {
                    img.px[(pixel_y + i) * img_w + pixel_x + i] = WALL_ARGB;
                }
            }
            if f & FULL_BLOCK_B != 0 {
                for i in 0..s {
                    img.px[(pixel_y + s - 1 - i) * img_w + pixel_x + i] = WALL_ARGB;
                }
            }
        }
    }
    img
}

fn render_lines_centred(floor: i32, cm: &CollisionMap, mult: usize) -> Argb {
    assert_eq!(mult, 1, "the diagonals' stamps are those of a 6-pixel tile");
    let w = WIDTH as i64;
    let h = FLOOR_HEIGHT as i64;
    let s = (LINES_SCALE * mult) as i64;
    let stroke = 2 * mult as i64;
    let half = mult as i64;
    let mut img = Argb::new((w * s) as usize, (h * s) as usize);
    let floor_base = floor * FLOOR_HEIGHT;
    for z_local in 0..h {
        let abs_z = floor_base + z_local as i32;
        for x in 0..w {
            let f = cm.flags(x as i32, abs_z) & 0xFF;
            if f == 0 {
                continue;
            }
            let px = (w - 1 - x) * s;
            let py = z_local * s;
            if f & WALL_NORTH != 0 {
                img.fill_rect(px, (py - half).max(0), s, if py == 0 { half } else { stroke }, WALL_ARGB);
            }
            if f & WALL_EAST != 0 {
                img.fill_rect(px + s - half, py, if px + s >= w * s { half } else { stroke }, s, WALL_ARGB);
            }
            if f & WALL_SOUTH != 0 && z_local == h - 1 {
                img.fill_rect(px, h * s - half, s, half, WALL_ARGB);
            }
            if f & WALL_WEST != 0 && x == w - 1 {
                img.fill_rect(0, py, half, s, WALL_ARGB);
            }
            if f & FULL_BLOCK_A != 0 {
                stamp(&mut img, px, py, DIAG_A);
            }
            if f & FULL_BLOCK_B != 0 {
                stamp(&mut img, px, py, DIAG_B);
            }
        }
    }
    img
}

fn stamp(img: &mut Argb, px: i64, py: i64, pixels: &[(i32, i32)]) {
    for &(dx, dy) in pixels {
        let (x, y) = (px + i64::from(dx), py + i64::from(dy));
        if x >= 0 && y >= 0 && (x as usize) < img.width && (y as usize) < img.height {
            img.px[y as usize * img.width + x as usize] = WALL_ARGB;
        }
    }
}
