//! `SceneryAtlasBaker`: every (scenery id, direction) the world places, drawn once by [`ObjectSpriteRenderer`] and
//! packed into one atlas (`scenery-atlas-v4.png`, `scenery-atlas-v4.json`) for the 2D map's scenery layer.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::render::object_sprite_renderer::{ObjectSpriteRenderer, Sprite};
use fastrsc_game_data::defs::scenery_locs;
use fastrsc_game_data::log;
use fastrsc_map::json::Value;

use crate::bake_json::{self, int, text};
use crate::bake_png;
use crate::java2d;

const LOG: &str = "openrsc.maprender.bake.SceneryAtlasBaker";

pub const VERSION: i32 = 4;
const ATLAS_WIDTH: i32 = 2048;
const PADDING: i32 = 1;

pub fn atlas_png(dir: &Path) -> PathBuf {
    dir.join(format!("scenery-atlas-v{VERSION}.png"))
}

pub fn atlas_json(dir: &Path) -> PathBuf {
    dir.join(format!("scenery-atlas-v{VERSION}.json"))
}

pub fn is_baked(dir: &Path) -> bool {
    atlas_png(dir).is_file() && atlas_json(dir).is_file()
}

pub fn bake(client_cache_dir: &str, locs: &[scenery_locs::Loc], out_dir: &Path) -> io::Result<()> {
    if is_baked(out_dir) {
        return Ok(());
    }
    let t0 = Instant::now();
    std::fs::create_dir_all(out_dir)?;

    let mut seen = HashSet::new();
    let mut pairs = Vec::new();
    for loc in locs {
        let pair = (i64::from(loc.id) << 8) | i64::from(loc.direction & 0xFF);
        if seen.insert(pair) {
            pairs.push(pair);
        }
    }

    let mut renderer = ObjectSpriteRenderer::new(client_cache_dir);
    let mut rendered: Vec<(i32, i32, Sprite)> = Vec::new();
    let mut nulls = 0;
    for pair in pairs {
        let id = (pair >> 8) as i32;
        let dir = (pair & 0xFF) as i32;
        let Some(s) = renderer.render(id, dir) else {
            nulls += 1;
            continue;
        };
        rendered.push((id, dir, s));
    }

    rendered.sort_by(|a, b| (b.2.image.height as i32 - a.2.image.height as i32).cmp(&0));
    let mut entries = Vec::with_capacity(rendered.len());
    let mut pen_x = PADDING;
    let mut pen_y = PADDING;
    let mut shelf_h = 0;
    let mut atlas_h = 0;
    let mut positions = Vec::with_capacity(rendered.len());
    for (_, _, s) in &rendered {
        let w = s.image.width as i32;
        let h = s.image.height as i32;
        if pen_x + w + PADDING > ATLAS_WIDTH {
            pen_x = PADDING;
            pen_y += shelf_h + PADDING;
            shelf_h = 0;
        }
        positions.push([pen_x, pen_y]);
        shelf_h = shelf_h.max(h);
        atlas_h = atlas_h.max(pen_y + h + PADDING);
        pen_x += w + PADDING;
    }

    let mut atlas = IntImage::new(ATLAS_WIDTH as usize, 1.max(atlas_h) as usize, true);
    for (i, (id, dir, s)) in rendered.iter().enumerate() {
        let p = positions[i];
        java2d::draw_over_clear(&mut atlas, &s.image, p[0], p[1]);
        let def = renderer.defs().object_def(*id);
        let (tw, th) = if *dir == 0 || *dir == 4 { (def.width, def.height) } else { (def.height, def.width) };
        entries.push(Value::object(vec![
            ("id", int(*id)),
            ("dir", int(*dir)),
            ("x", int(p[0])),
            ("y", int(p[1])),
            ("w", int(s.image.width as i32)),
            ("h", int(s.image.height as i32)),
            ("ax", int(s.anchor_x)),
            ("ay", int(s.anchor_y)),
            ("ppt", int(s.px_per_tile)),
            ("tw", int(tw)),
            ("th", int(th)),
            ("name", text(def.name.as_deref())),
        ]));
    }

    let png_tmp = out_dir.join(".atlas.png.tmp");
    let json_tmp = out_dir.join(".atlas.json.tmp");
    bake_png::write(&atlas, &png_tmp)?;
    let n = entries.len();
    bake_json::write(&json_tmp, &Value::object(vec![("version", int(VERSION)), ("entries", Value::Array(entries))]))?;
    std::fs::rename(&png_tmp, atlas_png(out_dir))?;
    std::fs::rename(&json_tmp, atlas_json(out_dir))?;
    log::info(LOG, || {
        format!(
            "Baked scenery atlas: {} sprites ({} unrenderable) -> {}x{} px in {} ms",
            n,
            nulls,
            ATLAS_WIDTH,
            atlas_h,
            t0.elapsed().as_millis()
        )
    });
    Ok(())
}
