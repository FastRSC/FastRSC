//! `OccluderField`: the heights that stand over the drawn map's ground, by floor, at [`RES`] texels a tile: the
//! ground, and the lowest and highest point of any wall or scenery over each texel. The viewer reads it to know what
//! hides a spot from a camera above.

use std::io;
use std::path::Path;

use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::render::world_renderer::WorldRenderer;
use fastrsc_client_render::three::mesh_exporter::MeshExporter;
use fastrsc_client_render::three::region_exporter;
use fastrsc_game_data::defs::scenery_locs;
use fastrsc_game_data::geometry::hidden_area;
use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_java::number::{round, round_float};
use fastrsc_map::json::Value;

use crate::bake_json::{self, int};
use crate::java2d::hypot;
use crate::landscape_sector_provider::LandscapeSectorProvider;
use crate::mesh_bundles;

pub const RES: i32 = 2;
pub const MARGIN: i32 = 10;

const FLOORS: usize = 4;
const WIN_MIN: i32 = 24;
const WIN_MAX: i32 = 72;
const TILE: i32 = 128;
const EDGE_STEPS: i32 = 2;
const SUB: i32 = 2;
const SUB_SEE_THROUGH: i32 = 4;

struct Floor {
    ground: Vec<f32>,
    low: Vec<f32>,
    high: Vec<f32>,
}

impl Floor {
    fn new(texels: usize) -> Floor {
        Floor { ground: vec![0.0; texels], low: vec![f32::INFINITY; texels], high: vec![f32::NEG_INFINITY; texels] }
    }
}

pub struct OccluderField {
    x0: i32,
    z0: i32,
    width: i32,
    height: i32,
    floors: Vec<Floor>,
}

impl OccluderField {
    pub fn new(area: &hidden_area::Tiles) -> OccluderField {
        let width = (area.x1 - area.x0 + 2 * MARGIN) * RES + 1;
        let height = (area.z1 - area.z0 + 2 * MARGIN) * RES + 1;
        OccluderField {
            x0: area.x0 - MARGIN,
            z0: area.z0 - MARGIN,
            width,
            height,
            floors: (0..FLOORS).map(|_| Floor::new((width * height) as usize)).collect(),
        }
    }

    pub fn bake(
        &mut self,
        r: &mut WorldRenderer,
        provider: &std::cell::RefCell<LandscapeSectorProvider>,
        landscape: &LandscapeSource,
        scenery: &[scenery_locs::Loc],
        textures: &[IntImage],
        log: &mut dyn FnMut(&str),
    ) {
        provider.borrow_mut().set_stripping(false);
        let mut loads = 0;
        for plane in 0..FLOORS as i32 {
            for a in sector_from(self.x0, 49)..=sector_to(self.x0 + (self.width - 1) / RES, 49) {
                for b in sector_from(self.z0, 38)..=sector_to(self.z0 + (self.height - 1) / RES, 38) {
                    if plane != 0 && !has_sectors(landscape, plane, a, b) {
                        continue;
                    }
                    r.load_region(a * 48 + 23, b * 48 + 23, plane);
                    self.cell(r, plane, (a - 49) * 48, (b - 38) * 48, scenery, textures);
                    loads += 1;
                }
            }
        }
        log(&format!("occluders: {} by {} texels on {} floors from {} loads", self.width, self.height, FLOORS, loads));
    }

    fn cell(
        &mut self,
        r: &mut WorldRenderer,
        plane: i32,
        load_x: i32,
        load_z: i32,
        scenery: &[scenery_locs::Loc],
        textures: &[IntImage],
    ) {
        let (width, height, x0, z0) = (self.width, self.height, self.x0, self.z0);
        let win_x0 = load_x + WIN_MIN;
        let win_z0 = load_z + WIN_MIN;
        // The ground under each texel whose centre lies in the window.
        for j in 0..height {
            let tz = f64::from(z0) + f64::from(j) / f64::from(RES);
            if tz + 0.5 < f64::from(win_z0) || tz + 0.5 >= f64::from(win_z0 + (WIN_MAX - WIN_MIN)) {
                continue;
            }
            for i in 0..width {
                let tx = f64::from(x0) + f64::from(i) / f64::from(RES);
                if tx + 0.5 < f64::from(win_x0) || tx + 0.5 >= f64::from(win_x0 + (WIN_MAX - WIN_MIN)) {
                    continue;
                }
                let ex = round((tx + 0.5 - f64::from(load_x)) * f64::from(TILE)) as i32;
                let ez = round((tz + 0.5 - f64::from(load_z)) * f64::from(TILE)) as i32;
                self.floors[plane as usize].ground[(j * width + i) as usize] = r.elevation(ex, ez) as f32;
            }
        }
        // The floor's walls, every boundary among them; not its roofs, which the view leaves off unless asked.
        let mut walls = MeshExporter::new();
        walls.set_window(WIN_MIN * TILE, WIN_MIN * TILE, WIN_MAX * TILE, WIN_MAX * TILE);
        region_exporter::export_walls(r.world(), &mut walls, plane);
        self.triangles(plane, &walls, load_x + WIN_MIN, load_z + WIN_MIN, textures);
        for loc in scenery {
            let y = loc.pos.y;
            if y / 944 != plane {
                continue;
            }
            let lx = loc.pos.x - load_x;
            let lz = (y % 944) - load_z;
            if !(WIN_MIN..WIN_MAX).contains(&lx) || !(WIN_MIN..WIN_MAX).contains(&lz) {
                continue;
            }
            let Some(m) = r.place_object_client(loc.id, lx, lz, loc.direction) else {
                continue;
            };
            let mut placed = MeshExporter::new();
            region_exporter::export_placed(&m.borrow(), &mut placed);
            r.remove_model(&m);
            self.triangles(plane, &placed, load_x, load_z, textures);
        }
    }

