//! `TerrainRenderer`: a floor's ground as the client colours it, [`SCALE`] pixels a tile, east to the left as the
//! client draws its minimap.

use fastrsc_game_data::defs::TileDefs;
use fastrsc_game_data::world::CollisionMap;
use fastrsc_game_data::world::collision_map::{FLOOR_HEIGHT, REGION_SIZE, WIDTH};

use crate::Argb;

pub const SCALE: usize = 3;
const WATER_OVERLAY: i32 = 2;
const GREY_ROCK_OVERLAY: i32 = 9;
const BARE_UPPER_FLOOR: u32 = 0x000000;

/// The floor's terrain at `SCALE * mult` pixels a tile, dimmed to half when `dim`. A tile in no sector is drawn on
/// the ground floor as the client draws the sea past the map, and left clear above it.
pub fn render(floor: i32, cm: &CollisionMap, tile_defs: &TileDefs, dim: bool, mult: usize) -> Argb {
    let s = SCALE * mult.max(1);
    let w = WIDTH as usize;
    let h = FLOOR_HEIGHT as usize;
    let mut img = Argb::new(w * s, h * s);
    let stride = w * s;
    let floor_base = floor * FLOOR_HEIGHT;
    let biome = biome_palette();
    for z_local in 0..h {
        let abs_z = floor_base + z_local as i32;
        let pixel_y = z_local * s;
        for x in 0..w {
            let xi = x as i32;
            let pixel_x = (w - 1 - x) * s;
            let overlay = if cm.in_sector(xi, abs_z) {
                cm.ground_overlay(xi, abs_z)
            } else if floor == 0 {
                missing_sector_overlay(cm, xi, abs_z)
            } else {
                continue;
            };
            let mut rgb = if overlay > 0 {
                overlay_color(overlay - 1, tile_defs)
            } else if floor == 1 || floor == 2 {
                BARE_UPPER_FLOOR
            } else {
                biome[(cm.ground_texture(xi, abs_z) & 0xFF) as usize]
            };
            if dim {
                rgb = (rgb >> 1) & 0x7F7F7F;
            }
            rgb |= 0xFF00_0000;
            for dy in 0..s {
                let at = (pixel_y + dy) * stride + pixel_x;
                img.px[at..at + s].fill(rgb);
            }
        }
    }
    img
}

fn missing_sector_overlay(cm: &CollisionMap, x: i32, z: i32) -> i32 {
    let r = REGION_SIZE;
    let west_edge = x % r == r - 1 && !client_water(cm, x + 1, z);
    let south_edge = z % r == r - 1 && !client_water(cm, x, z + 1);
    if west_edge || south_edge { GREY_ROCK_OVERLAY } else { WATER_OVERLAY }
}

/// A ground-floor tile the client reads as 250 or 2. The map holds a landscape 250 as 2, as the server does.
fn client_water(cm: &CollisionMap, x: i32, z: i32) -> bool {
    !cm.in_sector(x, z) || cm.ground_overlay(x, z) == WATER_OVERLAY
}

/// The client's four 64-step ground-texture ramps, kept at 8 bits a channel where the client quantises them to 5
/// (World.java:60 at df86308af).
fn biome_palette() -> [u32; 256] {
    let mut p = [0; 256];
    for i in 0..64 {
        let f = f64::from(i);
        p[i as usize] = rgb(255 - i * 4, 255 - (f * 1.75) as i32, 255 - i * 4);
        p[64 + i as usize] = rgb(i * 3, 144, 0);
        p[128 + i as usize] = rgb(192 - (f * 1.5) as i32, 144 - (f * 1.5) as i32, 0);
        p[192 + i as usize] = rgb(96 - (f * 1.5) as i32, (f * 1.5) as i32 + 48, 0);
    }
    p
}

fn overlay_color(id: i32, defs: &TileDefs) -> u32 {
    let colour = defs.colour(id);
    if defs.tile_value(id) == 5 {
        return toonscape_texture(3);
    }
    if colour < 0 {
        let r = -(colour + 1);
        let r5 = (r >> 10) & 0x1F;
        let g5 = (r >> 5) & 0x1F;
        let b5 = r & 0x1F;
        return (((r5 << 3) << 16) | ((g5 << 3) << 8) | (b5 << 3)) as u32;
    }
    toonscape_texture(colour)
}

fn toonscape_texture(texture_id: i32) -> u32 {
    match texture_id {
        1 => 0x5091FF,  // water
        2 => 0x313131,  // wall
        3 => 0xA8530A,  // planks
        6 => 0x732A16,  // roof
        8 => 0x007600,  // leafytree
        9 => 0xA0591B,  // treestump
        11 => 0x787A79, // mossy
        15 => 0xFFFFFF, // marble
        23 => 0x333633, // mossybricks
        25 => 0x365466, // gungywater
        29 => 0x5A2918, // cavern
        30 => 0x5A2918, // cavern2
        31 => 0xFF6F0C, // lava
        36 => 0xE6C69B, // tentbottom
        37 => 0x4A4A4A, // chainmail2
        38 => 0xDFDBC8, // mummy
        48 => 0x944B11, // bark
        49 => 0xE6C69B, // canvas
        _ => 0x808080,
    }
}

fn rgb(r: i32, g: i32, b: i32) -> u32 {
    ((r.clamp(0, 255) << 16) | (g.clamp(0, 255) << 8) | b.clamp(0, 255)) as u32
}
