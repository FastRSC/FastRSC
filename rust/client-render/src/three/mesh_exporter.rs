//! `orsc.graphics.three.MeshExporter`: a model's faces as flat triangle buffers for the browser's viewer, grouped by
//! texture (-1 for none), coloured and shaded as the scene rasterises them: a flat fill `-1 - fill` is 5-5-5 RGB, a
//! fill of 0 or more a texture, 12345678 an invisible side; a vertex's shade is the model's ambience less (front) or
//! plus (back) its diffuse intensity, plus its other light, relit from the transformed geometry for a placed model.
//! Coordinates stay in world units (128 a tile), y down as the scene has it.

use std::f64::consts::PI;

use fastrsc_java::map::HashMap;
use fastrsc_java::number::round;

use crate::three::rs_model::RsModel;

/// One draw group: a texture (or -1) and its triangles' vertices, three to a triangle.
#[derive(Clone, Debug)]
pub struct Group {
    pub texture: i32,
    /// x, y, z a vertex.
    pub positions: Vec<[f32; 3]>,
    /// r, g, b (0 to 1) a vertex, its shade's ramp applied.
    pub colors: Vec<[f32; 3]>,
    /// u, v a vertex of a textured group.
    pub uvs: Vec<[f32; 2]>,
    /// The scene's shade (0 to 255) a vertex.
    pub shades: Vec<i32>,
    /// The base r, g, b (0 to 1) a vertex: white for a texture.
    pub bases: Vec<[f32; 3]>,
}

impl Group {
    fn new(texture: i32) -> Group {
        Group {
            texture,
            positions: Vec::new(),
            colors: Vec::new(),
            uvs: Vec::new(),
            shades: Vec::new(),
            bases: Vec::new(),
        }
    }
}

/// The landscape's fill for a hole, drawn as nothing: rgb(0, 0, 8), which no ramp makes otherwise.
const VOID_FILL: i32 = -2;
/// The anchor filter's reach across and up: 24 and 48 tiles.
const ANCHOR_RADIUS_H: f64 = 3072.0;
const ANCHOR_RADIUS_V: f64 = 6144.0;
/// The scene's four texture palettes' brightness (Shader's banks), by the shade's bits 4 and 5.
const TEXTURE_BANK: [f64; 4] = [1.0, 0.875, 0.75, 0.625];

pub struct MeshExporter {
    groups: HashMap<i32, Group>,
    windowed: bool,
    win_min_x: f64,
    win_min_z: f64,
    win_max_x: f64,
    win_max_z: f64,
    win_min_x_clip: f64,
    win_min_z_clip: f64,
    anchor_filtered: bool,
    anchor_x: f64,
    anchor_y: f64,
    anchor_z: f64,
    drop_void_fills: bool,
    origin_y: f64,
}

impl Default for MeshExporter {
    fn default() -> Self {
        MeshExporter::new()
    }
}

impl MeshExporter {
    pub fn new() -> MeshExporter {
        MeshExporter {
            groups: HashMap::new(),
            windowed: false,
            win_min_x: 0.0,
            win_min_z: 0.0,
            win_max_x: 0.0,
            win_max_z: 0.0,
            win_min_x_clip: 0.0,
            win_min_z_clip: 0.0,
            anchor_filtered: false,
            anchor_x: 0.0,
            anchor_y: 0.0,
            anchor_z: 0.0,
            drop_void_fills: false,
            origin_y: 0.0,
        }
    }

    /// `setWindow`: faces whose centroid lies outside `[min_x, max_x) x [min_z, max_z)` left out, the rest rebased to
    /// its corner.
    pub fn set_window(&mut self, min_x: i32, min_z: i32, max_x: i32, max_z: i32) {
        self.windowed = true;
        self.win_min_x = f64::from(min_x);
        self.win_min_z = f64::from(min_z);
        self.win_max_x = f64::from(max_x);
        self.win_max_z = f64::from(max_z);
        self.win_min_x_clip = f64::from(min_x);
        self.win_min_z_clip = f64::from(min_z);
    }

    /// `setAnchorFilter`: faces whose centroid lies far from `x, y, z` left out.
    pub fn set_anchor_filter(&mut self, x: i32, y: i32, z: i32) {
        self.anchor_filtered = true;
        self.anchor_x = f64::from(x);
        self.anchor_y = f64::from(y);
        self.anchor_z = f64::from(z);
    }

    /// `setDropVoidFills`: a side of the landscape's hole fill left out.
    pub fn set_drop_void_fills(&mut self, drop: bool) {
        self.drop_void_fills = drop;
    }

    /// `setOrigin`: rebased to `min_x, min_z`, nothing clipped.
    pub fn set_origin(&mut self, min_x: i32, min_z: i32) {
        self.windowed = true;
        self.win_min_x = f64::from(min_x);
        self.win_min_z = f64::from(min_z);
        self.win_max_x = f64::INFINITY;
        self.win_max_z = f64::INFINITY;
        self.win_min_x_clip = f64::NEG_INFINITY;
        self.win_min_z_clip = f64::NEG_INFINITY;
    }

