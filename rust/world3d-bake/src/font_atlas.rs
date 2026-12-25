//! `FontAtlasBaker`: the client's bold 12-point font (`h12b.jf`) as an atlas of white glyphs (`font-h12b.png`,
//! `font-h12b.json`) and as a TrueType file (`font-h12b.ttf`).

use std::io;
use std::path::Path;

use fastrsc_client_render::data;
use fastrsc_client_render::image::IntImage;
use fastrsc_map::json::Value;

use crate::bake_json::{self, int};
use crate::bake_png;
use crate::true_type_writer::{self, GlyphSpec};

pub const CHARSET: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!\"\u{a3}$%^&*()-_=+[{]};:'@#~,<.>/?\\| ";
pub const FAMILY: &str = "RSC h12b";
const PADDING: i32 = 1;

struct Glyph {
    c: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    xo: i32,
    yo: i32,
    adv: i32,
}

pub fn export(cache_dir: &str, out_dir: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    let archive = data::unpack_archive(&Path::new(cache_dir).join("video").join("library.orsc"));
    let font: Vec<i32> = data::load_data("h12b.jf", 0, &archive)
        .expect("h12b.jf missing from library.orsc")
        .iter()
        .map(|&b| i32::from(b as i8))
        .collect();
    let charset: Vec<u16> = CHARSET.encode_utf16().collect();

    let line_height = font[8] - 1;
    let mut atlas_w = PADDING;
    let mut atlas_h = 0;
    for i in 0..charset.len() {
        let idx = i * 9;
        atlas_w += 0.max(font[idx + 3]) + PADDING;
        atlas_h = atlas_h.max(0.max(font[idx + 4]));
    }
    atlas_h += 2 * PADDING;

    let mut atlas = IntImage::new(atlas_w as usize, atlas_h as usize, true);
    let mut chars = Vec::with_capacity(charset.len());
    let mut pen_x = PADDING;
    for (i, &c) in charset.iter().enumerate() {
        let idx = i * 9;
        let w = 0.max(font[idx + 3]);
        let h = 0.max(font[idx + 4]);
        let data_addr = (font[idx] << 14) + (font[idx + 1] << 7) + font[idx + 2];
        for y in 0..h {
            for x in 0..w {
                if font[(data_addr + y * w + x) as usize] != 0 {
                    atlas.set_rgb((pen_x + x) as usize, (PADDING + y) as usize, 0xFFFFFFFF);
                }
            }
        }
        chars.push(Glyph {
            c: i32::from(c),
            x: pen_x,
            y: PADDING,
            w,
            h,
            xo: font[idx + 5],
            yo: font[idx + 6],
            adv: font[idx + 7],
        });
        pen_x += w + PADDING;
    }

    let mut ascent = 1;
    let mut descent = 1;
    for g in &chars {
        ascent = ascent.max(g.yo);
        descent = descent.max(g.h - g.yo);
    }
    let mut ttf_glyphs = Vec::with_capacity(charset.len());
    for (i, &c) in charset.iter().enumerate() {
        let idx = i * 9;
        let w = 0.max(font[idx + 3]);
        let h = 0.max(font[idx + 4]);
        let data_addr = (font[idx] << 14) + (font[idx + 1] << 7) + font[idx + 2];
        ttf_glyphs.push(GlyphSpec {
            code: i32::from(c),
            adv: font[idx + 7],
            xo: font[idx + 5],
            yo: font[idx + 6],
            rects: true_type_writer::merge_pixels(|x, y| font[(data_addr + y * w + x) as usize] != 0, w, h),
        });
    }
    let ttf = true_type_writer::build(FAMILY, ascent, descent, &ttf_glyphs);
    std::fs::write(out_dir.join("font-h12b.ttf"), &ttf)?;

    bake_png::write(&atlas, &out_dir.join("font-h12b.png"))?;
    let glyphs: Vec<Value> = chars
        .iter()
        .map(|g| {
            Value::object(vec![
                ("c", int(g.c)),
                ("x", int(g.x)),
                ("y", int(g.y)),
                ("w", int(g.w)),
                ("h", int(g.h)),
                ("xo", int(g.xo)),
                ("yo", int(g.yo)),
                ("adv", int(g.adv)),
            ])
        })
        .collect();
    bake_json::write(
        &out_dir.join("font-h12b.json"),
        &Value::object(vec![
            ("baked", Value::Int(bake_json::now_millis())),
            ("width", int(atlas_w)),
            ("height", int(atlas_h)),
            ("lineHeight", int(line_height)),
            ("chars", Value::Array(glyphs)),
        ]),
    )?;
    log(&format!(
        "font atlas h12b: {} glyphs, {}x{}, lineHeight {}, ttf {} bytes",
        charset.len(),
        atlas_w,
        atlas_h,
        line_height,
        ttf.len()
    ));
    Ok(())
}
