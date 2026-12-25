//! `orsc.graphics.three.RSModel`: a model of vertices and faces, its transform (rotation, scale, translation) applied
//! lazily, its faces lit by a diffuse light, and its vertices projected by the scene.
//!
//! The client's arguments that only guard never-taken code (`resetTransformCache(7972)`, `rotate256(-53, …)`,
//! `computeNormals(14)`, `copyFaceTo(…, 5916)`, `scale(…, -27483, …)`) are left out with their guards; where a guard
//! can be taken, it is kept. Arithmetic is Java's: the crate builds without overflow checks, so it wraps as Java's
//! does (the workspace's `Cargo.toml`).

use crate::fast_math::{TRIG_TABLE_256, TRIG_TABLE_1024};

/// `RSModel.m_Vb`: a face's diffuse light that says "lit per vertex", and a texture that says "none".
pub const M_VB: i32 = 12345678;

/// `RSModel.INDEX_FROM`: the vertex count from which `insert_vertex` finds an equal vertex by the index.
const INDEX_FROM: usize = 32;

#[derive(Clone, Debug)]
pub struct RsModel {
    pub(crate) face_diffuse_light: Vec<i32>,
    pub(crate) face_head: i32,
    pub(crate) face_index_count: Vec<i32>,
    pub(crate) face_indices: Vec<Vec<i32>>,
    pub m_cb: bool,
    pub face_pick_index: Vec<i32>,
    pub(crate) diffuse_param1: i32,
    pub(crate) scene_poly_normal_shift: Vec<i32>,
    pub(crate) scene_poly_normal_magnitude: Vec<i32>,
    pub(crate) face_texture_back: Vec<i32>,
    pub(crate) face_texture_front: Vec<i32>,
    pub(crate) m_db: bool,
    pub(crate) m_dc: bool,
    pub(crate) m_hc: i32,
    pub(crate) m_kb_u: bool,
    pub(crate) m_yb_u: i32,
    pub(crate) m_zb: Vec<i8>,
    pub(crate) vert_diffuse_light: Vec<i32>,
    pub(crate) vertex_param2: Vec<i32>,
    pub(crate) vertex_param6: Vec<i32>,
    pub(crate) vert_light_other: Vec<i8>,
    pub(crate) vert_head: i32,
    pub(crate) vert_x: Vec<i32>,
    pub(crate) vert_x_rot: Vec<i32>,
    pub(crate) vert_y_rot: Vec<i32>,
    pub(crate) vert_z: Vec<i32>,
    pub(crate) vert_z_rot: Vec<i32>,
    applied_transform: i32,
    diffuse_dir_x: i32,
    diffuse_dir_y: i32,
    diffuse_dir_z: i32,
    diffuse_mag: i32,
    diffuse_param2: i32,
    dont_compute_diffuse: bool,
    face_count: i32,
    face_max_x: Vec<i32>,
    face_max_y: Vec<i32>,
    face_max_z: Vec<i32>,
    face_min_x: Vec<i32>,
    face_min_y: Vec<i32>,
    face_min_z: Vec<i32>,
    face_norm_x: Vec<i32>,
    face_norm_y: Vec<i32>,
    face_norm_z: Vec<i32>,
    face_param1: Vec<Vec<i32>>,
    m_b: bool,
    m_c: bool,
    /// `m_v`: the transformed vertices are the vertices themselves (Java's `vertXTransform = vertX`).
    m_v: bool,
    max_face_dimension: i32,
    pub(crate) max_x: i32,
    pub(crate) max_y: i32,
    pub(crate) max_z: i32,
    pub(crate) min_x: i32,
    pub(crate) min_y: i32,
    pub(crate) min_z: i32,
    rot256_x: i32,
    rot256_y: i32,
    rot256_z: i32,
    rot_m_x_to_y: i32,
    rot_m_x_to_z: i32,
    rot_m_y_to_x: i32,
    rot_m_y_to_z: i32,
    rot_m_z_to_x: i32,
    rot_m_z_to_y: i32,
    scale_x: i32,
    scale_y: i32,
    scale_z: i32,
    translate_x: i32,
    translate_y: i32,
    translate_z: i32,
    vertex_count2: i32,
    vert_x_transform: Vec<i32>,
    vert_y: Vec<i32>,
    vert_y_transform: Vec<i32>,
    vert_z_transform: Vec<i32>,
    vertex_index: Option<Vec<i32>>,
    vertex_index_size: i32,
}

impl RsModel {
    fn blank() -> RsModel {
        RsModel {
            face_diffuse_light: Vec::new(),
            face_head: 0,
            face_index_count: Vec::new(),
            face_indices: Vec::new(),
            m_cb: false,
            face_pick_index: Vec::new(),
            diffuse_param1: 32,
            scene_poly_normal_shift: Vec::new(),
            scene_poly_normal_magnitude: Vec::new(),
            face_texture_back: Vec::new(),
            face_texture_front: Vec::new(),
            m_db: false,
            m_dc: true,
            m_hc: 0,
            m_kb_u: false,
            m_yb_u: 1,
            m_zb: Vec::new(),
            vert_diffuse_light: Vec::new(),
            vertex_param2: Vec::new(),
            vertex_param6: Vec::new(),
            vert_light_other: Vec::new(),
            vert_head: 0,
            vert_x: Vec::new(),
            vert_x_rot: Vec::new(),
            vert_y_rot: Vec::new(),
            vert_z: Vec::new(),
            vert_z_rot: Vec::new(),
            applied_transform: 0,
            diffuse_dir_x: 180,
            diffuse_dir_y: 155,
            diffuse_dir_z: 95,
            diffuse_mag: 256,
            diffuse_param2: 512,
            dont_compute_diffuse: false,
            face_count: 0,
            face_max_x: Vec::new(),
            face_max_y: Vec::new(),
            face_max_z: Vec::new(),
            face_min_x: Vec::new(),
            face_min_y: Vec::new(),
            face_min_z: Vec::new(),
            face_norm_x: Vec::new(),
            face_norm_y: Vec::new(),
            face_norm_z: Vec::new(),
            face_param1: Vec::new(),
            m_b: false,
            m_c: false,
            m_v: false,
            max_face_dimension: 12345678,
            max_x: 0,
            max_y: 0,
            max_z: 0,
            min_x: 0,
            min_y: 0,
            min_z: 0,
            rot256_x: 0,
            rot256_y: 0,
            rot256_z: 0,
            rot_m_x_to_y: 0,
            rot_m_x_to_z: 0,
            rot_m_y_to_x: 0,
            rot_m_y_to_z: 0,
            rot_m_z_to_x: 0,
            rot_m_z_to_y: 0,
            scale_x: 0,
            scale_y: 0,
            scale_z: 0,
            translate_x: 0,
            translate_y: 0,
            translate_z: 0,
            vertex_count2: 0,
            vert_x_transform: Vec::new(),
            vert_y: Vec::new(),
            vert_y_transform: Vec::new(),
            vert_z_transform: Vec::new(),
            vertex_index: None,
            vertex_index_size: 0,
        }
    }

