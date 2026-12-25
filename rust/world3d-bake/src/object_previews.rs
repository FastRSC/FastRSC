//! `ObjectPreviewBaker`: a picture of each object the table names, from its own view and turn, at most
//! [`MAX_SIDE`] pixels a side (`object-previews.png`, `object-previews.json`).

use std::io;
use std::path::Path;

use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::render::object_sprite_renderer::ObjectSpriteRenderer;
use fastrsc_map::json::{Node, Value};

use crate::bake_json::{self, int};
use crate::bake_png;
use crate::java2d;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Front,
    Above,
    Top,
}

impl View {
    pub fn pitch(self) -> i32 {
        match self {
            View::Front => 1000,
            View::Above => 912,
            View::Top => 768,
        }
    }

    pub fn y_squash(self) -> i32 {
        match self {
            View::Front => 256,
            View::Above => 256,
            View::Top => 64,
        }
    }

    /// `View.valueOf(name.toUpperCase(Locale.ROOT))`.
    fn value_of(name: &str) -> View {
        match name.to_ascii_uppercase().as_str() {
            "FRONT" => View::Front,
            "ABOVE" => View::Above,
            "TOP" => View::Top,
            other => panic!("No enum constant openrsc.maprender.bake.ObjectPreviewBaker.View.{other}"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub id: i32,
    pub name: String,
    pub view: View,
    pub turn: i32,
}

pub const MAX_SIDE: i32 = 128;
const MAX_OBJECTS: i32 = 4000;
const ATLAS_WIDTH: i32 = 2048;
const PADDING: i32 = 1;

/// `tableJson`: the table the bake draws from, as the jar holds it.
pub fn table_json() -> &'static str {
    include_str!(
        "../../../rsc-map-renderer/world3d-bake/src/main/resources/openrsc/maprender/bake/object-previews.json"
    )
}

/// `table`.
pub fn table() -> Vec<Row> {
    let root = Node::parse(table_json()).expect("object-previews.json parses");
    root.elements()
        .map(|r| Row {
            id: r.path("id").as_int_or(-1),
            name: r.path("name").as_string_or(""),
            view: View::value_of(&r.path("view").as_string_or("")),
            turn: r.path("turn").as_int_or(-1),
        })
        .collect()
}

/// `objectsWithModels`: the ids below 4000 whose own definition has a model.
pub fn objects_with_models(renderer: &mut ObjectSpriteRenderer) -> Vec<i32> {
    let mut ids = Vec::new();
    for id in 0..MAX_OBJECTS {
        if renderer.defs().object_def(id).id == id && renderer.has_model(id) {
            ids.push(id);
        }
    }
    ids
}

pub fn export(cache_dir: &str, out_dir: &Path, log: &mut dyn FnMut(&str)) -> io::Result<()> {
    bake(&mut ObjectSpriteRenderer::new(cache_dir), &table(), out_dir, "object-previews", log)
}

pub fn bake(
    renderer: &mut ObjectSpriteRenderer,
    rows: &[Row],
    out_dir: &Path,
    name: &str,
    log: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let mut drawn: Vec<(i32, IntImage)> = Vec::new();
    let mut empty = 0;
    for row in rows {
        match preview(renderer, row) {
            Some(img) => drawn.push((row.id, img)),
            None => empty += 1,
        }
    }
    drawn.sort_by(|a, b| (b.1.height as i32 - a.1.height as i32).cmp(&0));
    let mut entries: Vec<[i32; 5]> = Vec::new();
    let mut pen_x = PADDING;
    let mut pen_y = PADDING;
    let mut shelf_h = 0;
    for (id, img) in &drawn {
        let w = img.width as i32;
        let h = img.height as i32;
        if pen_x + w + PADDING > ATLAS_WIDTH {
            pen_x = PADDING;
            pen_y += shelf_h + PADDING;
            shelf_h = 0;
        }
        entries.push([*id, pen_x, pen_y, w, h]);
        pen_x += w + PADDING;
        shelf_h = shelf_h.max(h);
    }
    let mut atlas = IntImage::new(ATLAS_WIDTH as usize, 1.max(pen_y + shelf_h + PADDING) as usize, true);
    for (i, (_, img)) in drawn.iter().enumerate() {
        java2d::draw_over_clear(&mut atlas, img, entries[i][1], entries[i][2]);
    }
    entries.sort_by(|a, b| (a[0] - b[0]).cmp(&0));
    bake_png::write(&atlas, &out_dir.join(format!("{name}.png")))?;
    let list: Vec<Value> = entries
        .iter()
        .map(|e| {
            Value::object(vec![
                ("id", int(e[0])),
                ("x", int(e[1])),
                ("y", int(e[2])),
                ("w", int(e[3])),
                ("h", int(e[4])),
            ])
        })
        .collect();
    bake_json::write(&out_dir.join(format!("{name}.json")), &Value::object(vec![("entries", Value::Array(list))]))?;
    log(&format!(
        "{}: {} objects, {} px tall{}",
        name,
        entries.len(),
        atlas.height,
        if empty > 0 { format!(", {empty} drew nothing") } else { String::new() }
    ));
    Ok(())
}

/// `preview`: the object drawn from the row's view, area-averaged down to [`MAX_SIDE`] where it is larger.
pub fn preview(renderer: &mut ObjectSpriteRenderer, row: &Row) -> Option<IntImage> {
    let s = renderer.render_view(row.id, 0, row.view.pitch(), row.turn * 128, row.view.y_squash())?;
    let img = s.image;
    let side = (img.width as i32).max(img.height as i32);
    if side <= MAX_SIDE {
        return Some(img);
    }
    let w = 1.max(img.width as i32 * MAX_SIDE / side);
    let h = 1.max(img.height as i32 * MAX_SIDE / side);
    Some(java2d::area_average(&img, w as usize, h as usize))
}
