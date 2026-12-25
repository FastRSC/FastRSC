//! `ItemSpriteAtlasBaker`: every item's ground sprite as the client draws it (`item-atlas.png`, `item-atlas.json`),
//! and the GUI sprites the viewer draws (`sprites.png`, `sprites.json`): hit splats, the skull, three tabs, the
//! projectiles and the skill icons.

use std::io;
use std::path::Path;

use fastrsc_account_data::stats::Skill;
use fastrsc_client_render::defs::{EntityHandler, ItemDef};
use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::model::Sprite;
use fastrsc_client_render::two::graphics_controller::GraphicsController;
use fastrsc_java::map::LinkedHashMap;
use fastrsc_java::number::round;
use fastrsc_map::json::Value;

use crate::bake_json::{self, int};
use crate::bake_png;
use crate::java2d;

const ATLAS_WIDTH: i32 = 2048;
const PADDING: i32 = 1;
const ORIGIN_X: i32 = 160;
const ORIGIN_Y: i32 = 32;
/// The size the client draws a ground item at.
/// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L5152
const ITEM_W: i32 = 96;
const ITEM_H: i32 = 64;
const TAB: i32 = 32;
const INVENTORY_TAB_X: i32 = 248 - 35;
const STATS_TAB_X: i32 = 248 - 101;
const BAND: u32 = 0x000081;

/// The cache has no Harvesting icon: the cabbage's item sprite stands in for it.
const SKILL_ICON_STAND_INS: [(Skill, &str); 1] = [(Skill::HARVESTING, "items:18")];

struct Frame {
    id: i32,
    img: IntImage,
    ax: i32,
    ay: i32,
}

pub fn export(defs: &EntityHandler, out_dir: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    let mut surface = GraphicsController::new(defs.config.clone(), 512, 512, 4501);
    assert!(surface.fill_sprite_tree(), "Custom_Sprites.osar missing — item frames unavailable");

    let mut frames = Vec::new();
    let mut skipped = 0;
    for id in 0..defs.item_count() {
        let Some(def) = defs.item_def(id) else {
            skipped += 1;
            continue;
        };
        let Some((img, ax, ay)) = compose(&mut surface, &def) else {
            skipped += 1;
            continue;
        };
        frames.push(Frame { id, img, ax, ay });
    }

    frames.sort_by(|a, b| (b.img.height as i32 - a.img.height as i32).cmp(&0));
    let mut pen_x = PADDING;
    let mut pen_y = PADDING;
    let mut shelf_h = 0;
    let mut rects = Vec::with_capacity(frames.len());
    for f in &frames {
        let w = f.img.width as i32;
        let h = f.img.height as i32;
        if pen_x + w + PADDING > ATLAS_WIDTH {
            pen_x = PADDING;
            pen_y += shelf_h + PADDING;
            shelf_h = 0;
        }
        rects.push([pen_x, pen_y]);
        pen_x += w + PADDING;
        shelf_h = shelf_h.max(h);
    }
    let atlas_h = pen_y + shelf_h + PADDING;
    let mut atlas = IntImage::new(ATLAS_WIDTH as usize, atlas_h as usize, true);
    let mut meta = Vec::with_capacity(frames.len());
    for (f, r) in frames.iter().zip(&rects) {
        java2d::draw_over_clear(&mut atlas, &f.img, r[0], r[1]);
        meta.push(Value::object(vec![
            ("id", int(f.id)),
            ("x", int(r[0])),
            ("y", int(r[1])),
            ("w", int(f.img.width as i32)),
            ("h", int(f.img.height as i32)),
            ("ax", int(f.ax)),
            ("ay", int(f.ay)),
        ]));
    }
    bake_png::write(&atlas, &out_dir.join("item-atlas.png"))?;
    bake_json::write(
        &out_dir.join("item-atlas.json"),
        &Value::object(vec![
            ("baked", Value::Int(bake_json::now_millis())),
            ("width", int(ATLAS_WIDTH)),
            ("height", int(atlas_h)),
            ("frames", Value::Array(meta)),
        ]),
    )?;
    log(&format!(
        "item sprite atlas: {} items, {}x{}{}",
        frames.len(),
        ATLAS_WIDTH,
        atlas_h,
        if skipped > 0 { format!(", skipped {skipped}") } else { String::new() }
    ));

    let mut sprites: LinkedHashMap<String, IntImage> = LinkedHashMap::new();
    sprites.put("splat-red".into(), bake_gui_sprite_loc(&mut surface, "GUI:8"));
    sprites.put("splat-blue".into(), bake_gui_sprite_loc(&mut surface, "GUI:9"));
    sprites.put("skull".into(), bake_gui_sprite_loc(&mut surface, "GUI:10"));
    let bar = bake_gui_sprite_loc(&mut surface, "GUI:1");
    sprites.put("tab-inventory".into(), tab_of(&bar, INVENTORY_TAB_X));
    let bar = bake_gui_sprite_loc(&mut surface, "GUI:3");
    sprites.put("tab-stats".into(), tab_of(&bar, STATS_TAB_X));
    sprites.put("tab-equipment".into(), crop(&bake_gui_sprite_loc(&mut surface, "GUI:41")));
    for i in 0..=5 {
        let loc = format!("projectiles:{i}");
        match surface.sprite_select_custom_loc(&loc) {
            Some(sprite) => {
                sprites.put(format!("projectile-{i}"), bake_gui_sprite(&mut surface, &sprite.borrow()));
            }
            None => log(&format!("projectile sprite {i} missing: GUI sprite missing: {loc}")),
        }
    }
    // The cache's skill_icons hold the overall icon at 0 and skill i's at i + 1, up to Runecraft.
    let mut icon_size = 0;
    for skill in Skill::VALUES {
        if let Some(icon) = surface.sprite_select_custom_loc(&format!("skill_icons:{}", skill.id() + 1)) {
            let img = bake_gui_sprite(&mut surface, &icon.borrow());
            icon_size = icon_size.max((img.width as i32).max(img.height as i32));
            sprites.put(skill_sprite(skill), img);
        }
    }
    for (skill, loc) in SKILL_ICON_STAND_INS {
        if let Some(sprite) = surface.sprite_select_custom_loc(loc)
            && icon_size > 0
        {
            let key = skill_sprite(skill);
            if !sprites.contains_key(&key) {
                let img = fit_square(&crop(&bake_gui_sprite(&mut surface, &sprite.borrow())), icon_size);
                sprites.put(key, img);
            }
        }
    }
    write_sprites(&sprites, out_dir)
}

