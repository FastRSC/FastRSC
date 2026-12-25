//! `openrsc.bot.render.ObjectSpriteRenderer`: one top-down sprite per scenery object (id, direction), drawn as the
//! client draws it: its model placed as the client places it, the client's rasteriser, the camera straight down. The
//! terrain is taken out of the scene, so what nothing draws stays transparent.

use crate::defs::EntityHandler;
use crate::image::IntImage;
use crate::render::world_renderer::WorldRenderer;

/// The render scale: 128 world units times `2^SHIFT / zoom` pixels a tile.
pub const PX_PER_TILE: i32 = 40;
/// The frame's side in pixels: the largest object and its canopy fit.
const FRAME: i32 = 1024;
/// The perspective's focal shift, the client's own (`m_qd`, 9).
const SHIFT: i32 = 9;
/// The model's height in 256ths, between its turn and its translation.
const Y_SQUASH: i32 = 64;
/// Straight down: the in-game pitch clamp's top-down limit.
const PITCH_TOP_DOWN: i32 = 768;
/// The yaw that turns a straight-down render into the web map's orientation.
const YAW_MAP: i32 = 512;
/// The local tile the object is placed on.
const LOCAL_X: i32 = 48;
const LOCAL_Z: i32 = 48;

/// `ObjectSpriteRenderer.Sprite`: the cropped image, the footprint centre's ground point from its top-left, and the
/// pixels a tile it was drawn at.
#[derive(Clone, Debug)]
pub struct Sprite {
    pub image: IntImage,
    pub anchor_x: i32,
    pub anchor_y: i32,
    pub px_per_tile: i32,
}

pub struct ObjectSpriteRenderer {
    r: WorldRenderer,
    zoom: i32,
}

impl ObjectSpriteRenderer {
    pub fn new(cache_dir: &str) -> ObjectSpriteRenderer {
        Self::with_shift(cache_dir, SHIFT)
    }

    /// `ObjectSpriteRenderer(cacheDir, shift)` (ObjectSpriteRenderer.java:93).
    pub fn with_shift(cache_dir: &str, shift: i32) -> ObjectSpriteRenderer {
        let zoom = 128 * (1 << shift) / PX_PER_TILE;
        let mut r = WorldRenderer::new(cache_dir, FRAME, FRAME);
        r.load_models();
        r.set_orthographic(0);
        r.set_projection_shift(shift);
        // Any region works: the object and the camera use the same elevation reference, so terrain height cancels.
        r.load_region(50 * 48 + 23, 50 * 48 + 23, 0);
        r.remove_roofs(0);
        r.remove_all_walls();
        r.remove_landscape();
        ObjectSpriteRenderer { r, zoom }
    }

    pub fn defs(&self) -> &EntityHandler {
        self.r.defs()
    }

    /// `hasModel`: whether object `id` has a model to render.
    pub fn has_model(&mut self, id: i32) -> bool {
        let Some(m) = self.r.place_object_client(id, LOCAL_X, LOCAL_Z, 0) else { return false };
        self.r.remove_model(&m);
        true
    }

    /// `render(id, direction)`: straight down, in the map's orientation.
    pub fn render(&mut self, id: i32, direction: i32) -> Option<Sprite> {
        self.render_view(id, direction, PITCH_TOP_DOWN, YAW_MAP, Y_SQUASH)
    }

    /// `renderAtPitch`.
    pub fn render_at_pitch(&mut self, id: i32, direction: i32, pitch: i32) -> Option<Sprite> {
        self.render_view(id, direction, pitch, YAW_MAP, Y_SQUASH)
    }

    /// `render(id, direction, pitch, yaw, ySquash)` (ObjectSpriteRenderer.java:142): from a camera at `pitch` and
    /// `yaw`, in 1024ths of a turn, the model's height scaled by `y_squash` 256ths; none when it draws nothing.
    pub fn render_view(&mut self, id: i32, direction: i32, pitch: i32, yaw: i32, y_squash: i32) -> Option<Sprite> {
        let m = self.r.place_object_client(id, LOCAL_X, LOCAL_Z, direction)?;
        m.borrow_mut().set_scale256(256, y_squash, 256);
        let (x_size, z_size) = {
            let def = self.r.defs().object_def(id);
            if direction == 0 || direction == 4 { (def.width, def.height) } else { (def.height, def.width) }
        };
        // The footprint centre's ground point, as the placement reckons it.
        let cam_x = (LOCAL_X * 2 + x_size) * 128 / 2;
        let cam_z = (LOCAL_Z * 2 + z_size) * 128 / 2;
        // A model that towers past the frame's edge is drawn again from twice as far, never past the scene's depth.
        let mut attempt = 0;
        let sprite = loop {
            let frame = self.r.render_argb(cam_x, cam_z, 180, pitch, yaw, 0, self.zoom << attempt);
            if !touches_edge(&frame) || (self.zoom << (attempt + 1)) > 24500 {
                break crop(&frame, PX_PER_TILE >> attempt);
            }
            attempt += 1;
        };
        self.r.remove_model(&m);
        sprite
    }
}

/// `touchesEdge`: whether an opaque pixel lies on the frame's border.
fn touches_edge(f: &IntImage) -> bool {
    let (w, h) = (f.width, f.height);
    let px = &f.pixels;
    for x in 0..w {
        if (px[x] >> 24) != 0 || (px[(h - 1) * w + x] >> 24) != 0 {
            return true;
        }
    }
    for y in 0..h {
        if (px[y * w] >> 24) != 0 || (px[y * w + w - 1] >> 24) != 0 {
            return true;
        }
    }
    false
}

/// `crop`: the opaque bounding box, its anchor the frame's centre from the crop's corner.
fn crop(frame: &IntImage, px_per_tile: i32) -> Option<Sprite> {
    let (w, h) = (frame.width as i32, frame.height as i32);
    let px = &frame.pixels;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, -1, -1);
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            if (px[(row + x) as usize] >> 24) != 0 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if max_x < 0 {
        return None;
    }
    let cw = (max_x - min_x + 1) as usize;
    let ch = (max_y - min_y + 1) as usize;
    let mut out = IntImage::new(cw, ch, true);
    for y in 0..ch {
        let from = ((min_y as usize + y) * w as usize) + min_x as usize;
        out.pixels[y * cw..(y + 1) * cw].copy_from_slice(&px[from..from + cw]);
    }
    Some(Sprite { image: out, anchor_x: w / 2 - min_x, anchor_y: h / 2 - min_y, px_per_tile })
}