    fn triangles(&mut self, plane: i32, ex: &MeshExporter, ox: i32, oz: i32, textures: &[IntImage]) {
        let mut u = [0f64; 3];
        let mut v = [0f64; 3];
        let mut h = [0f64; 3];
        let mut tu = [0f64; 3];
        let mut tv = [0f64; 3];
        for g in ex.groups() {
            let tex = if g.texture >= 0 { textures.get(g.texture as usize) } else { None };
            let ps = &g.positions;
            let mut t = 0;
            while t + 2 < ps.len() {
                for k in 0..3 {
                    let p = ps[t + k];
                    // Texel units, a texel's centre on whole numbers; the engine's y grows downward. The tile offset
                    // is summed in float, as the Java's `ox + p[0] / TILE` is.
                    u[k] = (f64::from(ox as f32 + p[0] / TILE as f32) - 0.5 - f64::from(self.x0)) * f64::from(RES);
                    v[k] = (f64::from(oz as f32 + p[2] / TILE as f32) - 0.5 - f64::from(self.z0)) * f64::from(RES);
                    h[k] = f64::from(-p[1]);
                    if tex.is_some() {
                        tu[k] = f64::from(g.uvs[t + k][0]);
                        tv[k] = f64::from(g.uvs[t + k][1]);
                    }
                }
                self.triangle(plane, &u, &v, &h, tex, &tu, &tv);
                t += 3;
            }
        }
    }

    fn triangle(
        &mut self,
        plane: i32,
        u: &[f64; 3],
        v: &[f64; 3],
        h: &[f64; 3],
        tex: Option<&IntImage>,
        tu: &[f64; 3],
        tv: &[f64; 3],
    ) {
        for k in 0..3 {
            let n = (k + 1) % 3;
            let steps = (hypot(u[n] - u[k], v[n] - v[k]) * f64::from(EDGE_STEPS)).ceil() as i32 + 1;
            for s in 0..=steps {
                let w = f64::from(s) / f64::from(steps);
                if tex.is_none_or(|t| opaque(t, tu[k] + (tu[n] - tu[k]) * w, tv[k] + (tv[n] - tv[k]) * w)) {
                    self.raise(plane, u[k] + (u[n] - u[k]) * w, v[k] + (v[n] - v[k]) * w, h[k] + (h[n] - h[k]) * w);
                }
            }
        }
        let den = (v[1] - v[2]) * (u[0] - u[2]) + (u[2] - u[1]) * (v[0] - v[2]);
        if den.abs() < 1e-9 {
            return;
        }
        let sub = if tex.is_none() { SUB } else { SUB_SEE_THROUGH };
        let i0 = u[0].min(u[1].min(u[2])).floor() as i32;
        let i1 = u[0].max(u[1].max(u[2])).ceil() as i32;
        let j0 = v[0].min(v[1].min(v[2])).floor() as i32;
        let j1 = v[0].max(v[1].max(v[2])).ceil() as i32;
        for j in j0..=j1 {
            for i in i0..=i1 {
                for sj in 0..sub {
                    for si in 0..sub {
                        let pu = f64::from(i) - 0.5 + (f64::from(si) + 0.5) / f64::from(sub);
                        let pv = f64::from(j) - 0.5 + (f64::from(sj) + 0.5) / f64::from(sub);
                        let b0 = ((v[1] - v[2]) * (pu - u[2]) + (u[2] - u[1]) * (pv - v[2])) / den;
                        let b1 = ((v[2] - v[0]) * (pu - u[2]) + (u[0] - u[2]) * (pv - v[2])) / den;
                        let b2 = 1.0 - b0 - b1;
                        if b0 < 0.0 || b1 < 0.0 || b2 < 0.0 {
                            continue;
                        }
                        if let Some(t) = tex
                            && !opaque(t, b0 * tu[0] + b1 * tu[1] + b2 * tu[2], b0 * tv[0] + b1 * tv[1] + b2 * tv[2])
                        {
                            continue;
                        }
                        self.raise(plane, pu, pv, b0 * h[0] + b1 * h[1] + b2 * h[2]);
                    }
                }
            }
        }
    }