    /// `RSModel(byte[] data, int offset, boolean)`: a model of the `.ob3` format at `offset`.
    pub fn from_ob3(data: &[u8], mut offset: usize) -> RsModel {
        let mut m = RsModel::blank();
        let vertex_count = get16(offset, data);
        offset += 2;
        let face_count = get16(offset, data);
        offset += 2;
        m.set_face_vertex_count(face_count, vertex_count);
        m.face_param1 = vec![vec![0]; face_count as usize];
        for j in 0..vertex_count as usize {
            m.vert_x[j] = read_short(data, offset);
            offset += 2;
        }
        for j in 0..vertex_count as usize {
            m.vert_y[j] = read_short(data, offset);
            offset += 2;
        }
        for j in 0..vertex_count as usize {
            m.vert_z[j] = read_short(data, offset);
            offset += 2;
        }
        m.vert_head = vertex_count;
        m.unindex_vertices();
        for j in 0..face_count as usize {
            m.face_index_count[j] = i32::from(data[offset]);
            offset += 1;
        }
        for j in 0..face_count as usize {
            m.face_texture_front[j] = read_short(data, offset);
            if m.face_texture_front[j] == 32767 {
                m.face_texture_front[j] = M_VB;
            }
            offset += 2;
        }
        for j in 0..face_count as usize {
            m.face_texture_back[j] = read_short(data, offset);
            offset += 2;
            if m.face_texture_back[j] == 32767 {
                m.face_texture_back[j] = M_VB;
            }
        }
        for j in 0..face_count as usize {
            let i = data[offset];
            offset += 1;
            m.face_diffuse_light[j] = if i != 0 { M_VB } else { 0 };
        }
        for j in 0..face_count as usize {
            let n = m.face_index_count[j] as usize;
            let mut indices = vec![0; n];
            for v in &mut indices {
                if vertex_count < 256 {
                    *v = i32::from(data[offset]);
                    offset += 1;
                } else {
                    *v = get16(offset, data);
                    offset += 2;
                }
            }
            m.face_indices[j] = indices;
        }
        m.face_head = face_count;
        m.m_yb_u = 1;
        m
    }

    /// `RSModel(int vertexCount, int faceCount)`.
    pub fn new(vertex_count: i32, face_count: i32) -> RsModel {
        let mut m = RsModel::blank();
        m.set_face_vertex_count(face_count, vertex_count);
        m.face_param1 = (0..face_count).map(|f| vec![f]).collect();
        m
    }

    /// `RSModel(int vertexLimit, int faceLimit, boolean var3, boolean var4, boolean var5, boolean var6, boolean var7)`.
    pub(crate) fn with_flags(
        vertex_limit: i32,
        face_limit: i32,
        var3: bool,
        var4: bool,
        var5: bool,
        var6: bool,
        var7: bool,
    ) -> RsModel {
        let mut m = RsModel::blank();
        m.m_c = var4;
        m.m_b = var7;
        m.m_db = var6;
        m.m_v = var3;
        m.dont_compute_diffuse = var5;
        m.set_face_vertex_count(face_limit, vertex_limit);
        m
    }

    /// `RSModel(RSModel[] models, int modelCount)`.
    fn from_models(models: &mut [&mut RsModel]) -> RsModel {
        let mut m = RsModel::blank();
        m.add_models(models, true);
        m
    }

    fn add_models(&mut self, models: &mut [&mut RsModel], var3: bool) {
        let model_count = models.len();
        let mut face_count = 0;
        let mut vert_count = 0;
        for model in models.iter() {
            face_count += model.face_head;
            vert_count += model.vert_head;
        }
        self.set_face_vertex_count(face_count, vert_count);
        if var3 {
            self.face_param1 = vec![Vec::new(); face_count as usize];
        }
        for (i, model) in models.iter_mut().enumerate() {
            model.commit_transform();
            self.diffuse_mag = model.diffuse_mag;
            self.diffuse_dir_x = model.diffuse_dir_x;
            self.diffuse_dir_y = model.diffuse_dir_y;
            self.diffuse_param2 = model.diffuse_param2;
            self.diffuse_dir_z = model.diffuse_dir_z;
            self.diffuse_param1 = model.diffuse_param1;
            for f in 0..model.face_head as usize {
                let src = &model.face_indices[f];
                let mut new_indices = vec![0; model.face_index_count[f] as usize];
                for (v, ni) in new_indices.iter_mut().enumerate() {
                    let s = src[v] as usize;
                    *ni = self.insert_vertex(model.vert_x[s], model.vert_y[s], model.vert_z[s]);
                }
                let v = self.insert_face(
                    model.face_index_count[f],
                    new_indices,
                    model.face_texture_front[f],
                    model.face_texture_back[f],
                    false,
                ) as usize;
                self.face_diffuse_light[v] = model.face_diffuse_light[f];
                self.scene_poly_normal_shift[v] = model.scene_poly_normal_shift[f];
                self.scene_poly_normal_magnitude[v] = model.scene_poly_normal_magnitude[f];
                if var3 {
                    if model_count <= 1 {
                        self.face_param1[v] = model.face_param1[f].clone();
                    } else {
                        let mut p = Vec::with_capacity(model.face_param1[f].len() + 1);
                        p.push(i as i32);
                        p.extend_from_slice(&model.face_param1[f]);
                        self.face_param1[v] = p;
                    }
                }
            }
        }
        self.m_yb_u = 1;
        // An index built while copying the models: the copy takes no more vertices to need it.
        self.unindex_vertices();
    }

