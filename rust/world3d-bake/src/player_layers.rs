//! `PlayerLayerAtlasBaker`: every wearable animation's frames, a layer at a time, with their recolourable pixels
//! tagged rather than coloured (`player-layers/atlas.png`, `player-layers/index.json`): the viewer composes a player
//! from the layers and recolours the tagged pixels with the player's hair, top, bottom and skin colours. A tagged pixel
//! carries its tag in the alpha byte and its shade in the colour.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use fastrsc_client_render::defs::{AnimationDef, EntityHandler};
use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::two::graphics_controller::GraphicsController;
use fastrsc_java::number::round;
use fastrsc_map::json::Value;

use crate::bake_json::{self, int, ints};
use crate::bake_png;
use crate::drawn_rect::DrawnRect;

struct Tagged {
    argb: Vec<i32>,
    w: i32,
    h: i32,
    dx: i32,
    dy: i32,
}

const HAIR: [i32; 10] =
    [0xffc030, 0xffa040, 0x805030, 0x604020, 0x303030, 0xff6020, 0xff4000, 0xffffff, 0x00ff00, 0x00ffff];
const CLOTHING: [i32; 15] = [
    0xff0000, 0xff8000, 0xffe000, 0xa0e000, 0x00e000, 0x008000, 0x00a080, 0x00b0ff, 0x0080ff, 0x0030f0, 0xe000e0,
    0x303030, 0x604000, 0x805000, 0xffffff,
];
/// The client's whole table: the five original colours, then the unlockable ones a server may send.
/// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/mudclient.java#L150
const SKIN: [i32; 43] = [
    0xecded0, 0xccb366, 0xb38c40, 0x997326, 0x906020, 0x000000, 0x000004, 0x0066ff, 0x009000, 0x3cb371, 0x55bfee,
    0x55cfff, 0x604020, 0x663300, 0x6f5737, 0x705010, 0x804000, 0x996633, 0x999999, 0xac9e90, 0xdcc399, 0xdccea0,
    0xdcffd0, 0xdd3040, 0xeaded2, 0xeceed0, 0xecfed0, 0xecffd0, 0xfceee0, 0xff3333, 0xff9f55, 0xffded2, 0xfffef0,
    0xffffff, 0x00a0a0, 0xffff00, 0xff69b4, 0x0180a2, 0x86668e, 0x663399, 0xb5ff1d, 0xa0c0c0, 0x608080,
];

const LAYER_ORDER: [[i32; 12]; 8] = [
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4],
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3, 4],
    [11, 3, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4],
    [3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [3, 4, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [4, 3, 2, 9, 7, 1, 6, 10, 8, 11, 0, 5],
    [11, 4, 2, 9, 7, 1, 6, 10, 0, 5, 8, 3],
    [11, 2, 9, 7, 1, 6, 10, 0, 5, 8, 4, 3],
];

const SCALE: f64 = 0.3;
const PLAYER_W: i32 = 145;
const PLAYER_H: i32 = 220;
const ORIGIN_X: i32 = 160;
const ORIGIN_Y: i32 = 32;
const SURF: i32 = 512;

const T_HAIR: i32 = 0xFE;
const T_TOP: i32 = 0xFD;
const T_BOTTOM: i32 = 0xFC;
const T_SKIN: i32 = 0xFB;
/// Two probe draws, the char, skin and blue masks set to rotated primaries: a char pixel comes out red then green,
/// skin green then blue, blue-masked blue then red, and an unmasked pixel the same in both.
/// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/graphics/two/GraphicsController.java#L1057
const A_CHAR: i32 = 0xFF0101;
const A_SKIN: i32 = 0x01FF01;
const A_BLUE: i32 = 0x0101FF;
const B_CHAR: i32 = 0x01FF01;
const B_SKIN: i32 = 0x0101FF;
const B_BLUE: i32 = 0xFF0101;

struct Baker<'a> {
    defs: &'a EntityHandler,
    surface: GraphicsController,
    width1: i32,
    height: i32,
    normal_uid: HashMap<i64, usize>,
    normal_place: HashMap<i64, i32>,
}