    fn raise(&mut self, plane: i32, u: f64, v: f64, h: f64) {
        let i = round(u) as i32;
        let j = round(v) as i32;
        if i < 0 || j < 0 || i >= self.width || j >= self.height {
            return;
        }
        let at = (j * self.width + i) as usize;
        let f = &mut self.floors[plane as usize];
        f.low[at] = java_min(f.low[at], h as f32);
        f.high[at] = java_max(f.high[at], h as f32);
    }

    /// `texel`: the ground, the lowest and the highest standing height of one texel; zeros outside the field.
    pub fn texel(&self, floor: i32, i: i32, j: i32) -> [i32; 3] {
        if i < 0 || j < 0 || i >= self.width || j >= self.height {
            return [0; 3];
        }
        let f = &self.floors[floor as usize];
        let at = (j * self.width + i) as usize;
        let g = f.ground[at];
        let stands = f.high[at] >= f.low[at];
        [
            quantize(g),
            quantize(if stands { java_max(g, f.low[at]) } else { g }),
            quantize(if stands { java_max(g, f.high[at]) } else { g }),
        ]
    }

    pub fn at_tile(&self, floor: i32, x: i32, z: i32) -> [i32; 3] {
        self.texel(floor, (x - self.x0) * RES, (z - self.z0) * RES)
    }

    pub fn highest_on_tile(&self, floor: i32, x: i32, z: i32) -> i32 {
        let mut best = 0;
        for j in (z - self.z0) * RES - RES / 2..=(z - self.z0) * RES + RES / 2 {
            for i in (x - self.x0) * RES - RES / 2..=(x - self.x0) * RES + RES / 2 {
                best = best.max(self.texel(floor, i, j)[2]);
            }
        }
        best
    }

    pub fn write(&self, out_dir: &Path) -> io::Result<()> {
        let dir = out_dir.join("occluders");
        std::fs::create_dir_all(&dir)?;
        let texels = self.width * self.height;
        for f in 0..FLOORS as i32 {
            let mut buf = Vec::with_capacity((texels * 2 * 3) as usize);
            for plane in 0..3 {
                for at in 0..texels {
                    buf.extend_from_slice(
                        &(self.texel(f, at % self.width, at / self.width)[plane] as i16).to_le_bytes(),
                    );
                }
            }
            std::fs::write(dir.join(format!("f{f}.bin")), mesh_bundles::gzip(&buf))?;
        }
        bake_json::write(
            &out_dir.join("occluders.json"),
            &Value::object(vec![
                ("res", int(RES)),
                ("x0", Value::Double(f64::from(self.x0))),
                ("z0", Value::Double(f64::from(self.z0))),
                ("width", int(self.width)),
                ("height", int(self.height)),
                ("floors", bake_json::ints(&[0, 1, 2, 3])),
            ]),
        )
    }
}

fn sector_from(from: i32, base: i32) -> i32 {
    (from - WIN_MAX + 1).div_euclid(48) + base
}

fn sector_to(to: i32, base: i32) -> i32 {
    (to - WIN_MIN).div_euclid(48) + base
}

pub(crate) fn has_sectors(landscape: &LandscapeSource, plane: i32, a: i32, b: i32) -> bool {
    for dx in -1..=0 {
        for dy in -1..=0 {
            if landscape.exists(plane, a + dx, b + dy).expect("a readable landscape") {
                return true;
            }
        }
    }
    false
}

fn opaque(tex: &IntImage, u: f64, v: f64) -> bool {
    let (w, h) = (tex.width as i32, tex.height as i32);
    let x = ((u - u.floor()) * f64::from(w)).floor() as i32;
    let y = ((v - v.floor()) * f64::from(h)).floor() as i32;
    (tex.get_rgb(x.min(w - 1) as usize, y.min(h - 1) as usize) >> 24) >= 128
}

fn quantize(h: f32) -> i32 {
    0.max(0xffff.min(round_float(h)))
}

/// `Math.min(float, float)`: NaN if either is, and -0.0 below 0.0.
fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { a } else { b };
    }
    if a <= b { a } else { b }
}

/// `Math.max(float, float)`: NaN if either is, and 0.0 above -0.0.
fn java_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_positive() { a } else { b };
    }
    if a >= b { a } else { b }
}