    /// `setOrigin3`: rebased in all three axes.
    pub fn set_origin3(&mut self, x: i32, y: i32, z: i32) {
        self.set_origin(x, z);
        self.origin_y = f64::from(y);
    }

    /// `groups`: in the order a `HashMap<Integer, Group>` gives them.
    pub fn groups(&self) -> impl Iterator<Item = &Group> {
        self.groups.values()
    }

    /// `export` (MeshExporter.java:178): every visible face side of `m`, the model's own turn about y (256ths), scale
    /// (256ths) and translation applied in the scene's order.
    pub fn export(&mut self, m: &RsModel) {
        let n = m.vert_head as usize;
        let mut xs = vec![0f64; n];
        let mut ys = vec![0f64; n];
        let mut zs = vec![0f64; n];
        let yaw = f64::from(m.rot256_y_for_export()) * 2.0 * PI / 256.0;
        let cos = yaw.cos();
        let sin = yaw.sin();
        let scale = m.scale256_for_export();
        let trans = m.translate_for_export();
        let identity = m.rot256_y_for_export() == 0
            && scale[0] == 256
            && scale[1] == 256
            && scale[2] == 256
            && trans[0] == 0
            && trans[1] == 0
            && trans[2] == 0;
        let vert_y = m.vert_y_for_export();
        for i in 0..n {
            let mut x = f64::from(m.vert_x[i]);
            let mut y = f64::from(vert_y[i]);
            let mut z = f64::from(m.vert_z[i]);
            if !identity {
                let rx = x * cos + z * sin;
                let rz = z * cos - x * sin;
                x = rx * f64::from(scale[0]) / 256.0;
                y = y * f64::from(scale[1]) / 256.0;
                z = rz * f64::from(scale[2]) / 256.0;
                x += f64::from(trans[0]);
                y += f64::from(trans[1]);
                z += f64::from(trans[2]);
            }
            xs[i] = x;
            ys[i] = y;
            zs[i] = z;
        }
        // The scene relights a transformed model from its transformed vertices; a chunk model keeps its own light.
        let mut relit = None;
        if !identity {
            let tix: Vec<i32> = xs.iter().map(|&v| round(v) as i32).collect();
            let tiy: Vec<i32> = ys.iter().map(|&v| round(v) as i32).collect();
            let tiz: Vec<i32> = zs.iter().map(|&v| round(v) as i32).collect();
            relit = m.relit_intensities_for_export(&tix, &tiy, &tiz);
        }
        for f in 0..m.face_head as usize {
            let vs = &m.face_indices[f];
            if vs.len() < 3 {
                continue;
            }
            self.emit_side(m, relit.as_ref(), vs, &xs, &ys, &zs, m.face_texture_front[f], f, false);
            self.emit_side(m, relit.as_ref(), vs, &xs, &ys, &zs, m.face_texture_back[f], f, true);
        }
    }