fn tab_of(bar: &IntImage, x: i32) -> IntImage {
    let mut tab = IntImage::new(TAB as usize, TAB.min(bar.height as i32) as usize, true);
    for y in 0..tab.height {
        for i in 0..TAB as usize {
            let argb = bar.get_rgb(x as usize + i, y);
            if (argb >> 24) == 0xFF && (argb & 0xFFFFFF) != BAND {
                tab.set_rgb(i, y, argb);
            }
        }
    }
    crop(&tab)
}

fn skill_sprite(skill: Skill) -> String {
    format!("skill-{}", skill.name().to_ascii_lowercase())
}

/// `crop`: the image cut to its pixels of any alpha; the image itself where it has none.
fn crop(img: &IntImage) -> IntImage {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (img.width as i32, img.height as i32, -1, -1);
    for y in 0..img.height {
        for x in 0..img.width {
            if (img.get_rgb(x, y) >> 24) != 0 {
                min_x = min_x.min(x as i32);
                min_y = min_y.min(y as i32);
                max_x = max_x.max(x as i32);
                max_y = max_y.max(y as i32);
            }
        }
    }
    if max_x < 0 {
        return img.clone();
    }
    let (w, h) = ((max_x - min_x + 1) as usize, (max_y - min_y + 1) as usize);
    let mut out = IntImage::new(w, h, true);
    for y in 0..h {
        for x in 0..w {
            out.set_rgb(x, y, img.get_rgb(min_x as usize + x, min_y as usize + y));
        }
    }
    out
}

/// `fitSquare`: shrunk to fit and centred in a `size`-pixel square, each pixel the average of the opaque pixels it
/// covers, and opaque only where they cover at least half of it, so the edges stay hard as the cache's own icons' are.
fn fit_square(img: &IntImage, size: i32) -> IntImage {
    let (iw, ih) = (img.width as i32, img.height as i32);
    let scale = 1f64.min((f64::from(size) / f64::from(iw)).min(f64::from(size) / f64::from(ih)));
    let w = 1.max(round(f64::from(iw) * scale) as i32);
    let h = 1.max(round(f64::from(ih) * scale) as i32);
    let samples = 8;
    let mut out = IntImage::new(size as usize, size as usize, true);
    for ty in 0..h {
        for tx in 0..w {
            let mut opaque: i64 = 0;
            let (mut r, mut g, mut b) = (0i64, 0i64, 0i64);
            for sy in 0..samples {
                for sx in 0..samples {
                    let x = (iw - 1).min(((f64::from(tx) + (f64::from(sx) + 0.5) / f64::from(samples)) / scale) as i32);
                    let y = (ih - 1).min(((f64::from(ty) + (f64::from(sy) + 0.5) / f64::from(samples)) / scale) as i32);
                    let argb = img.get_rgb(x as usize, y as usize);
                    if (argb >> 24) >= 128 {
                        opaque += 1;
                        r += i64::from((argb >> 16) & 255);
                        g += i64::from((argb >> 8) & 255);
                        b += i64::from(argb & 255);
                    }
                }
            }
            if opaque * 2 >= i64::from(samples * samples) {
                let rgb = ((r / opaque) as u32) << 16 | ((g / opaque) as u32) << 8 | (b / opaque) as u32;
                out.set_rgb(((size - w) / 2 + tx) as usize, ((size - h) / 2 + ty) as usize, 0xFF000000 | rgb);
            }
        }
    }
    out
}