    pub fn add_rotation(&mut self, rot_x: i32, rot_y: i32, rot_z: i32) {
        self.rot256_x = (rot_x + self.rot256_x) & 255;
        self.rot256_y = (rot_y + self.rot256_y) & 255;
        self.rot256_z = 255 & (self.rot256_z + rot_z);
        self.compute_applied_transform();
        self.m_yb_u = 1;
    }

    /// The transformed vertices, which are the vertices themselves for a model made so (`m_v`).
    fn transformed(&mut self) -> (&mut Vec<i32>, &mut Vec<i32>, &mut Vec<i32>) {
        if self.m_v {
            (&mut self.vert_x, &mut self.vert_y, &mut self.vert_z)
        } else {
            (&mut self.vert_x_transform, &mut self.vert_y_transform, &mut self.vert_z_transform)
        }
    }

    pub(crate) fn tx(&self) -> &[i32] {
        if self.m_v { &self.vert_x } else { &self.vert_x_transform }
    }

    pub(crate) fn ty(&self) -> &[i32] {
        if self.m_v { &self.vert_y } else { &self.vert_y_transform }
    }

    pub(crate) fn tz(&self) -> &[i32] {
        if self.m_v { &self.vert_z } else { &self.vert_z_transform }
    }

    fn apply_rot_matrix(&mut self, x_to_z: i32, z_to_y: i32, y_to_x: i32, y_to_z: i32, z_to_x: i32, x_to_y: i32) {
        let n = self.vert_head as usize;
        let (xs, ys, zs) = self.transformed();
        for i in 0..n {
            if y_to_x != 0 {
                xs[i] += (ys[i] * y_to_x) >> 8;
            }
            if y_to_z != 0 {
                zs[i] += (y_to_z * ys[i]) >> 8;
            }
            if z_to_x != 0 {
                xs[i] += (z_to_x * zs[i]) >> 8;
            }
            if z_to_y != 0 {
                ys[i] += (z_to_y * zs[i]) >> 8;
            }
            if x_to_z != 0 {
                zs[i] += (x_to_z * xs[i]) >> 8;
            }
            if x_to_y != 0 {
                ys[i] += (xs[i] * x_to_y) >> 8;
            }
        }
    }

    fn calculate_bounding_boxes(&mut self, var1: i32) {
        self.min_x = 999999;
        self.min_z = 999999;
        self.max_z = -999999;
        self.min_y = var1;
        self.max_x = -999999;
        self.max_y = -999999;
        self.max_face_dimension = -999999;
        for face in 0..self.face_head as usize {
            let f_index = &self.face_indices[face];
            let f_index_count = self.face_index_count[face] as usize;
            let (xs, ys, zs) = (self.tx(), self.ty(), self.tz());
            let mut v_id = f_index[0] as usize;
            let mut min_z = zs[v_id];
            let mut max_z = min_z;
            let mut min_y = ys[v_id];
            let mut max_y = min_y;
            let mut min_x = xs[v_id];
            let mut max_x = min_x;
            for &vi in &f_index[..f_index_count] {
                v_id = vi as usize;
                if zs[v_id] >= min_z {
                    if zs[v_id] > max_z {
                        max_z = zs[v_id];
                    }
                } else {
                    min_z = zs[v_id];
                }
                if ys[v_id] < min_y {
                    min_y = ys[v_id];
                } else if ys[v_id] > max_y {
                    max_y = ys[v_id];
                }
                if min_x <= xs[v_id] {
                    if xs[v_id] > max_x {
                        max_x = xs[v_id];
                    }
                } else {
                    min_x = xs[v_id];
                }
            }
            if !self.m_c {
                self.face_min_x[face] = min_x;
                self.face_max_x[face] = max_x;
                self.face_min_y[face] = min_y;
                self.face_max_y[face] = max_y;
                self.face_min_z[face] = min_z;
                self.face_max_z[face] = max_z;
            }
            if max_x - min_x > self.max_face_dimension {
                self.max_face_dimension = max_x - min_x;
            }
            if max_y - min_y > self.max_face_dimension {
                self.max_face_dimension = max_y - min_y;
            }
            if self.max_x < max_x {
                self.max_x = max_x;
            }
            if max_z > self.max_z {
                self.max_z = max_z;
            }
            if max_z - min_z > self.max_face_dimension {
                self.max_face_dimension = max_z - min_z;
            }
            if self.max_y < max_y {
                self.max_y = max_y;
            }
            if min_x < self.min_x {
                self.min_x = min_x;
            }
            if min_y < self.min_y {
                self.min_y = min_y;
            }
            if self.min_z > min_z {
                self.min_z = min_z;
            }
        }
    }

    /// Makes every face render from both sides, mirroring a present texture or colour onto a transparent opposite.
    pub fn make_double_sided(&mut self) {
        use crate::three::scene::TRANSPARENT;
        for i in 0..self.face_head as usize {
            if self.face_texture_back[i] == TRANSPARENT && self.face_texture_front[i] != TRANSPARENT {
                self.face_texture_back[i] = self.face_texture_front[i];
            } else if self.face_texture_front[i] == TRANSPARENT && self.face_texture_back[i] != TRANSPARENT {
                self.face_texture_front[i] = self.face_texture_back[i];
            }
        }
    }

    pub(crate) fn clear_rot_data_and_params26(&mut self, var1: i8) {
        if var1 < 49 {
            self.set_diffuse_light(40, 102, 104, 108, -20, -89);
        }
        let n = self.vert_head as usize;
        self.vertex_param2 = vec![0; n];
        self.vert_x_rot = vec![0; n];
        self.vert_y_rot = vec![0; n];
        self.vert_z_rot = vec![0; n];
        self.vertex_param6 = vec![0; n];
    }

