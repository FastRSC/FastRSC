//! `NpcSpriteAtlasBaker`: every npc's frames as the client draws them, a frame for each of the eight walking
//! directions' three steps and the two combat stances, packed once per distinct image into one atlas
//! (`npc-atlas.png`, a quarter-size `npc-atlas-low.png`) with `npc-atlas.json` to find them. A frame's alpha is recovered
//! by drawing it over black and over white.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use fastrsc_client_render::defs::{EntityHandler, NpcDef};
use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::model::SpriteRef;
use fastrsc_client_render::two::graphics_controller::GraphicsController;
use fastrsc_java::number::round;
use fastrsc_java::string;
use fastrsc_map::json::Value;

use crate::bake_json::{self, int, non_null, text};
use crate::bake_png;
use crate::drawn_rect::DrawnRect;
use crate::java2d;

const LAYER_ORDER: [[usize; 12]; 8] = [
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4],
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4],
    [11, 3, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4],
    [3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [4, 3, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [11, 4, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3],
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4, 3],
];

/// Wide enough that the atlas stays within 8192 px on both sides, a common WebGL texture limit.
const ATLAS_WIDTH: i32 = 6144;
pub(crate) const LOW_FACTOR: i32 = 4;
const SURFACE: i32 = 512;
const ORIGIN_X: i32 = 160;
const ORIGIN_Y: i32 = 32;
const SCALE: f64 = 0.3;

pub struct Composed {
    pub img: IntImage,
    pub ax: i32,
    pub ay: i32,
}

struct Frame {
    id: i32,
    order: i32,
    frame: i32,
    img: IntImage,
    ax: i32,
    ay: i32,
}

pub fn export(defs: &EntityHandler, out_dir: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    let mut surface = surface(defs);
    let mut frames: Vec<Frame> = Vec::new();
    let mut meta = Vec::new();
    let mut skipped = 0;
    for id in 0..defs.npc_count() {
        let def = defs.npc_def(id);
        let mut any = false;
        for order in 0..10 {
            for walk in 0..3 {
                let Some(c) = compose(&mut surface, defs, def, order, walk) else {
                    continue;
                };
                frames.push(Frame { id, order, frame: walk, img: c.img, ax: c.ax, ay: c.ay });
                any = true;
            }
        }
        if any {
            let cmd1 = def.command1.as_deref();
            let cmd2 = def.command2.as_deref();
            let lvl = (def.strength + def.attack + def.defense + def.hits) / 4;
            meta.push(non_null(vec![
                ("id", int(id)),
                ("w", int(def.camera1)),
                ("h", int(def.camera2)),
                ("cs", int(def.combat_model)),
                ("ws", int(def.walk_model)),
                ("cw", int(def.combat_sprite)),
                ("atk", if def.attackable { int(1) } else { Value::Null }),
                ("lvl", if def.attackable { int(lvl) } else { Value::Null }),
                ("cmd1", text(cmd1.filter(|c| !string::is_blank(c)))),
                ("cmd2", text(cmd2.filter(|c| !string::is_blank(c)))),
                ("name", text(def.name.as_deref())),
            ]));
        } else {
            skipped += 1;
        }
    }

    // One place per distinct image: many defs share their sprites and colours.
    let images: Vec<&IntImage> = frames.iter().map(|f| &f.img).collect();
    let (unique, unique_of) = distinct(&images);
    let (rects, atlas_h) = shelve(&unique, ATLAS_WIDTH, LOW_FACTOR);
    let mut atlas = IntImage::new(ATLAS_WIDTH as usize, atlas_h as usize, true);
    for (u, img) in unique.iter().enumerate() {
        java2d::draw_over_clear(&mut atlas, img, rects[u][0], rects[u][1]);
    }
    let mut frame_meta = Vec::with_capacity(frames.len());
    for (i, f) in frames.iter().enumerate() {
        let r = rects[unique_of[i]];
        frame_meta.push(Value::object(vec![
            ("id", int(f.id)),
            ("o", int(f.order)),
            ("f", int(f.frame)),
            ("x", int(r[0])),
            ("y", int(r[1])),
            ("w", int(f.img.width as i32)),
            ("h", int(f.img.height as i32)),
            ("ax", int(f.ax)),
            ("ay", int(f.ay)),
        ]));
    }
    bake_png::write(&atlas, &out_dir.join("npc-atlas.png"))?;
    bake_png::write(&shrink(&atlas, LOW_FACTOR), &out_dir.join("npc-atlas-low.png"))?;
    let n_meta = meta.len();
    bake_json::write(
        &out_dir.join("npc-atlas.json"),
        &Value::object(vec![
            ("baked", Value::Int(bake_json::now_millis())),
            ("scale", Value::Double(SCALE)),
            ("width", int(ATLAS_WIDTH)),
            ("height", int(atlas_h)),
            ("lowFactor", int(LOW_FACTOR)),
            ("npcs", Value::Array(meta)),
            ("frames", Value::Array(frame_meta)),
        ]),
    )?;
    log(&format!(
        "npc sprite atlas: {} npcs, {} frames ({} distinct), {}x{}{}",
        n_meta,
        frames.len(),
        unique.len(),
        ATLAS_WIDTH,
        atlas_h,
        if skipped > 0 { format!(", skipped {skipped}") } else { String::new() }
    ));
    Ok(())
}