pub fn export(defs: &EntityHandler, out_dir: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    let mut s = GraphicsController::new(defs.config.clone(), SURF, SURF, 4501);
    if !s.fill_sprite_tree() {
        return Err(io::Error::other("Custom_Sprites.osar missing"));
    }
    Baker {
        defs,
        surface: s,
        width1: 1.max(round(f64::from(PLAYER_W) * SCALE) as i32),
        height: 1.max(round(f64::from(PLAYER_H) * SCALE) as i32),
        normal_uid: HashMap::new(),
        normal_place: HashMap::new(),
    }
    .run(out_dir, log)
}

impl Baker<'_> {
    fn run(&mut self, out_dir: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
        std::fs::create_dir_all(out_dir)?;
        let mut unique: Vec<Tagged> = Vec::new();
        let mut by_hash: HashMap<String, usize> = HashMap::new();
        let mut crops: Vec<(String, Value)> = Vec::new();
        let anim_count = self.defs.animation_count();
        let mut baked = 0;

        for anim_id in 0..anim_count {
            let anim = self.defs.animation_def(anim_id).clone();
            if !is_wearable(&anim) {
                continue;
            }
            let mut slots: Vec<(String, Value)> = Vec::new();
            for slot_class in [0, 3, 4] {
                let mut frames: Vec<(String, Value)> = Vec::new();
                for order in 0..10 {
                    for walk in 0..3 {
                        let Some(t) = self.bake_layer(&anim, slot_class, order, walk) else {
                            continue;
                        };
                        let (dx, dy) = (t.dx, t.dy);
                        let hash = hash(&t);
                        let mut uid = by_hash.get(&hash).copied();
                        // The hash only finds a candidate; a collision costs a duplicate crop, never a wrong one.
                        if uid.is_some_and(|u| !same_pixels(&unique[u], &t)) {
                            uid = None;
                        }
                        let uid = match uid {
                            Some(u) => u,
                            None => {
                                let u = unique.len();
                                unique.push(t);
                                by_hash.entry(hash).or_insert(u);
                                u
                            }
                        };
                        let k = key(anim_id, 0, order, walk);
                        if slot_class != 0 {
                            if self.normal_uid.get(&k) == Some(&uid) && self.same_place(k, dx, dy) {
                                continue;
                            }
                        } else {
                            self.normal_uid.insert(k, uid);
                            self.normal_place.insert(k, (dx << 16) | (dy & 0xFFFF));
                        }
                        frames.push((format!("{order},{walk}"), ints(&[uid as i32, dx, dy])));
                        baked += 1;
                    }
                }
                if !frames.is_empty() {
                    slots.push((slot_class.to_string(), Value::Object(frames)));
                }
            }
            if !slots.is_empty() {
                crops.push((anim_id.to_string(), Value::Object(slots)));
            }
        }

        let atlas_w = 2048;
        let mut region_x = vec![0; unique.len()];
        let mut region_y = vec![0; unique.len()];
        let (mut pen_x, mut pen_y, mut row_h) = (0, 0, 0);
        for (i, t) in unique.iter().enumerate() {
            if pen_x + t.w > atlas_w {
                pen_x = 0;
                pen_y += row_h;
                row_h = 0;
            }
            region_x[i] = pen_x;
            region_y[i] = pen_y;
            pen_x += t.w + 1;
            row_h = row_h.max(t.h + 1);
        }
        let atlas_h = pen_y + row_h;
        let mut atlas = IntImage::new(atlas_w as usize, 1.max(atlas_h) as usize, true);
        for (i, t) in unique.iter().enumerate() {
            for y in 0..t.h {
                for x in 0..t.w {
                    let p = t.argb[(y * t.w + x) as usize];
                    if p != 0 {
                        atlas.set_rgb((region_x[i] + x) as usize, (region_y[i] + y) as usize, p as u32);
                    }
                }
            }
        }
        bake_png::write(&atlas, &out_dir.join("atlas.png"))?;

        let atlas_regions: Vec<Value> =
            unique.iter().enumerate().map(|(i, t)| ints(&[region_x[i], region_y[i], t.w, t.h])).collect();
        bake_json::write(
            &out_dir.join("index.json"),
            &Value::object(vec![
                ("baked", Value::Int(bake_json::now_millis())),
                ("scale", Value::Double(SCALE)),
                ("originX", int(ORIGIN_X)),
                ("originY", int(ORIGIN_Y)),
                ("width1", int(self.width1)),
                ("height", int(self.height)),
                (
                    "palettes",
                    Value::object(vec![("hair", ints(&HAIR)), ("clothing", ints(&CLOTHING)), ("skin", ints(&SKIN))]),
                ),
                ("layerOrder", Value::Array(LAYER_ORDER.iter().map(|r| ints(r)).collect())),
                ("atlasW", int(atlas_w)),
                ("atlasH", int(1.max(atlas_h))),
                ("atlas", Value::Array(atlas_regions)),
                ("crops", Value::Object(crops)),
            ]),
        )?;
        log(&format!(
            "player layer atlas: {} frame-layers, {} unique crops, atlas {}x{}",
            baked,
            unique.len(),
            atlas_w,
            1.max(atlas_h)
        ));
        Ok(())
    }

    fn bake_layer(&mut self, anim: &AnimationDef, layer_slot: i32, order: i32, walk: i32) -> Option<Tagged> {
        let mut set = order;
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
            set = 5;
            flip = order == 9;
        }
        let mut variant = set * 3 + walk;
        let mut ox = 0;
        let mut oy = 0;
        if flip && (1..=3).contains(&set) {
            if anim.has_f {
                variant += 15;
            } else if layer_slot == 4 || layer_slot == 3 {
                let opposite = set * 3 + (2 - walk);
                let shift = match (layer_slot, set) {
                    (4, 1) => Some((-22, -3)),
                    (4, 2) => Some((0, -8)),
                    (4, 3) => Some((26, -5)),
                    (3, 1) => Some((22, 3)),
                    (3, 2) => Some((0, 8)),
                    (3, 3) => Some((-26, 5)),
                    _ => None,
                };
                if let Some((sx, sy)) = shift {
                    variant = opposite;
                    ox = sx;
                    oy = sy;
                }
            }
        }
        if set == 5 && !anim.has_a {
            return None;
        }
        let sprite = self.surface.sprite_select_custom(anim, variant)?;
        let base = self.surface.sprite_select_custom(anim, 0)?;
        let sprite = sprite.borrow();
        let s1 = sprite.something1;
        let s2 = sprite.something2;
        let s3 = base.borrow().something1;
        if s1 == 0 || s2 == 0 || s3 == 0 {
            return None;
        }
        let (width1, height) = (self.width1, self.height);
        let sprite_width = (s1 * width1) / s3;
        let x_offset = (ox * width1) / s1 - (sprite_width - width1) / 2;
        let y_offset = (oy * height) / s2;
        let blue = anim.blue_mask;
        let draw_x = ORIGIN_X + x_offset;
        let draw_y = ORIGIN_Y + y_offset;

        // Both probes on a cleared surface: only the rectangle the sprite draws in is cleared and read, since every
        // pixel outside it is empty in both.
        let mut rect = DrawnRect::new(SURF, SURF);
        rect.add(&sprite, draw_x, draw_y, sprite_width, height, flip);
        if rect.is_empty() {
            return None;
        }
        let rw = rect.x1 - rect.x0;
        let rh = rect.y1 - rect.y0;
        rect.fill(&mut self.surface.pixel_data, 0);
        self.surface.draw_sprite_clipping(
            Some(&sprite),
            draw_x,
            draw_y,
            sprite_width,
            height,
            A_CHAR,
            A_SKIN,
            A_BLUE,
            flip,
            0,
            1,
        );
        let mut probe_a = vec![0i32; (rw * rh) as usize];
        for y in 0..rh {
            let from = ((rect.y0 + y) * SURF + rect.x0) as usize;
            probe_a[(y * rw) as usize..((y + 1) * rw) as usize]
                .copy_from_slice(&self.surface.pixel_data[from..from + rw as usize]);
        }
        rect.fill(&mut self.surface.pixel_data, 0);
        self.surface.draw_sprite_clipping(
            Some(&sprite),
            draw_x,
            draw_y,
            sprite_width,
            height,
            B_CHAR,
            B_SKIN,
            B_BLUE,
            flip,
            0,
            1,
        );

        let cc = anim.char_colour;
        let equipment_fixed = !(1..=3).contains(&cc);
        let char_fixed = anim.char_colour;
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (SURF, SURF, -1, -1);
        let mut tag = vec![0i32; (rw * rh) as usize];
        let px = &self.surface.pixel_data;
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                let i = ((y - rect.y0) * rw + (x - rect.x0)) as usize;
                let a = probe_a[i];
                let b = px[(y * SURF + x) as usize];
                if a == 0 && b == 0 {
                    continue;
                }
                let p = classify(a, b, equipment_fixed, char_fixed, blue);
                if p == 0 {
                    continue;
                }
                tag[i] = p;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        if max_x < 0 {
            return None;
        }
        let (w, h) = (max_x - min_x + 1, max_y - min_y + 1);
        let mut argb = vec![0i32; (w * h) as usize];
        for y in 0..h {
            let from = ((min_y - rect.y0 + y) * rw + (min_x - rect.x0)) as usize;
            argb[(y * w) as usize..((y + 1) * w) as usize].copy_from_slice(&tag[from..from + w as usize]);
        }
        Some(Tagged { argb, w, h, dx: min_x, dy: min_y })
    }

    fn same_place(&self, k: i64, dx: i32, dy: i32) -> bool {
        self.normal_place.get(&k).is_some_and(|&p| p == ((dx << 16) | (dy & 0xFFFF)))
    }
}