    fn emit_side(
        &mut self,
        m: &RsModel,
        relit: Option<&(Vec<i32>, Vec<i32>)>,
        vs: &[i32],
        xs: &[f64],
        ys: &[f64],
        zs: &[f64],
        fill: i32,
        face: usize,
        reversed: bool,
    ) {
        if fill == 12345678 {
            return;
        }
        if self.drop_void_fills && fill == VOID_FILL {
            return;
        }
        if self.windowed || self.anchor_filtered {
            let (mut cx, mut cy, mut cz) = (0f64, 0f64, 0f64);
            for &vi in vs {
                cx += xs[vi as usize];
                cy += ys[vi as usize];
                cz += zs[vi as usize];
            }
            let len = vs.len() as f64;
            cx /= len;
            cy /= len;
            cz /= len;
            if self.windowed
                && (cx < self.win_min_x_clip
                    || cx >= self.win_max_x
                    || cz < self.win_min_z_clip
                    || cz >= self.win_max_z)
            {
                return;
            }
            if self.anchor_filtered
                && ((cx - self.anchor_x).abs() > ANCHOR_RADIUS_H
                    || (cz - self.anchor_z).abs() > ANCHOR_RADIUS_H
                    || (cy - self.anchor_y).abs() > ANCHOR_RADIUS_V)
            {
                return;
            }
        }
        let textured = fill >= 0;
        let k = vs.len();
        let mut col = vec![[0f32; 3]; k];
        let mut base = vec![[0f32; 3]; k];
        let mut shade_arr = vec![0i32; k];
        for j in 0..k {
            let shade = 255.min(0.max(shade(m, relit, face, vs[j] as usize, reversed)));
            shade_arr[j] = shade;
            if textured {
                let f2 = TEXTURE_BANK[((shade >> 4) & 3) as usize] / f64::from(1 << (shade >> 6));
                col[j] = [f2 as f32, f2 as f32, f2 as f32];
                base[j] = [1.0, 1.0, 1.0];
            } else {
                let ramp = f64::from(255 - shade);
                let f2 = ramp * ramp / 65536.0;
                let v = -1 - fill;
                base[j] = [
                    (((v >> 10) & 31) * 8) as f32 / 255f32,
                    (((v >> 5) & 31) * 8) as f32 / 255f32,
                    ((v & 31) * 8) as f32 / 255f32,
                ];
                col[j] = [
                    (f64::from(base[j][0]) * f2) as f32,
                    (f64::from(base[j][1]) * f2) as f32,
                    (f64::from(base[j][2]) * f2) as f32,
                ];
            }
        }
        let uv = if textured { Some(face_uvs(vs, xs, ys, zs)) } else { None };
        // Each fan triangle winds as its face does: the viewer culls by winding, as the scene picks a face's side
        // once from its first three vertices.
        let face_n = tri_normal(vs, xs, ys, zs, 0, 1, 2);
        let (win_min_x, win_min_z, origin_y, windowed) = (self.win_min_x, self.win_min_z, self.origin_y, self.windowed);
        let g = self.groups.compute_if_absent(if textured { fill } else { -1 }, |&t| Group::new(t));
        for j in 1..k - 1 {
            let flip = dot(&face_n, &tri_normal(vs, xs, ys, zs, 0, j, j + 1)) < 0.0;
            let tri = if reversed != flip { [0, j + 1, j] } else { [0, j, j + 1] };
            for t in tri {
                let vi = vs[t] as usize;
                g.positions.push([
                    (xs[vi] - if windowed { win_min_x } else { 0.0 }) as f32,
                    (ys[vi] - origin_y) as f32,
                    (zs[vi] - if windowed { win_min_z } else { 0.0 }) as f32,
                ]);
                g.colors.push(col[t]);
                g.shades.push(shade_arr[t]);
                g.bases.push(base[t]);
                if let Some(uv) = &uv {
                    g.uvs.push(uv[t]);
                }
            }
        }
    }
}

/// `shade` (MeshExporter.java:357): the vertex's shade as the scene sets a polygon up.
fn shade(m: &RsModel, relit: Option<&(Vec<i32>, Vec<i32>)>, face: usize, vertex: usize, back_side: bool) -> i32 {
    let base = m.diffuse_param1_for_export();
    if m.face_diffuse_light[face] == 12345678 {
        let intensity = match relit {
            Some(r) => r.1[vertex],
            None => m.vert_diffuse_light[vertex],
        };
        return base + if back_side { intensity } else { -intensity } + i32::from(m.vert_light_other[vertex]);
    }
    let intensity = match relit {
        Some(r) => r.0[face],
        None => m.face_diffuse_light[face],
    };
    base + if back_side { intensity } else { -intensity }
}

/// `faceUvs` (MeshExporter.java:395): the scene's texture plane, affine over the basis (v1 - v0, vLast - v0) at v0.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn face_uvs(vs: &[i32], xs: &[f64], ys: &[f64], zs: &[f64]) -> Vec<[f32; 2]> {
    let k = vs.len();
    if k == 4 {
        return vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    }
    if k == 3 {
        return vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
    }
    let p0 = p(xs, ys, zs, vs[0]);
    let a = sub(&p(xs, ys, zs, vs[1]), &p0);
    let b = sub(&p(xs, ys, zs, vs[k - 1]), &p0);
    let aa = dot(&a, &a);
    let ab = dot(&a, &b);
    let bb = dot(&b, &b);
    let det = aa * bb - ab * ab;
    if !(det > 1e-9) {
        return vec![[0.0, 0.0]; k];
    }
    let mut uv = Vec::with_capacity(k);
    for &v in vs {
        let e = sub(&p(xs, ys, zs, v), &p0);
        let ea = dot(&e, &a);
        let eb = dot(&e, &b);
        uv.push([((ea * bb - eb * ab) / det) as f32, ((eb * aa - ea * ab) / det) as f32]);
    }
    uv
}

/// `triNormal`: the normal of the triangle on face-vertex slots `a, b, c`, not normalised.
fn tri_normal(vs: &[i32], xs: &[f64], ys: &[f64], zs: &[f64], a: usize, b: usize, c: usize) -> [f64; 3] {
    let p0 = p(xs, ys, zs, vs[a]);
    cross(&sub(&p(xs, ys, zs, vs[b]), &p0), &sub(&p(xs, ys, zs, vs[c]), &p0))
}

fn cross(a: &[f64; 3], b: &[f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn p(xs: &[f64], ys: &[f64], zs: &[f64], i: i32) -> [f64; 3] {
    [xs[i as usize], ys[i as usize], zs[i as usize]]
}

fn sub(a: &[f64; 3], b: &[f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