    /// `RSModel.clone()`: a copy of the model as transformed, its transform committed.
    pub fn copy(&mut self) -> RsModel {
        let m_cb = self.m_cb;
        let m_hc = self.m_hc;
        let mut c = RsModel::from_models(&mut [self]);
        c.m_cb = m_cb;
        c.m_hc = m_hc;
        c
    }

    fn commit_transform(&mut self) {
        self.reset_transform_cache();
        if !self.m_v {
            let n = self.vert_head as usize;
            self.vert_x[..n].copy_from_slice(&self.vert_x_transform[..n]);
            self.vert_y[..n].copy_from_slice(&self.vert_y_transform[..n]);
            self.vert_z[..n].copy_from_slice(&self.vert_z_transform[..n]);
        }
        self.unindex_vertices();
        self.rot256_z = 0;
        self.rot256_x = 0;
        self.rot_m_x_to_z = 256;
        self.rot_m_z_to_y = 256;
        self.translate_y = 0;
        self.rot256_y = 0;
        self.rot_m_x_to_y = 256;
        self.rot_m_z_to_x = 256;
        self.scale_x = 256;
        self.applied_transform = 0;
        self.translate_x = 0;
        self.scale_y = 256;
        self.rot_m_y_to_x = 256;
        self.scale_z = 256;
        self.translate_z = 0;
        self.rot_m_y_to_z = 256;
    }

    fn compute_applied_transform(&mut self) {
        self.applied_transform = if self.rot_m_y_to_x == 256
            && self.rot_m_y_to_z == 256
            && self.rot_m_z_to_x == 256
            && self.rot_m_z_to_y == 256
            && self.rot_m_x_to_z == 256
            && self.rot_m_x_to_y == 256
        {
            if self.scale_x == 256 && self.scale_y == 256 && self.scale_z == 256 {
                if self.rot256_x == 0 && self.rot256_y == 0 && self.rot256_z == 0 {
                    if self.translate_x == 0 && self.translate_y == 0 && self.translate_z == 0 { 0 } else { 1 }
                } else {
                    2
                }
            } else {
                3
            }
        } else {
            4
        };
    }

    fn compute_diffuse(&mut self) {
        if self.dont_compute_diffuse {
            return;
        }
        let diffuse_divide = (self.diffuse_param2 * self.diffuse_mag) >> 8;
        for f in 0..self.face_head as usize {
            if self.face_diffuse_light[f] != M_VB {
                self.face_diffuse_light[f] = (self.face_norm_y[f] * self.diffuse_dir_y
                    + self.face_norm_x[f] * self.diffuse_dir_x
                    + self.diffuse_dir_z * self.face_norm_z[f])
                    / diffuse_divide;
            }
        }
        let n = self.vert_head as usize;
        let mut tmp_x = vec![0i32; n];
        let mut tmp_y = vec![0i32; n];
        let mut tmp_z = vec![0i32; n];
        let mut face_count = vec![0i32; n];
        for i in 0..self.face_head as usize {
            if self.face_diffuse_light[i] == M_VB {
                for fi in 0..self.face_index_count[i] as usize {
                    let v = self.face_indices[i][fi] as usize;
                    tmp_x[v] += self.face_norm_x[i];
                    tmp_y[v] += self.face_norm_y[i];
                    tmp_z[v] += self.face_norm_z[i];
                    face_count[v] += 1;
                }
            }
        }
        for i in 0..n {
            if face_count[i] > 0 {
                self.vert_diffuse_light[i] =
                    (tmp_z[i] * self.diffuse_dir_z + tmp_x[i] * self.diffuse_dir_x + tmp_y[i] * self.diffuse_dir_y)
                        / (diffuse_divide * face_count[i]);
            }
        }
    }

    fn compute_normals(&mut self) {
        if !self.dont_compute_diffuse || !self.m_c {
            for face in 0..self.face_head as usize {
                let (xn, yn, zn) = face_normal(&self.face_indices[face], self.tx(), self.ty(), self.tz());
                self.face_norm_x[face] = xn;
                self.face_norm_y[face] = yn;
                self.face_norm_z[face] = zn;
                self.scene_poly_normal_shift[face] = -1;
            }
            self.compute_diffuse();
        }
    }