/// `writeSprites`: side by side, a pixel apart, top-aligned.
fn write_sprites(sprites: &LinkedHashMap<String, IntImage>, out_dir: &Path) -> io::Result<()> {
    let mut width = 0;
    let mut height = 1;
    for img in sprites.values() {
        width += img.width as i32 + PADDING;
        height = height.max(img.height as i32);
    }
    let mut sheet = IntImage::new(1.max(width) as usize, height as usize, true);
    let mut boxes = Vec::new();
    let mut x = 0;
    for (name, img) in sprites.iter() {
        java2d::draw_over_clear(&mut sheet, img, x, 0);
        boxes.push((
            name.clone(),
            Value::object(vec![
                ("x", int(x)),
                ("y", int(0)),
                ("w", int(img.width as i32)),
                ("h", int(img.height as i32)),
            ]),
        ));
        x += img.width as i32 + PADDING;
    }
    bake_png::write(&sheet, &out_dir.join("sprites.png"))?;
    bake_json::write(
        &out_dir.join("sprites.json"),
        &Value::object(vec![
            ("width", int(sheet.width as i32)),
            ("height", int(height)),
            ("sprites", Value::Object(boxes)),
        ]),
    )
}

fn bake_gui_sprite_loc(surface: &mut GraphicsController, loc: &str) -> IntImage {
    let sprite = surface.sprite_select_custom_loc(loc).unwrap_or_else(|| panic!("GUI sprite missing: {loc}"));
    bake_gui_sprite(surface, &sprite.borrow())
}

/// `bakeGuiSprite`: a sprite drawn at its own frame size over black and over white, its alpha recovered.
fn bake_gui_sprite(surface: &mut GraphicsController, sprite: &Sprite) -> IntImage {
    let w = sprite.something1;
    let h = sprite.something2;
    surface.pixel_data.fill(0x000000);
    let mut pass_a = Vec::new();
    for pass in 0..2 {
        if pass == 1 {
            pass_a = surface.pixel_data.clone();
            surface.pixel_data.fill(0xFFFFFF);
        }
        surface.draw_sprite_clipping(Some(sprite), ORIGIN_X, ORIGIN_Y, w, h, 0, 0, 0, false, 0, 1);
    }
    let pass_b = &surface.pixel_data;
    let mut img = IntImage::new(w as usize, h as usize, true);
    for y in 0..h {
        for x in 0..w {
            let i = ((ORIGIN_Y + y) * 512 + ORIGIN_X + x) as usize;
            if let Some(p) = recover(pass_a[i], pass_b[i]) {
                img.set_rgb(x as usize, y as usize, p);
            }
        }
    }
    img
}

/// A pixel drawn over black, then over white: its alpha is 1 - (white - black) / 255 and its colour the black pass
/// divided by that, so black and translucent pixels both survive; none below an alpha of 10.
fn recover(b: i32, w2: i32) -> Option<u32> {
    let dr = ((w2 >> 16) & 255) - ((b >> 16) & 255);
    let dg = ((w2 >> 8) & 255) - ((b >> 8) & 255);
    let db = (w2 & 255) - (b & 255);
    let a255 = 255 - (0.max(dr) + 0.max(dg) + 0.max(db)) / 3;
    if a255 < 10 {
        return None;
    }
    let r = 255.min(((b >> 16) & 255) * 255 / a255);
    let g = 255.min(((b >> 8) & 255) * 255 / a255);
    let bb = 255.min((b & 255) * 255 / a255);
    Some(((a255 << 24) | (r << 16) | (g << 8) | bb) as u32)
}

/// `compose`: an item's sprite at the ground size, cropped, with its anchor (the bottom middle) in its own pixels.
fn compose(surface: &mut GraphicsController, def: &ItemDef) -> Option<(IntImage, i32, i32)> {
    let sprite = surface.sprite_select_custom_item(def)?;
    surface.pixel_data.fill(0x000000);
    let mut pass_a = Vec::new();
    for pass in 0..2 {
        if pass == 1 {
            pass_a = surface.pixel_data.clone();
            surface.pixel_data.fill(0xFFFFFF);
        }
        surface.draw_sprite_clipping(
            Some(&sprite.borrow()),
            ORIGIN_X,
            ORIGIN_Y,
            ITEM_W,
            ITEM_H,
            def.picture_mask,
            0,
            def.blue_mask,
            false,
            0,
            1,
        );
    }
    let pass_b = &surface.pixel_data;
    let mut argb = vec![0u32; 512 * 512];
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (512, 512, -1, -1);
    for y in 0..512 {
        for x in 0..512 {
            let i = (y * 512 + x) as usize;
            let Some(p) = recover(pass_a[i], pass_b[i]) else {
                continue;
            };
            argb[i] = p;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    if max_x < 0 {
        return None;
    }
    let w = max_x - min_x + 1;
    let h = max_y - min_y + 1;
    let mut img = IntImage::new(w as usize, h as usize, true);
    for y in 0..h {
        for x in 0..w {
            let p = argb[((min_y + y) * 512 + (min_x + x)) as usize];
            if p != 0 {
                img.set_rgb(x as usize, y as usize, p);
            }
        }
    }
    Some((img, ORIGIN_X + ITEM_W / 2 - min_x, ORIGIN_Y + ITEM_H - min_y))
}