fn key(anim_id: i32, slot: i32, order: i32, walk: i32) -> i64 {
    (i64::from(anim_id) << 20) | i64::from((slot << 8) | (order << 4) | walk)
}

fn classify(a: i32, b: i32, equipment_fixed: bool, char_fixed: i32, blue_mask: i32) -> i32 {
    let (ar, ag, ab) = ((a >> 16) & 255, (a >> 8) & 255, a & 255);
    if a == b {
        return (0xFF000000u32 as i32) | (a & 0xFFFFFF);
    }
    if ag == 0 && ab == 0 && ar > 0 {
        let shade = ar;
        if equipment_fixed {
            return (0xFF000000u32 as i32) | mul(if char_fixed == 0 { 0xFFFFFF } else { char_fixed }, shade);
        }
        let tag = if char_fixed == 1 {
            T_HAIR
        } else if char_fixed == 2 {
            T_TOP
        } else {
            T_BOTTOM
        };
        return (tag << 24) | (shade << 16) | (shade << 8) | shade;
    }
    if ar == 0 && ab == 0 && ag > 0 {
        let shade = ag;
        return (T_SKIN << 24) | (shade << 16) | (shade << 8) | shade;
    }
    if ar == 0 && ag == 0 && ab > 0 {
        return (0xFF000000u32 as i32) | mul(if blue_mask == 0 { 0xFFFFFF } else { blue_mask }, ab);
    }
    (0xFF000000u32 as i32) | (a & 0xFFFFFF)
}

fn mul(colour: i32, shade: i32) -> i32 {
    let r = (((colour >> 16) & 255) * shade) / 255;
    let g = (((colour >> 8) & 255) * shade) / 255;
    let bl = ((colour & 255) * shade) / 255;
    (r << 16) | (g << 8) | bl
}

fn same_pixels(a: &Tagged, b: &Tagged) -> bool {
    a.w == b.w && a.h == b.h && a.argb == b.argb
}

fn is_wearable(anim: &AnimationDef) -> bool {
    matches!(anim.category.as_deref(), Some("player") | Some("equipment"))
}

/// `hash`: FNV-1a of the size and pixels, as `Long.toHexString` writes it.
fn hash(t: &Tagged) -> String {
    let p = 1099511628211i64;
    let mut h: i64 = 1469598103934665603;
    h = (h ^ i64::from(t.w)).wrapping_mul(p);
    h = (h ^ i64::from(t.h)).wrapping_mul(p);
    for &x in &t.argb {
        h = (h ^ i64::from(x as u32)).wrapping_mul(p);
    }
    format!("{:x}", h as u64)
}