/// The distinct images of `images` in first-seen order, and each image's index among them (`PixelKey`).
pub(crate) fn distinct<'a>(images: &[&'a IntImage]) -> (Vec<&'a IntImage>, Vec<usize>) {
    let mut by_pixels: HashMap<(usize, usize, &'a [u32]), usize> = HashMap::new();
    let mut unique = Vec::new();
    let mut unique_of = Vec::with_capacity(images.len());
    for &img in images {
        let key = (img.width, img.height, &img.pixels[..]);
        let u = *by_pixels.entry(key).or_insert_with(|| {
            unique.push(img);
            unique.len() - 1
        });
        unique_of.push(u);
    }
    (unique, unique_of)
}

/// The shelf packing of `unique`, tallest first (a stable sort), each place aligned to `align`: the places and the
/// atlas's height.
pub(crate) fn shelve(unique: &[&IntImage], atlas_width: i32, align: i32) -> (Vec<[i32; 2]>, i32) {
    let align_up = |v: i32| (v + align - 1) / align * align;
    let mut order: Vec<usize> = (0..unique.len()).collect();
    order.sort_by(|&x, &y| (unique[y].height as i32 - unique[x].height as i32).cmp(&0));
    let mut pen_x = align;
    let mut pen_y = align;
    let mut shelf_h = 0;
    let mut rects = vec![[0; 2]; unique.len()];
    for u in order {
        let w = unique[u].width as i32;
        let h = unique[u].height as i32;
        if pen_x + w + align > atlas_width {
            pen_x = align;
            pen_y = align_up(pen_y + shelf_h + align);
            shelf_h = 0;
        }
        rects[u] = [pen_x, pen_y];
        pen_x = align_up(pen_x + w + align);
        shelf_h = shelf_h.max(h);
    }
    (rects, align_up(pen_y + shelf_h + align))
}

/// `shrink`: every `factor`th pixel, from the middle of its block.
pub fn shrink(img: &IntImage, factor: i32) -> IntImage {
    let f = factor as usize;
    let w = img.width / f;
    let h = img.height / f;
    let mut out = IntImage::new(w, h, true);
    for y in 0..h {
        for x in 0..w {
            out.set_rgb(x, y, img.get_rgb(x * f + f / 2, y * f + f / 2));
        }
    }
    out
}

/// `surface`: a 512-pixel square surface with the custom sprite pack read.
pub fn surface(defs: &EntityHandler) -> GraphicsController {
    let mut surface = GraphicsController::new(defs.config.clone(), SURFACE, SURFACE, 4501);
    assert!(surface.fill_sprite_tree(), "Custom_Sprites.osar missing — npc frames unavailable");
    surface
}

struct Layer {
    sprite: SpriteRef,
    x: i32,
    width: i32,
    color_variant: i32,
    base_color: i32,
}

/// `compose` (NpcSpriteAtlasBaker.java:231): frame `walk` of direction or stance `order`, cropped to what it draws,
/// with its anchor (the feet's middle) in its own pixels.
pub fn compose(
    surface: &mut GraphicsController,
    defs: &EntityHandler,
    def: &NpcDef,
    order: i32,
    walk: i32,
) -> Option<Composed> {
    let mut set = order;
    let mut layer_row = order;
    let mut flip = false;
    if set == 5 {
        set = 3;
        flip = true;
    } else if set == 6 {
        set = 2;
        flip = true;
    } else if set == 7 {
        set = 1;
        flip = true;
    } else if order == 8 || order == 9 {
        // The client draws both combat stances with layer row 2 and mirrors stance B.
        set = 5;
        flip = order == 9;
        layer_row = 2;
    }
    let width1 = 1.max(round(f64::from(def.camera1) * SCALE) as i32);
    let height = 1.max(round(f64::from(def.camera2) * SCALE) as i32);
    let variant_base = set * 3 + walk;

    // The layers, as both passes draw them.
    let mut layers = Vec::new();
    let mut rect = DrawnRect::new(SURFACE, SURFACE);
    for i in 0..12 {
        let layer = LAYER_ORDER[layer_row as usize][i];
        let anim_id = def.sprite(layer);
        if anim_id < 0 {
            continue;
        }
        let anim = defs.animation_def(anim_id);
        if set == 5 && !anim.has_a {
            continue;
        }
        let mut variant = variant_base;
        if flip && (1..=3).contains(&set) && anim.has_f {
            variant += 15;
        }
        let (Some(sprite), Some(base)) =
            (surface.sprite_select_custom(anim, variant), surface.sprite_select_custom(anim, 0))
        else {
            continue;
        };
        let s1 = sprite.borrow().something1;
        let s2 = sprite.borrow().something2;
        let s3 = base.borrow().something1;
        if s1 == 0 || s2 == 0 || s3 == 0 {
            continue;
        }
        let sprite_width = (s1 * width1) / s3;
        let x_offset = -(sprite_width - width1) / 2;
        let mut color_variant = anim.char_colour;
        let mut base_color = 0;
        if color_variant == 1 {
            base_color = def.skin_colour;
            color_variant = def.hair_colour;
        } else if anim_id >= 230 {
            base_color = def.skin_colour;
        } else if color_variant == 2 {
            color_variant = def.top_colour;
            base_color = def.skin_colour;
        } else if color_variant == 3 {
            base_color = def.skin_colour;
            color_variant = def.bottom_colour;
        }
        rect.add(&sprite.borrow(), ORIGIN_X + x_offset, ORIGIN_Y, sprite_width, height, flip);
        layers.push(Layer { sprite, x: ORIGIN_X + x_offset, width: sprite_width, color_variant, base_color });
    }
    if layers.is_empty() || rect.is_empty() {
        return None;
    }

    // Each pass on a cleared surface, black then white: only the rectangle the layers draw in is cleared and read,
    // since every pixel outside it is the background in both and recovers to nothing.
    let rw = rect.x1 - rect.x0;
    let rh = rect.y1 - rect.y0;
    let mut pass_a = vec![0i32; (rw * rh) as usize];
    for pass in 0..2 {
        rect.fill(&mut surface.pixel_data, if pass == 0 { 0x000000 } else { 0xFFFFFF });
        for l in &layers {
            surface.draw_sprite_clipping(
                Some(&l.sprite.borrow()),
                l.x,
                ORIGIN_Y,
                l.width,
                height,
                l.color_variant,
                l.base_color,
                0,
                flip,
                0,
                1,
            );
        }
        if pass == 0 {
            for y in 0..rh {
                let from = ((rect.y0 + y) * SURFACE + rect.x0) as usize;
                pass_a[(y * rw) as usize..((y + 1) * rw) as usize]
                    .copy_from_slice(&surface.pixel_data[from..from + rw as usize]);
            }
        }
    }
    let recovered = recover_alpha(&pass_a, &surface.pixel_data, &rect, SURFACE)?;
    Some(Composed {
        img: recovered.img,
        ax: ORIGIN_X + width1 / 2 - recovered.min_x,
        ay: ORIGIN_Y + height - recovered.min_y,
    })
}

pub(crate) struct Recovered {
    pub img: IntImage,
    pub min_x: i32,
    pub min_y: i32,
}

/// The two-background alpha recovery (ItemSpriteAtlasBaker.compose): each pixel's alpha from how far white shows
/// through it, its colour the black pass's undone by that alpha, cropped to the pixels of alpha 10 or more; none where
/// there are none.
pub(crate) fn recover_alpha(pass_a: &[i32], px: &[i32], rect: &DrawnRect, surface: i32) -> Option<Recovered> {
    let rw = rect.x1 - rect.x0;
    let rh = rect.y1 - rect.y0;
    let mut argb = vec![0i32; (rw * rh) as usize];
    let mut min_x = surface;
    let mut min_y = surface;
    let mut max_x = -1;
    let mut max_y = -1;
    for y in rect.y0..rect.y1 {
        for x in rect.x0..rect.x1 {
            let i = ((y - rect.y0) * rw + (x - rect.x0)) as usize;
            let b = pass_a[i];
            let w2 = px[(y * surface + x) as usize];
            let dr = ((w2 >> 16) & 255) - ((b >> 16) & 255);
            let dg = ((w2 >> 8) & 255) - ((b >> 8) & 255);
            let db = (w2 & 255) - (b & 255);
            let a255 = 255 - (0.max(dr) + 0.max(dg) + 0.max(db)) / 3;
            if a255 < 10 {
                continue;
            }
            let r = 255.min(((b >> 16) & 255) * 255 / a255);
            let g = 255.min(((b >> 8) & 255) * 255 / a255);
            let bb = 255.min((b & 255) * 255 / a255);
            argb[i] = (a255 << 24) | (r << 16) | (g << 8) | bb;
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
            let p = argb[((min_y - rect.y0 + y) * rw + (min_x - rect.x0 + x)) as usize];
            if p != 0 {
                img.set_rgb(x as usize, y as usize, p as u32);
            }
        }
    }
    Some(Recovered { img, min_x, min_y })
}
