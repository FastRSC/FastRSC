//! map2d's `DangerRenderer` (`openrsc.map.render`): a floor's danger as a PNG, each dangerous tile a square of
//! [`SCALE`] pixels whose red is fixed and whose alpha rises and green falls with the penalty. The floor is drawn
//! mirrored in x, as the 2D map's terrain is.

use std::sync::LazyLock;
use std::time::Instant;

use fastrsc_game_data::world::collision_map::{FLOOR_HEIGHT, WIDTH};
use fastrsc_imageio::{Image, Raster};
use fastrsc_map2d::terrain::SCALE;
use fastrsc_nav::probe::nav_danger_export::NavDangerExport;

use crate::log::{self, Level, Logger};

static LOG: LazyLock<Logger> = LazyLock::new(|| log::logger("openrsc.map.render.DangerRenderer"));

const ALPHA_MIN: i32 = 100;
const ALPHA_MAX: i32 = 210;

/// `render`: the floor's pixels, `TYPE_INT_ARGB`, row by row.
pub fn render(floor: i32, danger: &NavDangerExport<'_>) -> Vec<u32> {
    let t0 = Instant::now();
    let scale = SCALE;
    let (w, h) = (WIDTH as usize, FLOOR_HEIGHT as usize);
    let mut img = vec![0u32; w * scale * h * scale];
    let floor_base = floor * FLOOR_HEIGHT;
    let ceiling = danger.raw_ceiling() as f64;
    let mut painted = 0;
    for z_local in 0..h {
        let abs_z = floor_base + z_local as i32;
        let pixel_y = z_local * scale;
        for x in 0..w {
            let v = danger.raw_penalty_at(x as i32, abs_z);
            if v <= 0 {
                continue;
            }
            let argb = gradient((v as f64 / ceiling).min(1.0));
            let pixel_x = (w - 1 - x) * scale;
            for dy in 0..scale {
                for dx in 0..scale {
                    img[(pixel_y + dy) * w * scale + pixel_x + dx] = argb;
                }
            }
            painted += 1;
        }
    }
    let ms = t0.elapsed().as_millis();
    LOG(
        Level::Info,
        &format!("Danger floor {floor} (cl {}): {painted} dangerous tiles ({ms} ms)", danger.combat_level()),
        None,
    );
    img
}

/// `renderPng`: [`render`] as `ImageIO.write(img, "PNG", …)` writes it.
pub fn render_png(floor: i32, danger: &NavDangerExport<'_>) -> Vec<u8> {
    let pixels = render(floor, danger);
    fastrsc_imageio::png(&Image {
        width: WIDTH as usize * SCALE,
        height: FLOOR_HEIGHT as usize * SCALE,
        raster: Raster::IntArgb(&pixels),
    })
}

fn gradient(t: f64) -> u32 {
    let a = fastrsc_java::number::round(ALPHA_MIN as f64 + (ALPHA_MAX - ALPHA_MIN) as f64 * t) as i32;
    let g = fastrsc_java::number::round(150.0 * (1.0 - t)) as i32;
    ((a << 24) | (0xFF << 16) | (g << 8)) as u32
}