    fn copy_face_to(&self, face_vert: &[i32], dest: &mut RsModel, face_vert_count: usize, src_face_id: usize) {
        let mut n_verts = vec![0; face_vert_count];
        for i in 0..face_vert_count {
            let s = face_vert[i] as usize;
            let v_id = dest.insert_vertex(self.vert_x[s], self.vert_y[s], self.vert_z[s]);
            n_verts[i] = v_id;
            dest.vert_diffuse_light[v_id as usize] = self.vert_diffuse_light[s];
            dest.vert_light_other[v_id as usize] = self.vert_light_other[s];
        }
        let i = dest.insert_face(
            face_vert_count as i32,
            n_verts,
            self.face_texture_front[src_face_id],
            self.face_texture_back[src_face_id],
            false,
        ) as usize;
        if !dest.m_db && !self.m_db {
            dest.face_pick_index[i] = self.face_pick_index[src_face_id];
        }
        dest.face_diffuse_light[i] = self.face_diffuse_light[src_face_id];
        dest.scene_poly_normal_shift[i] = self.scene_poly_normal_shift[src_face_id];
        dest.scene_poly_normal_magnitude[i] = self.scene_poly_normal_magnitude[src_face_id];
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn divide_model_by_grid(
        &mut self,
        x_dim: i32,
        z_grid_size: i32,
        out_models: i32,
        limit_vert_count: i32,
        x_grid_size: i32,
        var8: bool,
    ) -> Vec<RsModel> {
        self.commit_transform();
        let mut out_vert_count = vec![0i32; out_models as usize];
        let mut out_face_count = vec![0i32; out_models as usize];
        for i in 0..self.face_head as usize {
            let mut sum_x = 0;
            let mut sum_z = 0;
            let face_vert_count = self.face_index_count[i];
            for &v in &self.face_indices[i][..face_vert_count as usize] {
                sum_x += self.vert_x[v as usize];
                sum_z += self.vert_z[v as usize];
            }
            let id = sum_x / (face_vert_count * x_grid_size) + sum_z / (z_grid_size * face_vert_count) * x_dim;
            out_vert_count[id as usize] += face_vert_count;
            out_face_count[id as usize] += 1;
        }
        let mut output = Vec::with_capacity(out_models as usize);
        for i in 0..out_models as usize {
            if limit_vert_count < out_vert_count[i] {
                out_vert_count[i] = limit_vert_count;
            }
            let mut m = RsModel::with_flags(out_vert_count[i], out_face_count[i], true, true, true, var8, true);
            m.diffuse_param2 = self.diffuse_param2;
            m.diffuse_param1 = self.diffuse_param1;
            output.push(m);
        }
        for f in 0..self.face_head as usize {
            let mut sum_x = 0;
            let mut sum_z = 0;
            let n = self.face_index_count[f];
            let src = &self.face_indices[f];
            for &v in &src[..n as usize] {
                sum_x += self.vert_x[v as usize];
                sum_z += self.vert_z[v as usize];
            }
            let id = sum_x / (n * x_grid_size) + x_dim * (sum_z / (z_grid_size * n));
            self.copy_face_to(src, &mut output[id as usize], n as usize, f);
        }
        for m in &mut output {
            m.clear_rot_data_and_params26(71);
            m.unindex_vertices();
        }
        output
    }

    pub fn insert_face(
        &mut self,
        index_count: i32,
        indices: Vec<i32>,
        tex_front: i32,
        tex_back: i32,
        var5: bool,
    ) -> i32 {
        if var5 {
            self.add_rotation(23, 10, 30);
        }
        if self.face_count > self.face_head {
            let h = self.face_head as usize;
            self.face_index_count[h] = index_count;
            self.face_indices[h] = indices;
            self.face_texture_front[h] = tex_front;
            self.face_texture_back[h] = tex_back;
            self.m_yb_u = 1;
            self.face_head += 1;
            h as i32
        } else {
            -1
        }
    }

    fn vertex_hash(x: i32, y: i32, z: i32) -> i32 {
        let h = x
            .wrapping_mul(0x9E3779B1u32 as i32)
            .wrapping_add(y.wrapping_mul(0x85EBCA77u32 as i32))
            .wrapping_add(z.wrapping_mul(0xC2B2AE3Du32 as i32));
        h ^ ((h as u32) >> 15) as i32
    }

    /// The first vertex at `x, y, z`, or -1.
    fn indexed(&self, x: i32, y: i32, z: i32) -> i32 {
        let index = self.vertex_index.as_ref().expect("an index");
        let mask = index.len() - 1;
        let mut slot = (RsModel::vertex_hash(x, y, z) as usize) & mask;
        loop {
            let id = index[slot] - 1;
            if id < 0 {
                return -1;
            }
            let i = id as usize;
            if self.vert_x[i] == x && self.vert_y[i] == y && self.vert_z[i] == z {
                return id;
            }
            slot = (slot + 1) & mask;
        }
    }

    fn index(&mut self, id: i32) {
        self.vertex_index_size += 1;
        let len = self.vertex_index.as_ref().expect("an index").len();
        if self.vertex_index_size as usize * 2 > len {
            let old = self.vertex_index.replace(vec![0; len * 2]).expect("an index");
            for e in old {
                if e != 0 {
                    self.place(e - 1);
                }
            }
        }
        self.place(id);
    }

    fn place(&mut self, id: i32) {
        let i = id as usize;
        let h = RsModel::vertex_hash(self.vert_x[i], self.vert_y[i], self.vert_z[i]);
        let index = self.vertex_index.as_mut().expect("an index");
        let mask = index.len() - 1;
        let mut slot = (h as usize) & mask;
        while index[slot] != 0 {
            slot = (slot + 1) & mask;
        }
        index[slot] = id + 1;
    }

    fn index_vertices(&mut self) {
        let want = (INDEX_FROM.max(self.vert_head as usize) * 4) as u32;
        self.vertex_index = Some(vec![0; 1usize << (31 - want.leading_zeros())]);
        self.vertex_index_size = 0;
        for i in 0..self.vert_head {
            let iu = i as usize;
            if self.indexed(self.vert_x[iu], self.vert_y[iu], self.vert_z[iu]) < 0 {
                self.index(i);
            }
        }
    }

    fn unindex_vertices(&mut self) {
        self.vertex_index = None;
        self.vertex_index_size = 0;
    }

    /// Adds a vertex without looking for an equal one, as `Scene.drawSprite` needs.
    pub(crate) fn insert_vertex2(&mut self, x: i32, y: i32, z: i32) -> i32 {
        if self.vert_head >= self.vertex_count2 {
            return -1;
        }
        let h = self.vert_head as usize;
        self.vert_x[h] = x;
        self.vert_y[h] = y;
        self.vert_z[h] = z;
        if self.vertex_index.is_some() && self.indexed(x, y, z) < 0 {
            self.index(self.vert_head);
        }
        self.vert_head += 1;
        h as i32
    }

    pub fn insert_vertex(&mut self, x: i32, y: i32, z: i32) -> i32 {
        let found = if self.vertex_index.is_none() && (self.vert_head as usize) < INDEX_FROM {
            let mut f = -1;
            for i in 0..self.vert_head as usize {
                if x == self.vert_x[i] && y == self.vert_y[i] && z == self.vert_z[i] {
                    f = i as i32;
                    break;
                }
            }
            f
        } else {
            if self.vertex_index.is_none() {
                self.index_vertices();
            }
            self.indexed(x, y, z)
        };
        if found >= 0 {
            return found;
        }
        if self.vert_head < self.vertex_count2 {
            let h = self.vert_head as usize;
            self.vert_x[h] = x;
            self.vert_y[h] = y;
            self.vert_z[h] = z;
            if self.vertex_index.is_some() {
                self.index(self.vert_head);
            }
            self.vert_head += 1;
            h as i32
        } else {
            -1
        }
    }

    pub(crate) fn remove_faces_and_or_verts(&mut self, delete_verts: i32, delete_faces: i32) {
        self.face_head -= delete_faces;
        if self.face_head < 0 {
            self.face_head = 0;
        }
        self.vert_head -= delete_verts;
        if self.vert_head < 0 {
            self.vert_head = 0;
        }
        self.unindex_vertices();
    }

    pub(crate) fn reset_face_vert_head(&mut self) {
        self.face_head = 0;
        self.vert_head = 0;
        self.unindex_vertices();
    }

    fn reset_transform_cache(&mut self) {
        if self.m_v {
            // The transforms below move the vertices themselves.
            self.unindex_vertices();
        }
        if self.m_yb_u == 2 {
            self.m_yb_u = 0;
            self.copy_vertices_to_transform();
            self.max_x = 9999999;
            self.max_y = 9999999;
            self.min_y = -9999999;
            self.max_z = 9999999;
            self.min_z = -9999999;
            self.max_face_dimension = 9999999;
            self.min_x = -9999999;
        } else if self.m_yb_u == 1 {
            self.m_yb_u = 0;
            self.copy_vertices_to_transform();
            if self.applied_transform >= 2 {
                self.rotate256(self.rot256_x, self.rot256_z, self.rot256_y);
            }
            if self.applied_transform >= 3 {
                self.scale(self.scale_x, self.scale_z, self.scale_y);
            }
            if self.applied_transform >= 4 {
                self.apply_rot_matrix(
                    self.rot_m_x_to_z,
                    self.rot_m_z_to_y,
                    self.rot_m_y_to_x,
                    self.rot_m_y_to_z,
                    self.rot_m_z_to_x,
                    self.rot_m_x_to_y,
                );
            }
            if self.applied_transform >= 1 {
                self.translate(0, self.translate_y, self.translate_z, self.translate_x);
            }
            self.calculate_bounding_boxes(999999);
            self.compute_normals();
        }
    }

    fn copy_vertices_to_transform(&mut self) {
        if !self.m_v {
            let n = self.vert_head as usize;
            self.vert_x_transform[..n].copy_from_slice(&self.vert_x[..n]);
            self.vert_y_transform[..n].copy_from_slice(&self.vert_y[..n]);
            self.vert_z_transform[..n].copy_from_slice(&self.vert_z[..n]);
        }
    }

    /// `rotate1024`: the vertices rotated into the camera's space and projected, when the model is within `frustum`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn rotate1024(
        &mut self,
        y_offset: i32,
        v_param_src: i32,
        x_offset: i32,
        var4: i8,
        z_offset: i32,
        rot_y: i32,
        rot_z: i32,
        rot_x: i32,
        z_top: i32,
        ortho_scale: i32,
        frustum: &crate::three::scene::Frustum,
    ) {
        self.reset_transform_cache();
        if self.min_z <= frustum.min_x
            && self.max_z >= frustum.max_x
            && self.min_x <= frustum.min_y
            && self.max_x >= frustum.max_y
            && self.min_y <= frustum.near_z
            && self.max_y >= frustum.far_z
        {
            self.m_dc = true;
            let mut xy_xy = 0;
            if var4 > -105 {
                self.clear_rot_data_and_params26(-103);
            }
            let mut xy_yy = 0;
            let mut yz_zy = 0;
            let mut yz_zz = 0;
            let mut xz_xz = 0;
            if rot_z != 0 {
                xy_yy = TRIG_TABLE_1024[(1024 + rot_z) as usize];
                xy_xy = TRIG_TABLE_1024[rot_z as usize];
            }
            let mut xz_xx = 0;
            if rot_x != 0 {
                yz_zy = TRIG_TABLE_1024[rot_x as usize];
                yz_zz = TRIG_TABLE_1024[(rot_x + 1024) as usize];
            }
            if rot_y != 0 {
                xz_xz = TRIG_TABLE_1024[rot_y as usize];
                xz_xx = TRIG_TABLE_1024[(rot_y + 1024) as usize];
            }
            for v in 0..self.vert_head as usize {
                let mut x0 = self.tx()[v] - x_offset;
                let mut y0 = self.ty()[v] - y_offset;
                let mut z0 = self.tz()[v] - z_offset;
                if rot_z != 0 {
                    let tmp = (y0 * xy_xy + xy_yy * x0) >> 15;
                    y0 = (y0 * xy_yy - x0 * xy_xy) >> 15;
                    x0 = tmp;
                }
                if rot_y != 0 {
                    let tmp = (xz_xx * x0 + z0 * xz_xz) >> 15;
                    z0 = (xz_xx * z0 - x0 * xz_xz) >> 15;
                    x0 = tmp;
                }
                if rot_x != 0 {
                    let tmp = (y0 * yz_zz - yz_zy * z0) >> 15;
                    z0 = (yz_zy * y0 + yz_zz * z0) >> 15;
                    y0 = tmp;
                }
                if ortho_scale != 0 {
                    // Orthographic: the screen position is independent of depth, a true top-down view; the depth
                    // is still kept for sorting, fog and the frustum.
                    self.vertex_param6[v] = (x0 * ortho_scale) >> 8;
                    self.vertex_param2[v] = (y0 * ortho_scale) >> 8;
                } else if z0 < z_top {
                    self.vertex_param6[v] = x0 << v_param_src;
                    self.vertex_param2[v] = y0 << v_param_src;
                } else {
                    self.vertex_param6[v] = (x0 << v_param_src) / z0;
                    self.vertex_param2[v] = (y0 << v_param_src) / z0;
                }
                self.vert_x_rot[v] = x0;
                self.vert_y_rot[v] = y0;
                self.vert_z_rot[v] = z0;
            }
        } else {
            self.m_dc = false;
        }
    }

    fn rotate256(&mut self, rot_x: i32, rot_z: i32, rot_y: i32) {
        let n = self.vert_head as usize;
        let (xs, ys, zs) = self.transformed();
        for v in 0..n {
            if rot_z != 0 {
                let xx = TRIG_TABLE_256[(rot_z + 256) as usize];
                let xy = TRIG_TABLE_256[rot_z as usize];
                let tmp = (xs[v] * xx + ys[v] * xy) >> 15;
                ys[v] = (ys[v] * xx - xy * xs[v]) >> 15;
                xs[v] = tmp;
            }
            if rot_x != 0 {
                let yz = TRIG_TABLE_256[rot_x as usize];
                let yy = TRIG_TABLE_256[(256 + rot_x) as usize];
                let tmp = (yy * ys[v] - yz * zs[v]) >> 15;
                zs[v] = (yz * ys[v] + yy * zs[v]) >> 15;
                ys[v] = tmp;
            }
            if rot_y != 0 {
                let xz = TRIG_TABLE_256[rot_y as usize];
                let xx = TRIG_TABLE_256[(256 + rot_y) as usize];
                let tmp = (xz * zs[v] + xs[v] * xx) >> 15;
                zs[v] = (zs[v] * xx - xs[v] * xz) >> 15;
                xs[v] = tmp;
            }
        }
    }

    fn scale(&mut self, x_scale: i32, z_scale: i32, y_scale: i32) {
        let n = self.vert_head as usize;
        let (xs, ys, zs) = self.transformed();
        for i in 0..n {
            xs[i] = (xs[i] * x_scale) >> 8;
            ys[i] = (ys[i] * y_scale) >> 8;
            zs[i] = (z_scale * zs[i]) >> 8;
        }
    }

    pub(crate) fn set_diffuse_light(
        &mut self,
        var1: i32,
        var2: i32,
        diffuse_dir_y: i32,
        var4: i32,
        diffuse_dir_x: i32,
        diffuse_dir_z: i32,
    ) {
        self.diffuse_param1 = 256 - var2 * 4;
        self.diffuse_param2 = (64 - var1) * 16 + 128;
        if var4 > -110 {
            self.diffuse_dir_y = -67;
        }
        if !self.dont_compute_diffuse {
            self.diffuse_dir_x = diffuse_dir_x;
            self.diffuse_dir_z = diffuse_dir_z;
            self.diffuse_dir_y = diffuse_dir_y;
            self.diffuse_mag = f64::from(
                diffuse_dir_z * diffuse_dir_z + diffuse_dir_y * diffuse_dir_y + diffuse_dir_x * diffuse_dir_x,
            )
            .sqrt() as i32;
            self.compute_diffuse();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_diffuse_light_and_color(&mut self, dir_x: i32, dir_y: i32, dir_z: i32, p1: i32, p2: i32, var5: bool) {
        self.diffuse_param2 = (64 - p2) * 16 + 128;
        self.diffuse_param1 = 256 - p1 * 4;
        if !self.dont_compute_diffuse {
            for i in 0..self.face_head as usize {
                self.face_diffuse_light[i] = if var5 { M_VB } else { 0 };
            }
            self.diffuse_dir_x = dir_x;
            self.diffuse_dir_z = dir_z;
            self.diffuse_dir_y = dir_y;
            self.diffuse_mag = f64::from(dir_y * dir_y + dir_x * dir_x + dir_z * dir_z).sqrt() as i32;
            self.compute_diffuse();
        }
    }

    fn set_face_vertex_count(&mut self, face_count: i32, vertex_count: i32) {
        let f = face_count as usize;
        let v = vertex_count as usize;
        if !self.m_db {
            self.m_zb = vec![0; f];
            self.face_pick_index = vec![0; f];
        }
        self.scene_poly_normal_magnitude = vec![0; f];
        self.vert_y = vec![0; v];
        self.vert_light_other = vec![0; v];
        self.vert_x = vec![0; v];
        self.scene_poly_normal_shift = vec![0; f];
        self.vert_z = vec![0; v];
        self.face_texture_back = vec![0; f];
        self.vert_diffuse_light = vec![0; v];
        self.face_texture_front = vec![0; f];
        self.face_indices = vec![Vec::new(); f];
        self.face_index_count = vec![0; f];
        if !self.m_b {
            self.vertex_param2 = vec![0; v];
            self.vert_y_rot = vec![0; v];
            self.vert_x_rot = vec![0; v];
            self.vert_z_rot = vec![0; v];
            self.vertex_param6 = vec![0; v];
        }
        self.face_diffuse_light = vec![0; f];
        self.rot_m_z_to_x = 256;
        self.rot256_y = 0;
        self.rot_m_x_to_z = 256;
        self.rot_m_y_to_x = 256;
        self.scale_z = 256;
        if !self.m_c {
            self.face_max_x = vec![0; f];
            self.face_min_y = vec![0; f];
            self.face_min_z = vec![0; f];
            self.face_max_y = vec![0; f];
            self.face_max_z = vec![0; f];
            self.face_min_x = vec![0; f];
        }
        if !self.dont_compute_diffuse || !self.m_c {
            self.face_norm_y = vec![0; f];
            self.face_norm_z = vec![0; f];
            self.face_norm_x = vec![0; f];
        }
        self.rot_m_y_to_z = 256;
        self.face_head = 0;
        self.rot256_x = 0;
        self.translate_z = 0;
        self.scale_x = 256;
        if !self.m_v {
            self.vert_x_transform = vec![0; v];
            self.vert_z_transform = vec![0; v];
            self.vert_y_transform = vec![0; v];
        } else {
            self.vert_x_transform = Vec::new();
            self.vert_z_transform = Vec::new();
            self.vert_y_transform = Vec::new();
        }
        self.translate_x = 0;
        self.vertex_count2 = vertex_count;
        self.rot_m_x_to_y = 256;
        self.rot_m_z_to_y = 256;
        self.translate_y = 0;
        self.applied_transform = 0;
        self.vert_head = 0;
        self.unindex_vertices();
        self.scale_y = 256;
        self.face_count = face_count;
        self.rot256_z = 0;
    }

    /// Scales each axis in 256ths, between the rotation and the translation of the transform.
    pub fn set_scale256(&mut self, sx: i32, sy: i32, sz: i32) {
        self.scale_x = sx;
        self.scale_y = sy;
        self.scale_z = sz;
        self.compute_applied_transform();
        self.m_yb_u = 1;
    }

    pub fn rot256_y_for_export(&self) -> i32 {
        self.rot256_y
    }

    pub fn scale256_for_export(&self) -> [i32; 3] {
        [self.scale_x, self.scale_y, self.scale_z]
    }

    pub fn translate_for_export(&self) -> [i32; 3] {
        [self.translate_x, self.translate_y, self.translate_z]
    }

    pub fn diffuse_param1_for_export(&self) -> i32 {
        self.diffuse_param1
    }

    pub fn vert_y_for_export(&self) -> &[i32] {
        &self.vert_y
    }

    /// The diffuse intensities computed from transformed coordinates without changing the model, as the engine
    /// relights on each transform (`resetTransformCache`, `computeNormals`, `computeDiffuse`): the faces' and the
    /// vertices'; none when the model does not relight.
    pub fn relit_intensities_for_export(&self, tx: &[i32], ty: &[i32], tz: &[i32]) -> Option<(Vec<i32>, Vec<i32>)> {
        if self.dont_compute_diffuse {
            return None;
        }
        let fh = self.face_head as usize;
        let mut f_norm_x = vec![0; fh];
        let mut f_norm_y = vec![0; fh];
        let mut f_norm_z = vec![0; fh];
        for face in 0..fh {
            let (xn, yn, zn) = face_normal(&self.face_indices[face], tx, ty, tz);
            f_norm_x[face] = xn;
            f_norm_y[face] = yn;
            f_norm_z[face] = zn;
        }
        let diffuse_divide = (self.diffuse_param2 * self.diffuse_mag) >> 8;
        let mut face_intensity = vec![0; fh];
        for f in 0..fh {
            face_intensity[f] = if self.face_diffuse_light[f] != M_VB {
                (f_norm_y[f] * self.diffuse_dir_y + f_norm_x[f] * self.diffuse_dir_x + self.diffuse_dir_z * f_norm_z[f])
                    / diffuse_divide
            } else {
                M_VB
            };
        }
        let vh = self.vert_head as usize;
        let mut sum_x = vec![0i32; vh];
        let mut sum_y = vec![0i32; vh];
        let mut sum_z = vec![0i32; vh];
        let mut count = vec![0i32; vh];
        for f in 0..fh {
            if self.face_diffuse_light[f] == M_VB {
                for fi in 0..self.face_index_count[f] as usize {
                    let v = self.face_indices[f][fi] as usize;
                    sum_x[v] += f_norm_x[f];
                    sum_y[v] += f_norm_y[f];
                    sum_z[v] += f_norm_z[f];
                    count[v] += 1;
                }
            }
        }
        let mut vert_intensity = vec![0; vh];
        for v in 0..vh {
            vert_intensity[v] = self.vert_diffuse_light[v];
            if count[v] > 0 {
                vert_intensity[v] =
                    (sum_z[v] * self.diffuse_dir_z + sum_x[v] * self.diffuse_dir_x + sum_y[v] * self.diffuse_dir_y)
                        / (diffuse_divide * count[v]);
            }
        }
        Some((face_intensity, vert_intensity))
    }

    pub(crate) fn set_vertex_light_other(&mut self, id: i32, val: i32) {
        self.vert_light_other[id as usize] = val as i8;
    }

    fn translate(&mut self, v_off: i32, yt: i32, zt: i32, xt: i32) {
        let n = self.vert_head as usize;
        let (xs, ys, zs) = self.transformed();
        for i in v_off as usize..n {
            xs[i] += xt;
            ys[i] += yt;
            zs[i] += zt;
        }
    }

    pub fn translate2(&mut self, t_x: i32, t_y: i32, t_z: i32) {
        self.translate_y += t_y;
        self.translate_z += t_z;
        self.translate_x += t_x;
        self.compute_applied_transform();
        self.m_yb_u = 1;
    }

    pub fn face_head(&self) -> i32 {
        self.face_head
    }

    pub fn vert_head(&self) -> i32 {
        self.vert_head
    }
}

/// A face's normal as `computeNormals` takes it, scaled to 16 bits (the engine's z to 65535).
fn face_normal(vs: &[i32], tx: &[i32], ty: &[i32], tz: &[i32]) -> (i32, i32, i32) {
    let (a, b, c) = (vs[0] as usize, vs[1] as usize, vs[2] as usize);
    let xp = tx[a];
    let yp = ty[a];
    let zp = tz[a];
    let x21 = tx[b] - xp;
    let y21 = ty[b] - yp;
    let z21 = tz[b] - zp;
    let x31 = tx[c] - xp;
    let y31 = ty[c] - yp;
    let z31 = tz[c] - zp;
    let mut x_n = z31 * y21 - z21 * y31;
    let mut y_n = z21 * x31 - x21 * z31;
    let mut z_n = x21 * y31 - x31 * y21;
    while x_n > 8192 || y_n > 8192 || z_n > 8192 || x_n < -8192 || y_n < -8192 || z_n < -8192 {
        y_n >>= 1;
        z_n >>= 1;
        x_n >>= 1;
    }
    let mut mag = (f64::from(y_n * y_n + x_n * x_n + z_n * z_n).sqrt() * 256.0) as i32;
    if mag <= 0 {
        mag = 1;
    }
    (x_n * 65536 / mag, y_n * 65536 / mag, z_n * 65535 / mag)
}

/// `RSBufferUtils.get16`.
pub(crate) fn get16(offset: usize, data: &[u8]) -> i32 {
    i32::from(data[1 + offset]) + (i32::from(data[offset]) << 8)
}

/// `RSBufferUtils.readShort`: a signed 16-bit value.
pub(crate) fn read_short(data: &[u8], index: usize) -> i32 {
    let val = i32::from(data[index]) * 256 + i32::from(data[1 + index]);
    if val > 32767 { val - 65536 } else { val }
}
