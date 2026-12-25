//! `orsc.graphics.three.Scene`: the models drawn, their faces made polygons, ordered back to front and rasterised into
//! the surface's pixels, textured, shaded and fogged as the client does.
//!
//! The client's polygons are objects its order moves between places; here they live in a pool (`pool`) and the order
//! is of their places in it (`polygons`), a polygon's identity its place. A model is shared with whoever placed it, as
//! the client's references are ([`ModelRef`]).

use crate::fast_math::{TRIG_TABLE_1024, ushr};
use crate::misc::{copy_block4, copy_block16};
use crate::three::rs_model::RsModel;
use crate::three::shader;
use crate::two::graphics_controller::GraphicsController;
use std::cell::RefCell;
use std::rc::Rc;

/// A model as the scene and its placer share it.
pub type ModelRef = Rc<RefCell<RsModel>>;

/// `Scene.TRANSPARENT`: a face's texture that is none, and a face's light that says "lit per vertex".
pub const TRANSPARENT: i32 = 12345678;

/// `Frustum`: a scene's view volume as world-space bounds. The names are the client's: `min_x` and `max_x` bound world
/// Z, `min_y` and `max_y` world X, and `near_z` and `far_z` world Y, each "min" holding the largest corner.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frustum {
    pub min_x: i32,
    pub max_x: i32,
    pub min_y: i32,
    pub max_y: i32,
    pub near_z: i32,
    pub far_z: i32,
}

/// `Polygon`: a model's face as the scene draws it.
#[derive(Clone, Debug, Default)]
struct Polygon {
    m_b: i32,
    m_c: bool,
    min_p6: i32,
    m_f: i32,
    min_p2: i32,
    face_id: i32,
    max_p2: i32,
    normal_z: i32,
    normal_y: i32,
    max_p6: i32,
    model: Option<ModelRef>,
    m_p: i32,
    max_z: i32,
    normal_x: i32,
    orientation: i32,
    m_t: i32,
    min_z: i32,
}

impl Polygon {
    fn new() -> Polygon {
        Polygon { m_p: -1, ..Polygon::default() }
    }

    fn model(&self) -> ModelRef {
        self.model.clone().expect("a drawn polygon's model")
    }
}

/// `Scanline`: a row's span and its shade at each end.
#[derive(Clone, Copy, Debug, Default)]
struct Scanline {
    m_e: i32,
    m_k: i32,
    m_d: i32,
    m_l: i32,
}

pub struct Scene {
    m_ab_u: Vec<Option<ModelRef>>,
    m_b_u: Vec<i32>,
    m_db: i32,
    poly_normal_scale: i32,
    m_ib: i32,
    m_ib_u: Vec<Vec<i32>>,
    m_j_u: Vec<i32>,
    m_qb: Vec<i32>,
    m_qb_u: Vec<i32>,
    m_r: Vec<i32>,
    m_ub_u: bool,
    m_v: Vec<i32>,
    m_vb_u: Vec<i32>,
    m_yb: Vec<i32>,
    pub ortho_scale: i32,
    pub(crate) frustum: Frustum,
    texture_stamp: i64,
    rot1024_z_top: i32,
    pub fog_smoothing_start_distance: i32,
    pub fog_z_falloff: i32,
    pub fog_landscape_distance: i32,
    pub m_t_u: ModelRef,
    pub fog_entity_distance: i32,
    m_a_u: i32,
    m_cb: i32,
    m_cb_u: i32,
    m_cc: i32,
    m_d_u: Vec<i64>,
    pub graphics: GraphicsController,
    m_e: i32,
    m_eb: i32,
    m_eb_u: Vec<i32>,
    /// `m_ec`: whether each 128-pixel texture's buffer is made, the buffers themselves held by `resource_database`.
    m_ec: Vec<bool>,
    m_f: bool,
    m_g: Vec<Vec<i8>>,
    m_gb: Vec<i32>,
    /// `m_H`: the gradient of `m_ib_u` the polygon draws with.
    m_h_u: Option<usize>,
    m_hb_u: Vec<i32>,
    /// `m_i`: whether each 64-pixel texture's buffer is made.
    m_i: Vec<bool>,
    m_j: i32,
    m_jb: Vec<i32>,
    m_k_u: bool,
    resource_database: Vec<Option<Vec<i32>>>,
    m_l_u: Vec<Vec<i32>>,
    m_n: i32,
    m_nb_u: i32,
    m_ob: Vec<i32>,
    m_q_u: Vec<i32>,
    m_s_u: Vec<bool>,
    m_u: i32,
    m_vb: i32,
    m_wb: i32,
    m_wb_u: i32,
    m_x: Vec<Scanline>,
    m_xb_u: i32,
    pool: Vec<Polygon>,
    polygons: Vec<usize>,
    m_zb: i32,
    m_zb_u: i32,
    model_count: i32,
    models: Vec<Option<ModelRef>>,
    rot1024_off_x: i32,
    rot1024_off_y: i32,
    rot1024_off_z: i32,
    rot1024_vp_src: i32,
    camera_proj_x: i32,
    camera_proj_y: i32,
    camera_proj_z: i32,
    /// The slot of the gradient cache a new gradient takes when every slot is held, which the client draws from
    /// `Math.random()`: which slot it takes shows in no pixel, as a slot's gradient is its colour's.
    slot_seed: u32,
}

impl Scene {
    /// `new Scene(graphics, modelLimit, maxPolygonCount, spriteLimit)`.
    pub fn new(graphics: GraphicsController, var2: i32, max_polygon_count: i32, var4: i32) -> Scene {
        let m_ib = 50;
        let m_db = 100;
        let m_a_u = graphics.width2 / 2;
        let m_wb = graphics.height2 / 2;
        Scene {
            m_ab_u: vec![None; m_db as usize],
            m_b_u: vec![0; 40],
            m_db,
            poly_normal_scale: 4,
            m_ib,
            m_ib_u: vec![vec![0; 256]; m_ib as usize],
            m_j_u: vec![0; 40],
            m_qb: vec![0; m_db as usize],
            m_qb_u: vec![0; 40],
            m_r: vec![0; 40],
            m_ub_u: false,
            m_v: vec![0; m_ib as usize],
            m_vb_u: vec![0; 40],
            m_yb: vec![0; 40],
            ortho_scale: 0,
            frustum: Frustum::default(),
            texture_stamp: 0,
            rot1024_z_top: 5,
            fog_smoothing_start_distance: 10,
            fog_z_falloff: 20,
            fog_landscape_distance: 1000,
            m_t_u: Rc::new(RefCell::new(RsModel::new(var4 * 2, var4))),
            fog_entity_distance: 1000,
            m_a_u,
            m_cb: 0,
            m_cb_u: 0,
            m_cc: 0,
            m_d_u: Vec::new(),
            graphics,
            m_e: 0,
            m_eb: 0,
            m_eb_u: vec![0; var4 as usize],
            m_ec: Vec::new(),
            m_f: false,
            m_g: Vec::new(),
            m_gb: vec![0; var4 as usize],
            m_h_u: None,
            m_hb_u: Vec::new(),
            m_i: Vec::new(),
            m_j: 0,
            m_jb: vec![0; var2 as usize],
            m_k_u: false,
            resource_database: Vec::new(),
            m_l_u: Vec::new(),
            m_n: 0,
            m_nb_u: 256,
            m_ob: vec![0; var4 as usize],
            m_q_u: vec![0; var4 as usize],
            m_s_u: Vec::new(),
            m_u: var2,
            m_vb: 512,
            m_wb,
            m_wb_u: 0,
            m_x: Vec::new(),
            m_xb_u: 0,
            pool: (0..max_polygon_count).map(|_| Polygon::new()).collect(),
            polygons: (0..max_polygon_count as usize).collect(),
            m_zb: 0,
            m_zb_u: 256,
            model_count: 0,
            models: vec![None; var2 as usize],
            rot1024_off_x: 0,
            rot1024_off_y: 0,
            rot1024_off_z: 0,
            rot1024_vp_src: 8,
            camera_proj_x: 0,
            camera_proj_y: 0,
            camera_proj_z: 0,
            slot_seed: 0x2545_F491,
        }
    }

    /// `Math.random()` as the gradient cache uses it: a number in [0, 1).
    fn random(&mut self) -> f64 {
        self.slot_seed ^= self.slot_seed << 13;
        self.slot_seed ^= self.slot_seed >> 17;
        self.slot_seed ^= self.slot_seed << 5;
        f64::from(self.slot_seed) / 4_294_967_296.0
    }

    fn polygon_hit1(&self, poly_a: usize, poly_b: usize) -> bool {
        let poly_a = &self.pool[poly_a];
        let poly_b = &self.pool[poly_b];
        let model_a = poly_a.model();
        let model_a = model_a.borrow();
        let model_b = poly_b.model();
        let model_b = model_b.borrow();
        let face_a: i32 = poly_a.face_id;
        let face_b: i32 = poly_b.face_id;
        let index_a = &model_a.face_indices[face_a as usize];
        let index_b = &model_b.face_indices[face_b as usize];
        let index_count_a: i32 = model_a.face_index_count[face_a as usize];
        let index_count_b: i32 = model_b.face_index_count[face_b as usize];
        let mut bv0_x: i32 = model_b.vert_x_rot[(index_b[0_usize]) as usize];
        let mut bv0_y: i32 = model_b.vert_y_rot[(index_b[0_usize]) as usize];
        let mut bv0_z: i32 = model_b.vert_z_rot[(index_b[0_usize]) as usize];
        let mut bn_x: i32 = poly_b.normal_x;
        let mut bn_y: i32 = poly_b.normal_y;
        let mut bn_z: i32 = poly_b.normal_z;
        let mut bf_norm_mag: i32 = model_b.scene_poly_normal_magnitude[face_b as usize];
        let mut hit: bool = false;
        let mut orientation: i32 = poly_b.orientation;
        let mut v: i32 = 0;
        while index_count_a > v {
            let v_id: i32 = index_a[v as usize];
            let dot: i32 = bn_y * (bv0_y - model_a.vert_y_rot[v_id as usize])
                + (bv0_x - model_a.vert_x_rot[v_id as usize]) * bn_x
                + (bv0_z - model_a.vert_z_rot[v_id as usize]) * bn_z;
            if ((-bf_norm_mag > dot) && (orientation < 0)) || ((dot > bf_norm_mag) && (orientation > 0)) {
                hit = true;
                break;
            }
            v += 1;
        }
        if !hit {
            true
        } else {
            bv0_x = model_a.vert_x_rot[(index_a[0_usize]) as usize];
            bn_z = poly_a.normal_z;
            bf_norm_mag = model_a.scene_poly_normal_magnitude[face_a as usize];
            bv0_z = model_a.vert_z_rot[(index_a[0_usize]) as usize];
            bv0_y = model_a.vert_y_rot[(index_a[0_usize]) as usize];
            hit = false;
            bn_x = poly_a.normal_x;
            bn_y = poly_a.normal_y;
            orientation = poly_a.orientation;
            let mut v: i32 = 0;
            while v < index_count_b {
                let v_id: i32 = index_b[v as usize];
                let dot: i32 = bn_x * (bv0_x - model_b.vert_x_rot[v_id as usize])
                    - (-(bn_y * (bv0_y - model_b.vert_y_rot[v_id as usize]))
                        - (bv0_z - model_b.vert_z_rot[v_id as usize]) * bn_z);
                if ((dot < -bf_norm_mag) && (orientation > 0)) || ((bf_norm_mag < dot) && (orientation < 0)) {
                    hit = true;
                    break;
                }
                v += 1;
            }
            !hit
        }
    }

    fn boolean_combinatoric(&self, var2: bool, var3: i32, var4: i32, var5: i32, var6: i32) -> bool {
        if (!var2 || (var5 > var6)) && (var5 >= var6) {
            if var5 < var4 {
                return true;
            }
            if var3 < var6 {
                return true;
            }
            if var3 < var4 {
                return true;
            }
            var2
        } else {
            if var5 > var4 {
                return true;
            }
            if var3 > var6 {
                return true;
            }
            if var3 > var4 {
                return true;
            }
            !var2
        }
    }

    fn polygon_hit2(&self, var2: usize, var3: usize) -> bool {
        let var2 = &self.pool[var2];
        let var3 = &self.pool[var3];
        if var3.min_p6 >= var2.max_p6 {
            true
        } else {
            if var2.min_p6 >= var3.max_p6 {
                true
            } else if var2.max_p2 <= var3.min_p2 {
                true
            } else if var3.max_p2 <= var2.min_p2 {
                true
            } else if var2.max_z <= var3.min_z {
                true
            } else if var3.max_z < var2.min_z {
                false
            } else {
                let var4 = var3.model();
                let var4 = var4.borrow();
                let var5 = var2.model();
                let var5 = var5.borrow();
                let var6: i32 = var3.face_id;
                let var7: i32 = var2.face_id;
                let var8 = &var4.face_indices[var6 as usize];
                let var9 = &var5.face_indices[var7 as usize];
                let var10: i32 = var4.face_index_count[var6 as usize];
                let var11: i32 = var5.face_index_count[var7 as usize];
                let mut var15: i32 = var5.vert_x_rot[(var9[0_usize]) as usize];
                let mut var16: i32 = var5.vert_y_rot[(var9[0_usize]) as usize];
                let mut var17: i32 = var5.vert_z_rot[(var9[0_usize]) as usize];
                let mut var18: i32 = var2.normal_x;
                let mut var19: i32 = var2.normal_y;
                let mut var20: i32 = var2.normal_z;
                let mut var21: i32 = var5.scene_poly_normal_magnitude[var7 as usize];
                let mut var22: i32 = var2.orientation;
                let mut var14: bool = false;
                let mut var12: i32;
                let mut var13: i32;
                let mut var23: i32;
                var23 = 0;
                while var23 < var10 {
                    var12 = var8[var23 as usize];
                    var13 = (var17 - var4.vert_z_rot[var12 as usize]) * var20
                        + (var16 - var4.vert_y_rot[var12 as usize]) * var19
                        + var18 * (var15 - var4.vert_x_rot[var12 as usize]);
                    if ((var13 < -var21) && (var22 < 0)) || ((var13 > var21) && (var22 > 0)) {
                        var14 = true;
                        break;
                    }
                    var23 += 1;
                }
                if !var14 {
                    true
                } else {
                    var14 = false;
                    var22 = var3.orientation;
                    var16 = var4.vert_y_rot[(var8[0_usize]) as usize];
                    var15 = var4.vert_x_rot[(var8[0_usize]) as usize];
                    var21 = var4.scene_poly_normal_magnitude[var6 as usize];
                    var17 = var4.vert_z_rot[(var8[0_usize]) as usize];
                    var19 = var3.normal_y;
                    var20 = var3.normal_z;
                    var18 = var3.normal_x;
                    var23 = 0;
                    while var11 > var23 {
                        var12 = var9[var23 as usize];
                        var13 = (var17 - var5.vert_z_rot[var12 as usize]) * var20
                            + (var15 - var5.vert_x_rot[var12 as usize]) * var18
                            + (var16 - var5.vert_y_rot[var12 as usize]) * var19;
                        if ((-var21 > var13) && (var22 > 0)) || ((var21 < var13) && (var22 < 0)) {
                            var14 = true;
                            break;
                        }
                        var23 += 1;
                    }
                    if !var14 {
                        true
                    } else {
                        let mut var24: Vec<i32>;
                        let mut var27: i32;
                        let mut var28: i32;
                        let mut var30: Vec<i32>;
                        if var10 != 2 {
                            var30 = vec![0; (var10) as usize];
                            var24 = vec![0; (var10) as usize];
                            var27 = 0;
                            while var27 < var10 {
                                var28 = var8[var27 as usize];
                                var30[var27 as usize] = var4.vertex_param6[var28 as usize];
                                var24[var27 as usize] = var4.vertex_param2[var28 as usize];
                                var27 += 1;
                            }
                        } else {
                            var30 = vec![0; 4_usize];
                            var24 = vec![0; 4_usize];
                            var12 = var8[1_usize];
                            var27 = var8[0_usize];
                            var30[0_usize] = var4.vertex_param6[var27 as usize] - 20;
                            var30[1_usize] = var4.vertex_param6[var12 as usize] - 20;
                            var30[2_usize] = 20 + var4.vertex_param6[var12 as usize];
                            var30[3_usize] = var4.vertex_param6[var27 as usize] + 20;
                            let t1 = 0_usize;
                            var24[t1] = {
                                var24[3_usize] = var4.vertex_param2[var27 as usize];
                                var24[3_usize]
                            };
                            let t2 = 1_usize;
                            var24[t2] = {
                                var24[2_usize] = var4.vertex_param2[var12 as usize];
                                var24[2_usize]
                            };
                        }
                        let mut var25: Vec<i32>;
                        let mut var26: Vec<i32>;
                        if var11 != 2 {
                            var25 = vec![0; (var11) as usize];
                            var26 = vec![0; (var11) as usize];
                            var27 = 0;
                            while var27 < var11 {
                                var28 = var9[var27 as usize];
                                var25[var27 as usize] = var5.vertex_param6[var28 as usize];
                                var26[var27 as usize] = var5.vertex_param2[var28 as usize];
                                var27 += 1;
                            }
                        } else {
                            var26 = vec![0; 4_usize];
                            var25 = vec![0; 4_usize];
                            var27 = var9[0_usize];
                            var12 = var9[1_usize];
                            var25[0_usize] = var5.vertex_param6[var27 as usize] - 20;
                            var25[1_usize] = var5.vertex_param6[var12 as usize] - 20;
                            var25[2_usize] = var5.vertex_param6[var12 as usize] + 20;
                            var25[3_usize] = var5.vertex_param6[var27 as usize] + 20;
                            let t3 = 0_usize;
                            var26[t3] = {
                                var26[3_usize] = var5.vertex_param2[var27 as usize];
                                var26[3_usize]
                            };
                            let t4 = 1_usize;
                            var26[t4] = {
                                var26[2_usize] = var5.vertex_param2[var12 as usize];
                                var26[2_usize]
                            };
                        }
                        !self.outlines_overlap(&var25, &var24, &var30, &var26, 1)
                    }
                }
            }
        }
    }

    pub fn draw_sprite(&mut self, id: i32, z: i32, tag: i32, x: i32, y: i32, width: i32, height: i32) -> i32 {
        self.m_gb[(self.m_n) as usize] = id;
        self.m_ob[(self.m_n) as usize] = width;
        self.m_eb_u[(self.m_n) as usize] = height;
        self.m_q_u[(self.m_n) as usize] = 0;
        let mut m_t = self.m_t_u.borrow_mut();
        let foot = m_t.insert_vertex2(x, y, z);
        let head = m_t.insert_vertex2(x, y - height, z);
        m_t.insert_face(2, vec![foot, head], 0, 0, false);
        m_t.face_pick_index[self.m_n as usize] = tag;
        let t5 = self.m_n as usize;
        self.m_n += 1;
        m_t.m_zb[t5] = 0;
        self.m_n - 1
    }

    pub fn sprite_count(&self) -> i32 {
        self.m_n
    }

    fn sprite_size(&self, size: i32, depth: i32) -> i32 {
        if self.ortho_scale != 0 { (size * self.ortho_scale) >> 8 } else { (size << self.rot1024_vp_src) / depth }
    }

    fn reset_mt_vert_head(&mut self) {
        self.m_n = 0;
        self.m_t_u.borrow_mut().reset_face_vert_head();
    }

    pub(crate) fn resource_to_color(&mut self, mut resource: i32, var2: bool) -> i32 {
        if resource == TRANSPARENT {
            0
        } else {
            self.use_texture(resource, var2);
            if resource >= 0 {
                self.texture(resource)[0]
            } else {
                resource = -(resource + 1);
                let var3: i32 = (resource & 0x7C00) >> 10;
                let var4: i32 = (0x3E0 & resource) >> 5;
                let var5: i32 = 0x1F & resource;
                (var5 << 3) + (var4 << 11) + (var3 << 19)
            }
        }
    }

    fn boolean_combinatoric2(&self, var1: i32, var2: bool, var3: i32, var5: i32) -> bool {
        if (!var2 || (var3 > var1)) && (var3 >= var1) {
            if var5 < var1 { true } else { var2 }
        } else {
            if var1 >= var5 { !var2 } else { true }
        }
    }

    fn boolean_combinatoric3(&self, var1: i32, var3: i32, var4: i32, var5: i32, var6: i32) -> i32 {
        if var4 == var1 { var6 } else { ((var5 - var6) * (var3 - var1)) / (var4 - var1) + var6 }
    }

    fn texture_pixels(&mut self, var1: i32) {
        let var3: i32 = if self.m_hb_u[var1 as usize] != 0 { 128 } else { 64 };
        let mut var4 = self.resource_database[var1 as usize].take().expect("a texture's buffer");
        let mut var5: i32 = 0;
        let mut var6: i32;
        let mut var7: i32;
        var6 = 0;
        while var3 > var6 {
            var7 = 0;
            while var3 > var7 {
                let mut var8: i32 = self.m_l_u[var1 as usize]
                    [(i32::from(self.m_g[var1 as usize][(var7 + var6 * var3) as usize]) & 255) as usize];
                var8 &= 16316671;
                if var8 != 0 {
                    if var8 == 16253183 {
                        self.m_s_u[var1 as usize] = true;
                        var8 = 0;
                    }
                } else {
                    var8 = 1;
                }
                let t7 = var5 as usize;
                var5 += 1;
                var4[t7] = var8;
                var7 += 1;
            }
            var6 += 1;
        }
        var6 = 0;
        while var6 < var5 {
            var7 = var4[var6 as usize];
            let t8 = (var5 + var6) as usize;
            var4[t8] = (var7 - (ushr(var7, 3))) & 16316671;
            let t9 = (var6 + var5 * 2) as usize;
            var4[t9] = (var7 - (ushr(var7, 2))) & 16316671;
            let t10 = (var6 + var5 * 3) as usize;
            var4[t10] = ((var7 - (ushr(var7, 3))) - (ushr(var7, 2))) & 16316671;
            var6 += 1;
        }
        self.resource_database[var1 as usize] = Some(var4);
    }

    /// `resourceDatabase[id]`, which `use_texture` has made.
    fn texture(&self, id: i32) -> &[i32] {
        self.resource_database[id as usize].as_deref().expect("a texture in use")
    }

    fn compute_polygon(&mut self, poly_id: i32) {
        let poly_scale = self.poly_normal_scale;
        let poly = &mut self.pool[self.polygons[poly_id as usize]];
        let model = poly.model();
        let mut model = model.borrow_mut();
        let face: i32 = poly.face_id;
        let index = model.face_indices[face as usize].clone();
        let index_count: i32 = model.face_index_count[face as usize];
        let mut f_param4: i32 = model.scene_poly_normal_shift[face as usize];
        let v0_x: i32 = model.vert_x_rot[(index[0_usize]) as usize];
        let v0_y: i32 = model.vert_y_rot[(index[0_usize]) as usize];
        let v0_z: i32 = model.vert_z_rot[(index[0_usize]) as usize];
        let v1_dx: i32 = model.vert_x_rot[(index[1_usize]) as usize] - v0_x;
        let v1_dy: i32 = model.vert_y_rot[(index[1_usize]) as usize] - v0_y;
        let v1_dz: i32 = model.vert_z_rot[(index[1_usize]) as usize] - v0_z;
        let v2_dx: i32 = model.vert_x_rot[(index[2_usize]) as usize] - v0_x;
        let v2_dy: i32 = model.vert_y_rot[(index[2_usize]) as usize] - v0_y;
        let v2_dz: i32 = model.vert_z_rot[(index[2_usize]) as usize] - v0_z;
        let mut norm_x: i32 = v2_dz * v1_dy - v1_dz * v2_dy;
        let mut norm_y: i32 = v2_dx * v1_dz - v1_dx * v2_dz;
        let mut norm_z: i32 = v1_dx * v2_dy - v2_dx * v1_dy;
        if f_param4 != -1 {
            norm_z >>= f_param4;
            norm_x >>= f_param4;
            norm_y >>= f_param4;
        } else {
            f_param4 = 0;
            while (norm_x > 25000)
                || (norm_y > 25000)
                || (norm_z > 25000)
                || (norm_x < -25000)
                || (norm_y < -25000)
                || (norm_z < -25000)
            {
                norm_x >>= 1;
                norm_y >>= 1;
                norm_z >>= 1;
                f_param4 += 1;
            }
            model.scene_poly_normal_shift[face as usize] = f_param4;
            let t11 = face as usize;
            model.scene_poly_normal_magnitude[t11] =
                ((poly_scale as f64) * f64::sqrt((norm_z * norm_z + norm_y * norm_y + norm_x * norm_x) as f64)) as i32;
        }
        poly.normal_x = norm_x;
        poly.normal_y = norm_y;
        poly.normal_z = norm_z;
        poly.orientation = (norm_x * v0_x) + (norm_y * v0_y) + (norm_z * v0_z);
        let mut min_z: i32 = model.vert_z_rot[(index[0_usize]) as usize];
        let mut max_z: i32 = min_z;
        let mut min_p6: i32 = model.vertex_param6[(index[0_usize]) as usize];
        let mut max_p6: i32 = min_p6;
        let mut min_p2: i32 = model.vertex_param2[(index[0_usize]) as usize];
        let mut max_p2: i32 = min_p2;
        let mut v: i32 = 1;
        while index_count > v {
            let mut vv_t: i32 = model.vert_z_rot[(index[v as usize]) as usize];
            if vv_t <= max_z {
                if vv_t < min_z {
                    min_z = vv_t;
                }
            } else {
                max_z = vv_t;
            }
            vv_t = model.vertex_param6[(index[v as usize]) as usize];
            if vv_t > max_p6 {
                max_p6 = vv_t;
            } else if vv_t < min_p6 {
                min_p6 = vv_t;
            }
            vv_t = model.vertex_param2[(index[v as usize]) as usize];
            if vv_t > max_p2 {
                max_p2 = vv_t;
            } else if min_p2 > vv_t {
                min_p2 = vv_t;
            }
            v += 1;
        }
        poly.min_p6 = min_p6;
        poly.max_p6 = max_p6;
        poly.max_p2 = max_p2;
        poly.max_z = max_z;
        poly.min_p2 = min_p2;
        poly.min_z = min_z;
    }

    fn frustum_corner(&mut self, mut x: i32, mut y: i32, mut z: i32) {
        let proj_x: i32 = (1024 - self.camera_proj_x) & 1023;
        let proj_y: i32 = (1024 - self.camera_proj_y) & 1023;
        let proj_z: i32 = (1024 - self.camera_proj_z) & 1023;
        let mut var8: i32;
        let mut var9: i32;
        let mut var10: i32;
        if proj_z != 0 {
            var8 = TRIG_TABLE_1024[proj_z as usize];
            var9 = TRIG_TABLE_1024[(1024 + proj_z) as usize];
            var10 = (var9 * y + var8 * z) >> 15;
            z = (z * var9 - var8 * y) >> 15;
            y = var10;
        }
        if proj_x != 0 {
            var9 = TRIG_TABLE_1024[(1024 + proj_x) as usize];
            var8 = TRIG_TABLE_1024[proj_x as usize];
            var10 = (z * var9 - var8 * x) >> 15;
            x = (var9 * x + var8 * z) >> 15;
            z = var10;
        }
        if proj_y != 0 {
            var8 = TRIG_TABLE_1024[proj_y as usize];
            var9 = TRIG_TABLE_1024[(1024 + proj_y) as usize];
            var10 = (var8 * x + y * var9) >> 15;
            x = (var9 * x - var8 * y) >> 15;
            y = var10;
        }
        if x > self.frustum.min_x {
            self.frustum.min_x = x;
        }
        if z < self.frustum.far_z {
            self.frustum.far_z = z;
        }
        if y > self.frustum.min_y {
            self.frustum.min_y = y;
        }
        if z > self.frustum.near_z {
            self.frustum.near_z = z;
        }
        if x < self.frustum.max_x {
            self.frustum.max_x = x;
        }
        if y < self.frustum.max_y {
            self.frustum.max_y = y;
        }
    }

    /// `setFrustum(int, int, int, int)` (Scene.java:652): room for `var4` textures, `var2` buffers of 128-pixel ones
    /// and `var3` of 64-pixel ones.
    pub fn texture_slots(&mut self, var1: i32, var2: i32, var3: i32, var4: i32) {
        self.m_l_u = vec![Vec::new(); (var4) as usize];
        self.m_g = vec![Vec::new(); (var4) as usize];
        self.resource_database = vec![None; (var4) as usize];
        self.m_i = vec![false; (var3) as usize];
        self.m_s_u = vec![false; (var4) as usize];
        self.texture_stamp = i64::from(var1);
        self.m_cb = var4;
        self.m_hb_u = vec![0; (var4) as usize];
        self.m_ec = vec![false; (var2) as usize];
        self.m_d_u = vec![0; (var4) as usize];
    }

    /// `setFrustum(int, int, int, Polygon[])` (Scene.java:670): each polygon put after those it is behind, looking
    /// `var2` places ahead.
    fn order_polygons(&mut self, var1: i32, var2: i32) {
        let mut var5: i32 = 0;
        while var5 <= var1 {
            let p = &mut self.pool[self.polygons[var5 as usize]];
            p.m_c = false;
            p.m_f = var5;
            p.m_p = -1;
            var5 += 1;
        }
        var5 = 0;
        loop {
            while !self.pool[self.polygons[var5 as usize]].m_c {
                if var5 == var1 {
                    return;
                }
                let var6 = self.polygons[var5 as usize];
                self.pool[var6].m_c = true;
                let mut var7: i32 = var5;
                let mut var8: i32 = var5 + var2;
                if var8 >= var1 {
                    var8 = var1 - 1;
                }
                let mut var9: i32 = var8;
                while var9 > var7 {
                    let var10 = self.polygons[var9 as usize];
                    let (a, b) = (&self.pool[var10], &self.pool[var6]);
                    if a.max_p6 > b.min_p6
                        && a.min_p6 < b.max_p6
                        && a.max_p2 > b.min_p2
                        && a.min_p2 < b.max_p2
                        && b.m_f != a.m_p
                        && !self.polygon_hit2(var10, var6)
                        && self.polygon_hit1(var10, var6)
                    {
                        self.order_pair(var7, var9);
                        var7 = self.m_e;
                        if self.polygons[var9 as usize] != var10 {
                            var9 += 1;
                        }
                        self.pool[var10].m_p = self.pool[var6].m_f;
                    }
                    var9 -= 1;
                }
            }
            var5 += 1;
        }
    }

    /// `setFrustum(int, int, int[], ..)` (Scene.java:727): the rows of a polygon's outline (`var3` its screen rows,
    /// `var7` its columns, `var8` its shades, `var11` its corners) as `m_x`'s spans, and the face picked under the
    /// mouse.
    fn scanlines(
        &mut self,
        mut var1: i32,
        var2: i32,
        var3: &mut [i32],
        mut var4: i32,
        mut var5: i32,
        var6: &ModelRef,
        var7: &[i32],
        var8: &[i32],
        mut var9: i32,
        var10: i32,
        var11: i32,
    ) {
        let mut var12: i32;
        let mut var13: i32;
        let mut var14: i32;
        let mut var15: i32;
        let mut var16: i32;
        let mut var17: i32;
        let mut var18: i32;
        let mut var19: i32;
        let mut var20: i32;
        let var21: i32;
        let mut var22: i32;
        let mut var23: i32;
        let mut var24: i32;
        let mut var25: i32;
        let mut var26: i32;
        let mut var27: i32;
        let mut var28: i32;
        let mut var29: i32;
        let mut var30: i32;
        let mut var31: i32;
        let mut var32: i32;
        let mut var33: i32;
        let mut var34: i32;
        let mut var35: i32;
        let mut var36: i32;
        let mut var37: i32;
        let mut var38: i32;
        let mut var39: i32;
        let mut var40: i32;
        let mut var52: usize;
        if var11 == 3 {
            var12 = self.m_nb_u + var3[0_usize];
            var13 = var3[1_usize] + self.m_nb_u;
            var14 = self.m_nb_u + var3[2_usize];
            var15 = var7[0_usize];
            var16 = var7[1_usize];
            var17 = var7[2_usize];
            var18 = var8[0_usize];
            var19 = var8[1_usize];
            var20 = var8[2_usize];
            var21 = self.m_wb + (self.m_nb_u - 1);
            var22 = 0;
            var23 = 0;
            var24 = 0;
            var25 = 0;
            var26 = TRANSPARENT;
            var27 = -TRANSPARENT;
            if var12 != var14 {
                if var12 >= var14 {
                    var24 = var20 << 8;
                    var26 = var14;
                    var27 = var12;
                    var22 = var17 << 8;
                } else {
                    var26 = var12;
                    var27 = var14;
                    var22 = var15 << 8;
                    var24 = var18 << 8;
                }
                var25 = ((var20 - var18) << 8) / (var14 - var12);
                var23 = ((var17 - var15) << 8) / (var14 - var12);
                if var26 < 0 {
                    var22 -= var26 * var23;
                    var24 -= var25 * var26;
                    var26 = 0;
                }
                if var27 > var21 {
                    var27 = var21;
                }
            }
            var28 = 0;
            var29 = 0;
            var30 = 0;
            var31 = 0;
            var32 = TRANSPARENT;
            var33 = -TRANSPARENT;
            if var12 != var13 {
                var29 = ((var16 - var15) << 8) / (var13 - var12);
                var31 = ((var19 - var18) << 8) / (var13 - var12);
                if var13 > var12 {
                    var30 = var18 << 8;
                    var33 = var13;
                    var28 = var15 << 8;
                    var32 = var12;
                } else {
                    var30 = var19 << 8;
                    var32 = var13;
                    var28 = var16 << 8;
                    var33 = var12;
                }
                if var33 > var21 {
                    var33 = var21;
                }
                if var32 < 0 {
                    var30 -= var31 * var32;
                    var28 -= var32 * var29;
                    var32 = 0;
                }
            }
            var34 = 0;
            var35 = 0;
            var36 = 0;
            var37 = 0;
            var38 = TRANSPARENT;
            var39 = -TRANSPARENT;
            if var14 != var13 {
                if var14 > var13 {
                    var34 = var16 << 8;
                    var38 = var13;
                    var36 = var19 << 8;
                    var39 = var14;
                } else {
                    var38 = var14;
                    var36 = var20 << 8;
                    var39 = var13;
                    var34 = var17 << 8;
                }
                var37 = ((var20 - var19) << 8) / (var14 - var13);
                var35 = ((var17 - var16) << 8) / (var14 - var13);
                if var38 < 0 {
                    var36 -= var38 * var37;
                    var34 -= var35 * var38;
                    var38 = 0;
                }
                if var21 < var39 {
                    var39 = var21;
                }
            }
            self.m_xb_u = var26;
            if self.m_xb_u > var32 {
                self.m_xb_u = var32;
            }
            if self.m_xb_u > var38 {
                self.m_xb_u = var38;
            }
            self.m_cb_u = var27;
            if var33 > self.m_cb_u {
                self.m_cb_u = var33;
            }
            if self.m_cb_u < var39 {
                self.m_cb_u = var39;
            }
            var40 = 0;
            var4 = self.m_xb_u;
            while self.m_cb_u > var4 {
                if (var4 >= var26) && (var4 < var27) {
                    var5 = var22;
                    var1 = var22;
                    var40 = var24;
                    var9 = var24;
                    var22 += var23;
                    var24 += var25;
                } else {
                    var1 = 655360;
                    var5 = -655360;
                }
                if (var32 <= var4) && (var4 < var33) {
                    if var5 < var28 {
                        var5 = var28;
                        var40 = var30;
                    }
                    if var28 < var1 {
                        var1 = var28;
                        var9 = var30;
                    }
                    var30 += var31;
                    var28 += var29;
                }
                if (var4 >= var38) && (var39 > var4) {
                    if var34 > var5 {
                        var40 = var36;
                        var5 = var34;
                    }
                    if var34 < var1 {
                        var1 = var34;
                        var9 = var36;
                    }
                    var36 += var37;
                    var34 += var35;
                }
                let var41 = (var4) as usize;
                self.m_x[var41].m_e = var9;
                self.m_x[var41].m_l = var40;
                self.m_x[var41].m_d = var1;
                self.m_x[var41].m_k = var5;
                var4 += 1;
            }
            if self.m_xb_u < (self.m_nb_u - self.m_wb) {
                self.m_xb_u = self.m_nb_u - self.m_wb;
            }
        } else if var11 != 4 {
            self.m_cb_u = {
                self.m_xb_u = {
                    var3[0_usize] += self.m_nb_u;
                    var3[0_usize]
                };
                self.m_xb_u
            };
            var4 = 1;
            while var11 > var4 {
                if ({
                    var12 = {
                        var3[var4 as usize] += self.m_nb_u;
                        var3[var4 as usize]
                    };
                    var12
                }) >= self.m_xb_u
                {
                    if self.m_cb_u < var12 {
                        self.m_cb_u = var12;
                    }
                } else {
                    self.m_xb_u = var12;
                }
                var4 += 1;
            }
            if self.m_cb_u >= (self.m_nb_u + self.m_wb) {
                self.m_cb_u = (self.m_nb_u - 1) + self.m_wb;
            }
            if (self.m_nb_u - self.m_wb) > self.m_xb_u {
                self.m_xb_u = self.m_nb_u - self.m_wb;
            }
            if self.m_xb_u >= self.m_cb_u {
                return;
            }
            var4 = self.m_xb_u;
            while var4 < self.m_cb_u {
                var52 = (var4) as usize;
                self.m_x[var52].m_k = -655360;
                self.m_x[var52].m_d = 655360;
                var4 += 1;
            }
            var12 = var11 - 1;
            var13 = var3[0_usize];
            var14 = var3[var12 as usize];
            let mut var53: usize;
            if var13 >= var14 {
                if var14 < var13 {
                    var15 = var7[var12 as usize] << 8;
                    var16 = ((var7[0_usize] - var7[var12 as usize]) << 8) / (var13 - var14);
                    var17 = var8[var12 as usize] << 8;
                    var18 = ((var8[0_usize] - var8[var12 as usize]) << 8) / (var13 - var14);
                    if var13 > self.m_cb_u {
                        var13 = self.m_cb_u;
                    }
                    if var14 < 0 {
                        var17 -= var18 * var14;
                        var15 -= var16 * var14;
                        var14 = 0;
                    }
                    var4 = var14;
                    while var4 <= var13 {
                        var53 = (var4) as usize;
                        self.m_x[var53].m_d = {
                            self.m_x[var53].m_k = var15;
                            self.m_x[var53].m_k
                        };
                        self.m_x[var53].m_e = {
                            self.m_x[var53].m_l = var17;
                            self.m_x[var53].m_l
                        };
                        var15 += var16;
                        var17 += var18;
                        var4 += 1;
                    }
                }
            } else {
                var15 = var7[0_usize] << 8;
                var16 = ((var7[var12 as usize] - var7[0_usize]) << 8) / (var14 - var13);
                var17 = var8[0_usize] << 8;
                var18 = ((var8[var12 as usize] - var8[0_usize]) << 8) / (var14 - var13);
                if var13 < 0 {
                    var15 -= var13 * var16;
                    var17 -= var13 * var18;
                    var13 = 0;
                }
                if var14 > self.m_cb_u {
                    var14 = self.m_cb_u;
                }
                var4 = var13;
                while var4 <= var14 {
                    var53 = (var4) as usize;
                    self.m_x[var53].m_e = {
                        self.m_x[var53].m_l = var17;
                        self.m_x[var53].m_l
                    };
                    self.m_x[var53].m_d = {
                        self.m_x[var53].m_k = var15;
                        self.m_x[var53].m_k
                    };
                    var15 += var16;
                    var17 += var18;
                    var4 += 1;
                }
            }
            var4 = 0;
            while var4 < var12 {
                var13 = var3[var4 as usize];
                var15 = var4 + 1;
                var14 = var3[var15 as usize];
                let mut var54: usize;
                if var14 <= var13 {
                    if var13 > var14 {
                        var16 = var7[var15 as usize] << 8;
                        var17 = ((var7[var4 as usize] - var7[var15 as usize]) << 8) / (var13 - var14);
                        var18 = var8[var15 as usize] << 8;
                        var19 = ((var8[var4 as usize] - var8[var15 as usize]) << 8) / (var13 - var14);
                        if var14 < 0 {
                            var16 -= var17 * var14;
                            var18 -= var14 * var19;
                            var14 = 0;
                        }
                        if var13 > self.m_cb_u {
                            var13 = self.m_cb_u;
                        }
                        var20 = var14;
                        while var13 >= var20 {
                            var54 = (var20) as usize;
                            if var16 < self.m_x[var54].m_d {
                                self.m_x[var54].m_e = var18;
                                self.m_x[var54].m_d = var16;
                            }
                            if var16 > self.m_x[var54].m_k {
                                self.m_x[var54].m_l = var18;
                                self.m_x[var54].m_k = var16;
                            }
                            var18 += var19;
                            var16 += var17;
                            var20 += 1;
                        }
                    }
                } else {
                    var16 = var7[var4 as usize] << 8;
                    var17 = ((var7[var15 as usize] - var7[var4 as usize]) << 8) / (var14 - var13);
                    var18 = var8[var4 as usize] << 8;
                    var19 = ((var8[var15 as usize] - var8[var4 as usize]) << 8) / (var14 - var13);
                    if var14 > self.m_cb_u {
                        var14 = self.m_cb_u;
                    }
                    if var13 < 0 {
                        var16 -= var13 * var17;
                        var18 -= var13 * var19;
                        var13 = 0;
                    }
                    var20 = var13;
                    while var14 >= var20 {
                        var54 = (var20) as usize;
                        if var16 > self.m_x[var54].m_k {
                            self.m_x[var54].m_k = var16;
                            self.m_x[var54].m_l = var18;
                        }
                        if var16 < self.m_x[var54].m_d {
                            self.m_x[var54].m_d = var16;
                            self.m_x[var54].m_e = var18;
                        }
                        var18 += var19;
                        var16 += var17;
                        var20 += 1;
                    }
                }
                var4 += 1;
            }
            if (self.m_nb_u - self.m_wb) > self.m_xb_u {
                self.m_xb_u = self.m_nb_u - self.m_wb;
            }
        } else {
            var12 = var3[0_usize] + self.m_nb_u;
            var13 = self.m_nb_u + var3[1_usize];
            var14 = self.m_nb_u + var3[2_usize];
            var15 = self.m_nb_u + var3[3_usize];
            var16 = var7[0_usize];
            var17 = var7[1_usize];
            var18 = var7[2_usize];
            var19 = var7[3_usize];
            var20 = var8[0_usize];
            var21 = var8[1_usize];
            var22 = var8[2_usize];
            var23 = var8[3_usize];
            var24 = (self.m_wb + self.m_nb_u) - 1;
            var25 = 0;
            var26 = 0;
            var27 = 0;
            var28 = 0;
            var29 = TRANSPARENT;
            var30 = -TRANSPARENT;
            if var15 != var12 {
                var26 = ((var19 - var16) << 8) / (var15 - var12);
                var28 = ((var23 - var20) << 8) / (var15 - var12);
                if var15 <= var12 {
                    var29 = var15;
                    var25 = var19 << 8;
                    var27 = var23 << 8;
                    var30 = var12;
                } else {
                    var30 = var15;
                    var25 = var16 << 8;
                    var29 = var12;
                    var27 = var20 << 8;
                }
                if var29 < 0 {
                    var27 -= var28 * var29;
                    var25 -= var29 * var26;
                    var29 = 0;
                }
                if var24 < var30 {
                    var30 = var24;
                }
            }
            var31 = 0;
            var32 = 0;
            var33 = 0;
            var34 = 0;
            var35 = TRANSPARENT;
            var36 = -TRANSPARENT;
            if var12 != var13 {
                var34 = ((var21 - var20) << 8) / (var13 - var12);
                if var13 <= var12 {
                    var35 = var13;
                    var33 = var21 << 8;
                    var36 = var12;
                    var31 = var17 << 8;
                } else {
                    var35 = var12;
                    var36 = var13;
                    var31 = var16 << 8;
                    var33 = var20 << 8;
                }
                var32 = ((var17 - var16) << 8) / (var13 - var12);
                if var24 < var36 {
                    var36 = var24;
                }
                if var35 < 0 {
                    var31 -= var35 * var32;
                    var33 -= var34 * var35;
                    var35 = 0;
                }
            }
            var37 = 0;
            var38 = 0;
            var39 = 0;
            var40 = 0;
            let mut var55: i32 = TRANSPARENT;
            let mut var42: i32 = -TRANSPARENT;
            if var14 != var13 {
                var40 = ((var22 - var21) << 8) / (var14 - var13);
                if var14 <= var13 {
                    var55 = var14;
                    var39 = var22 << 8;
                    var37 = var18 << 8;
                    var42 = var13;
                } else {
                    var55 = var13;
                    var39 = var21 << 8;
                    var42 = var14;
                    var37 = var17 << 8;
                }
                var38 = ((var18 - var17) << 8) / (var14 - var13);
                if var55 < 0 {
                    var39 -= var55 * var40;
                    var37 -= var38 * var55;
                    var55 = 0;
                }
                if var24 < var42 {
                    var42 = var24;
                }
            }
            let mut var43: i32 = 0;
            let mut var44: i32 = 0;
            let mut var45: i32 = 0;
            let mut var46: i32 = 0;
            let mut var47: i32 = TRANSPARENT;
            let mut var48: i32 = -TRANSPARENT;
            if var15 != var14 {
                var46 = ((var23 - var22) << 8) / (var15 - var14);
                if var14 >= var15 {
                    var48 = var14;
                    var45 = var23 << 8;
                    var43 = var19 << 8;
                    var47 = var15;
                } else {
                    var45 = var22 << 8;
                    var48 = var15;
                    var47 = var14;
                    var43 = var18 << 8;
                }
                var44 = ((var19 - var18) << 8) / (var15 - var14);
                if var47 < 0 {
                    var43 -= var47 * var44;
                    var45 -= var47 * var46;
                    var47 = 0;
                }
                if var24 < var48 {
                    var48 = var24;
                }
            }
            self.m_xb_u = var29;
            if self.m_xb_u > var35 {
                self.m_xb_u = var35;
            }
            if var55 < self.m_xb_u {
                self.m_xb_u = var55;
            }
            self.m_cb_u = var30;
            if self.m_xb_u > var47 {
                self.m_xb_u = var47;
            }
            if var36 > self.m_cb_u {
                self.m_cb_u = var36;
            }
            if var42 > self.m_cb_u {
                self.m_cb_u = var42;
            }
            if self.m_cb_u < var48 {
                self.m_cb_u = var48;
            }
            let mut var49: i32 = 0;
            var4 = self.m_xb_u;
            while self.m_cb_u > var4 {
                if (var4 >= var29) && (var30 > var4) {
                    var49 = var27;
                    var9 = var27;
                    var5 = var25;
                    var1 = var25;
                    var27 += var28;
                    var25 += var26;
                } else {
                    var5 = -655360;
                    var1 = 655360;
                }
                if (var35 <= var4) && (var36 > var4) {
                    if var31 < var1 {
                        var9 = var33;
                        var1 = var31;
                    }
                    if var5 < var31 {
                        var49 = var33;
                        var5 = var31;
                    }
                    var31 += var32;
                    var33 += var34;
                }
                if (var4 >= var55) && (var4 < var42) {
                    if var37 > var5 {
                        var5 = var37;
                        var49 = var39;
                    }
                    if var37 < var1 {
                        var1 = var37;
                        var9 = var39;
                    }
                    var37 += var38;
                    var39 += var40;
                }
                if (var47 <= var4) && (var48 > var4) {
                    if var43 > var5 {
                        var49 = var45;
                        var5 = var43;
                    }
                    if var43 < var1 {
                        var1 = var43;
                        var9 = var45;
                    }
                    var45 += var46;
                    var43 += var44;
                }
                let var50 = (var4) as usize;
                self.m_x[var50].m_e = var9;
                self.m_x[var50].m_d = var1;
                self.m_x[var50].m_k = var5;
                self.m_x[var50].m_l = var49;
                var4 += 1;
            }
            if (self.m_nb_u - self.m_wb) > self.m_xb_u {
                self.m_xb_u = self.m_nb_u - self.m_wb;
            }
        }
        if var10 == 5960
            && self.m_k_u
            && (self.m_cc < self.m_db)
            && (self.m_wb_u >= self.m_xb_u)
            && (self.m_cb_u > self.m_wb_u)
        {
            var52 = (self.m_wb_u) as usize;
            if (self.m_j >= (self.m_x[var52].m_d >> 8))
                && (self.m_j <= (self.m_x[var52].m_k >> 8))
                && (self.m_x[var52].m_k >= self.m_x[var52].m_d)
                && !var6.borrow().m_db
                && (var6.borrow().m_zb[var2 as usize] == 0)
            {
                self.m_ab_u[(self.m_cc) as usize] = Some(var6.clone());
                self.m_qb[(self.m_cc) as usize] = var2;
                self.m_cc += 1;
            }
        }
    }

    /// `setFrustum(int, Polygon[], int)` (Scene.java:1370): the polygons from `var1` to `var4` sorted by depth, far
    /// first, by the client's quicksort.
    fn sort_polygons(&mut self, var1: i32, var4: i32) {
        if var4 > var1 {
            let mut var5: i32 = var1 - 1;
            let mut var6: i32 = var4 + 1;
            let var7: i32 = (var4 + var1) / 2;
            let var8 = self.polygons[var7 as usize];
            self.polygons.swap(var7 as usize, var1 as usize);
            let var9: i32 = self.pool[var8].m_t;
            while var6 > var5 {
                loop {
                    var5 += 1;
                    if self.pool[self.polygons[var5 as usize]].m_t <= var9 {
                        break;
                    }
                }
                loop {
                    var6 -= 1;
                    if var9 <= self.pool[self.polygons[var6 as usize]].m_t {
                        break;
                    }
                }
                if var6 > var5 {
                    self.polygons.swap(var5 as usize, var6 as usize);
                }
            }
            self.sort_polygons(var1, var6);
            self.sort_polygons(var6 + 1, var4);
        }
    }

    /// `setFrustum(int, Polygon[], int, byte)` (Scene.java:1407): the polygon at `var1` moved past those in front of
    /// it up to `var3`, or the one at `var3` back past those behind it; whether either moved.
    fn order_pair(&mut self, mut var1: i32, mut var3: i32) -> bool {
        loop {
            let var6 = self.polygons[var1 as usize];
            let mut var7: i32 = var1 + 1;
            while var3 >= var7 {
                let var8 = self.polygons[var7 as usize];
                if !self.polygon_hit2(var6, var8) {
                    break;
                }
                self.polygons[var1 as usize] = var8;
                var1 = var7;
                self.polygons[var7 as usize] = var6;
                if var3 == var7 {
                    self.m_eb = var7 - 1;
                    self.m_e = var7;
                    return true;
                }
                var7 += 1;
            }
            let var11 = self.polygons[var3 as usize];
            let mut var12: i32 = var3 - 1;
            while var12 >= var1 {
                let var9 = self.polygons[var12 as usize];
                if !self.polygon_hit2(var9, var11) {
                    break;
                }
                self.polygons[var3 as usize] = var9;
                self.polygons[var12 as usize] = var11;
                var3 = var12;
                if var12 == var1 {
                    self.m_eb = var12;
                    self.m_e = var12 + 1;
                    return true;
                }
                var12 -= 1;
            }
            if (var1 + 1) >= var3 {
                self.m_eb = var3;
                self.m_e = var1;
                return false;
            }
            if !self.order_pair(var1 + 1, var3) {
                self.m_e = var1;
                return false;
            }
            var3 = self.m_eb;
        }
    }

    /// `setFrustum(int[], int[], int[], int[], int)` (Scene.java:1465): whether two outlines on screen overlap.
    fn outlines_overlap(&self, var1: &[i32], var2: &[i32], var3: &[i32], var4: &[i32], var5: i32) -> bool {
        let var6: i32 = var3.len() as i32;
        let var7: i32 = var1.len() as i32;
        let mut var16: i8 = 0;
        let mut var8: i32 = 0;
        let mut var18: i32 = var2[0_usize];
        let mut var20: i32 = var18;
        let mut var10: i32 = 0;
        let mut var22: i32;
        var22 = 1;
        while var6 > var22 {
            if var2[var22 as usize] >= var18 {
                if var2[var22 as usize] > var20 {
                    var20 = var2[var22 as usize];
                }
            } else {
                var8 = var22;
                var18 = var2[var22 as usize];
            }
            var22 += 1;
        }
        let mut var19: i32 = var4[0_usize];
        let mut var21: i32 = var19;
        var22 = var5;
        while var7 > var22 {
            if var4[var22 as usize] >= var19 {
                if var21 < var4[var22 as usize] {
                    var21 = var4[var22 as usize];
                }
            } else {
                var19 = var4[var22 as usize];
                var10 = var22;
            }
            var22 += 1;
        }
        if var19 < var20 {
            if var21 <= var18 {
                false
            } else {
                let mut var9: i32;
                let mut var11: i32;
                let mut var12: i32;
                let mut var13: i32;
                let mut var14: i32;
                let mut var15: i32;
                let var17: bool;
                if var4[var10 as usize] > var2[var8 as usize] {
                    var9 = var8;
                    while var2[var8 as usize] < var4[var10 as usize] {
                        var8 = (var8 - (1 - var6)) % var6;
                    }
                    while var2[var9 as usize] < var4[var10 as usize] {
                        var9 = (1 + var9) % var6;
                    }
                    var12 = self.boolean_combinatoric3(
                        var2[((var8 + 1) % var6) as usize],
                        var4[var10 as usize],
                        var2[var8 as usize],
                        var3[var8 as usize],
                        var3[((1 + var8) % var6) as usize],
                    );
                    var13 = self.boolean_combinatoric3(
                        var2[((var6 + (var9 - 1)) % var6) as usize],
                        var4[var10 as usize],
                        var2[var9 as usize],
                        var3[var9 as usize],
                        var3[(((var6 - 1) + var9) % var6) as usize],
                    );
                    var14 = var1[var10 as usize];
                    var17 = (var12 < var14) || (var13 < var14);
                    if self.boolean_combinatoric2(var14, var17, var12, var13) {
                        return true;
                    }
                    var11 = (var10 + 1) % var7;
                    var10 = ((var10 + var7) - 1) % var7;
                    if var8 == var9 {
                        var16 = 1;
                    }
                } else {
                    var11 = var10;
                    while var2[var8 as usize] > var4[var10 as usize] {
                        var10 = ((var10 + var7) - 1) % var7;
                    }
                    var12 = var3[var8 as usize];
                    while var2[var8 as usize] > var4[var11 as usize] {
                        var11 = (var11 + 1) % var7;
                    }
                    var14 = self.boolean_combinatoric3(
                        var4[((var10 + 1) % var7) as usize],
                        var2[var8 as usize],
                        var4[var10 as usize],
                        var1[var10 as usize],
                        var1[((var10 + 1) % var7) as usize],
                    );
                    var15 = self.boolean_combinatoric3(
                        var4[((var7 + (var11 - 1)) % var7) as usize],
                        var2[var8 as usize],
                        var4[var11 as usize],
                        var1[var11 as usize],
                        var1[(((var11 - 1) + var7) % var7) as usize],
                    );
                    var17 = (var12 < var14) || (var12 < var15);
                    if self.boolean_combinatoric2(var12, !var17, var14, var15) {
                        return true;
                    }
                    var9 = (1 + var8) % var6;
                    var8 = (var6 + (var8 - 1)) % var6;
                    if var10 == var11 {
                        var16 = 2;
                    }
                }
                while var16 == 0 {
                    if var2[var8 as usize] >= var2[var9 as usize] {
                        if var2[var9 as usize] >= var4[var10 as usize] {
                            if var4[var10 as usize] >= var4[var11 as usize] {
                                var12 = self.boolean_combinatoric3(
                                    var2[((var8 + 1) % var6) as usize],
                                    var4[var11 as usize],
                                    var2[var8 as usize],
                                    var3[var8 as usize],
                                    var3[((1 + var8) % var6) as usize],
                                );
                                var13 = self.boolean_combinatoric3(
                                    var2[(((var9 - 1) + var6) % var6) as usize],
                                    var4[var11 as usize],
                                    var2[var9 as usize],
                                    var3[var9 as usize],
                                    var3[((var6 + (var9 - 1)) % var6) as usize],
                                );
                                var14 = self.boolean_combinatoric3(
                                    var4[((1 + var10) % var7) as usize],
                                    var4[var11 as usize],
                                    var4[var10 as usize],
                                    var1[var10 as usize],
                                    var1[((var10 + 1) % var7) as usize],
                                );
                                var15 = var1[var11 as usize];
                                if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                                    return true;
                                }
                                var11 = (1 + var11) % var7;
                                if var11 == var10 {
                                    var16 = 2;
                                }
                            } else {
                                var12 = self.boolean_combinatoric3(
                                    var2[((var8 + 1) % var6) as usize],
                                    var4[var10 as usize],
                                    var2[var8 as usize],
                                    var3[var8 as usize],
                                    var3[((1 + var8) % var6) as usize],
                                );
                                var13 = self.boolean_combinatoric3(
                                    var2[(((var9 + var6) - 1) % var6) as usize],
                                    var4[var10 as usize],
                                    var2[var9 as usize],
                                    var3[var9 as usize],
                                    var3[(((var6 - 1) + var9) % var6) as usize],
                                );
                                var14 = var1[var10 as usize];
                                var15 = self.boolean_combinatoric3(
                                    var4[((var7 + (var11 - 1)) % var7) as usize],
                                    var4[var10 as usize],
                                    var4[var11 as usize],
                                    var1[var11 as usize],
                                    var1[(((var11 - 1) + var7) % var7) as usize],
                                );
                                if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                                    return true;
                                }
                                var10 = ((var10 - 1) + var7) % var7;
                                if var11 == var10 {
                                    var16 = 2;
                                }
                            }
                        } else if var2[var9 as usize] < var4[var11 as usize] {
                            var12 = self.boolean_combinatoric3(
                                var2[((var8 + 1) % var6) as usize],
                                var2[var9 as usize],
                                var2[var8 as usize],
                                var3[var8 as usize],
                                var3[((1 + var8) % var6) as usize],
                            );
                            var13 = var3[var9 as usize];
                            var14 = self.boolean_combinatoric3(
                                var4[((var10 + 1) % var7) as usize],
                                var2[var9 as usize],
                                var4[var10 as usize],
                                var1[var10 as usize],
                                var1[((1 + var10) % var7) as usize],
                            );
                            var15 = self.boolean_combinatoric3(
                                var4[(((var11 - 1) + var7) % var7) as usize],
                                var2[var9 as usize],
                                var4[var11 as usize],
                                var1[var11 as usize],
                                var1[((var11 - (1 - var7)) % var7) as usize],
                            );
                            if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                                return true;
                            }
                            var9 = (var9 + 1) % var6;
                            if var8 == var9 {
                                var16 = 1;
                            }
                        } else {
                            var12 = self.boolean_combinatoric3(
                                var2[((var8 + 1) % var6) as usize],
                                var4[var11 as usize],
                                var2[var8 as usize],
                                var3[var8 as usize],
                                var3[((var8 + 1) % var6) as usize],
                            );
                            var13 = self.boolean_combinatoric3(
                                var2[(((var6 + var9) - 1) % var6) as usize],
                                var4[var11 as usize],
                                var2[var9 as usize],
                                var3[var9 as usize],
                                var3[(((var6 - 1) + var9) % var6) as usize],
                            );
                            var14 = self.boolean_combinatoric3(
                                var4[((var10 + 1) % var7) as usize],
                                var4[var11 as usize],
                                var4[var10 as usize],
                                var1[var10 as usize],
                                var1[((var10 + 1) % var7) as usize],
                            );
                            var15 = var1[var11 as usize];
                            if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                                return true;
                            }
                            var11 = (var11 + 1) % var7;
                            if var10 == var11 {
                                var16 = 2;
                            }
                        }
                    } else if var4[var10 as usize] > var2[var8 as usize] {
                        if var2[var8 as usize] >= var4[var11 as usize] {
                            var12 = self.boolean_combinatoric3(
                                var2[((1 + var8) % var6) as usize],
                                var4[var11 as usize],
                                var2[var8 as usize],
                                var3[var8 as usize],
                                var3[((1 + var8) % var6) as usize],
                            );
                            var13 = self.boolean_combinatoric3(
                                var2[((var6 + (var9 - 1)) % var6) as usize],
                                var4[var11 as usize],
                                var2[var9 as usize],
                                var3[var9 as usize],
                                var3[((var6 + (var9 - 1)) % var6) as usize],
                            );
                            var14 = self.boolean_combinatoric3(
                                var4[((var10 + 1) % var7) as usize],
                                var4[var11 as usize],
                                var4[var10 as usize],
                                var1[var10 as usize],
                                var1[((1 + var10) % var7) as usize],
                            );
                            var15 = var1[var11 as usize];
                            if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                                return true;
                            }
                            var11 = (1 + var11) % var7;
                            if var10 == var11 {
                                var16 = 2;
                            }
                        } else {
                            var12 = var3[var8 as usize];
                            var13 = self.boolean_combinatoric3(
                                var2[((var9 + (var6 - 1)) % var6) as usize],
                                var2[var8 as usize],
                                var2[var9 as usize],
                                var3[var9 as usize],
                                var3[(((var9 + var6) - 1) % var6) as usize],
                            );
                            var14 = self.boolean_combinatoric3(
                                var4[((1 + var10) % var7) as usize],
                                var2[var8 as usize],
                                var4[var10 as usize],
                                var1[var10 as usize],
                                var1[((1 + var10) % var7) as usize],
                            );
                            var15 = self.boolean_combinatoric3(
                                var4[(((var7 - 1) + var11) % var7) as usize],
                                var2[var8 as usize],
                                var4[var11 as usize],
                                var1[var11 as usize],
                                var1[((var7 + (var11 - 1)) % var7) as usize],
                            );
                            if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                                return true;
                            }
                            var8 = (var6 + (var8 - 1)) % var6;
                            if var8 == var9 {
                                var16 = 1;
                            }
                        }
                    } else if var4[var10 as usize] < var4[var11 as usize] {
                        var12 = self.boolean_combinatoric3(
                            var2[((1 + var8) % var6) as usize],
                            var4[var10 as usize],
                            var2[var8 as usize],
                            var3[var8 as usize],
                            var3[((1 + var8) % var6) as usize],
                        );
                        var13 = self.boolean_combinatoric3(
                            var2[((var6 + (var9 - 1)) % var6) as usize],
                            var4[var10 as usize],
                            var2[var9 as usize],
                            var3[var9 as usize],
                            var3[(((var6 - 1) + var9) % var6) as usize],
                        );
                        var14 = var1[var10 as usize];
                        var15 = self.boolean_combinatoric3(
                            var4[((var7 + (var11 - 1)) % var7) as usize],
                            var4[var10 as usize],
                            var4[var11 as usize],
                            var1[var11 as usize],
                            var1[(((var7 + var11) - 1) % var7) as usize],
                        );
                        if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                            return true;
                        }
                        var10 = ((var7 + var10) - 1) % var7;
                        if var11 == var10 {
                            var16 = 2;
                        }
                    } else {
                        var12 = self.boolean_combinatoric3(
                            var2[((var8 + 1) % var6) as usize],
                            var4[var11 as usize],
                            var2[var8 as usize],
                            var3[var8 as usize],
                            var3[((var8 + 1) % var6) as usize],
                        );
                        var13 = self.boolean_combinatoric3(
                            var2[(((var9 + var6) - 1) % var6) as usize],
                            var4[var11 as usize],
                            var2[var9 as usize],
                            var3[var9 as usize],
                            var3[((var6 + (var9 - 1)) % var6) as usize],
                        );
                        var14 = self.boolean_combinatoric3(
                            var4[((var10 + 1) % var7) as usize],
                            var4[var11 as usize],
                            var4[var10 as usize],
                            var1[var10 as usize],
                            var1[((1 + var10) % var7) as usize],
                        );
                        var15 = var1[var11 as usize];
                        if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                            return true;
                        }
                        var11 = (var11 + 1) % var7;
                        if var10 == var11 {
                            var16 = 2;
                        }
                    }
                }
                while var16 == 1 {
                    if !var2[var8 as usize] <= !var4[var10 as usize] {
                        if var4[var10 as usize] < var4[var11 as usize] {
                            var12 = self.boolean_combinatoric3(
                                var2[((1 + var8) % var6) as usize],
                                var4[var10 as usize],
                                var2[var8 as usize],
                                var3[var8 as usize],
                                var3[((var8 + 1) % var6) as usize],
                            );
                            var13 = self.boolean_combinatoric3(
                                var2[(((var9 - 1) + var6) % var6) as usize],
                                var4[var10 as usize],
                                var2[var9 as usize],
                                var3[var9 as usize],
                                var3[(((var9 - 1) + var6) % var6) as usize],
                            );
                            var14 = var1[var10 as usize];
                            var15 = self.boolean_combinatoric3(
                                var4[(((var11 - 1) + var7) % var7) as usize],
                                var4[var10 as usize],
                                var4[var11 as usize],
                                var1[var11 as usize],
                                var1[((var11 + (var7 - 1)) % var7) as usize],
                            );
                            if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                                return true;
                            }
                            var10 = (var10 + (var7 - 1)) % var7;
                            if var10 == var11 {
                                var16 = 0;
                            }
                        } else {
                            var12 = self.boolean_combinatoric3(
                                var2[((1 + var8) % var6) as usize],
                                var4[var11 as usize],
                                var2[var8 as usize],
                                var3[var8 as usize],
                                var3[((1 + var8) % var6) as usize],
                            );
                            var13 = self.boolean_combinatoric3(
                                var2[(((var6 + var9) - 1) % var6) as usize],
                                var4[var11 as usize],
                                var2[var9 as usize],
                                var3[var9 as usize],
                                var3[((var9 + (var6 - 1)) % var6) as usize],
                            );
                            var14 = self.boolean_combinatoric3(
                                var4[((var10 + 1) % var7) as usize],
                                var4[var11 as usize],
                                var4[var10 as usize],
                                var1[var10 as usize],
                                var1[((1 + var10) % var7) as usize],
                            );
                            var15 = var1[var11 as usize];
                            if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                                return true;
                            }
                            var11 = (1 + var11) % var7;
                            if var10 == var11 {
                                var16 = 0;
                            }
                        }
                    } else {
                        if var4[var11 as usize] > var2[var8 as usize] {
                            var12 = var3[var8 as usize];
                            var14 = self.boolean_combinatoric3(
                                var4[((var10 + 1) % var7) as usize],
                                var2[var8 as usize],
                                var4[var10 as usize],
                                var1[var10 as usize],
                                var1[((1 + var10) % var7) as usize],
                            );
                            var15 = self.boolean_combinatoric3(
                                var4[(((var11 - 1) + var7) % var7) as usize],
                                var2[var8 as usize],
                                var4[var11 as usize],
                                var1[var11 as usize],
                                var1[((var7 + (var11 - 1)) % var7) as usize],
                            );
                            if !self.boolean_combinatoric2(var12, !var17, var14, var15) {
                                return false;
                            }
                            return true;
                        }
                        var12 = self.boolean_combinatoric3(
                            var2[((1 + var8) % var6) as usize],
                            var4[var11 as usize],
                            var2[var8 as usize],
                            var3[var8 as usize],
                            var3[((1 + var8) % var6) as usize],
                        );
                        var13 = self.boolean_combinatoric3(
                            var2[(((var9 + var6) - 1) % var6) as usize],
                            var4[var11 as usize],
                            var2[var9 as usize],
                            var3[var9 as usize],
                            var3[(((var9 + var6) - 1) % var6) as usize],
                        );
                        var14 = self.boolean_combinatoric3(
                            var4[((1 + var10) % var7) as usize],
                            var4[var11 as usize],
                            var4[var10 as usize],
                            var1[var10 as usize],
                            var1[((1 + var10) % var7) as usize],
                        );
                        var15 = var1[var11 as usize];
                        if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                            return true;
                        }
                        var11 = (1 + var11) % var7;
                        if var10 == var11 {
                            var16 = 0;
                        }
                    }
                }
                while var16 == 2 {
                    if var4[var10 as usize] < var2[var8 as usize] {
                        if var4[var10 as usize] < var2[var9 as usize] {
                            var12 = self.boolean_combinatoric3(
                                var2[((var8 + 1) % var6) as usize],
                                var4[var10 as usize],
                                var2[var8 as usize],
                                var3[var8 as usize],
                                var3[((var8 + 1) % var6) as usize],
                            );
                            var13 = self.boolean_combinatoric3(
                                var2[(((var9 - 1) + var6) % var6) as usize],
                                var4[var10 as usize],
                                var2[var9 as usize],
                                var3[var9 as usize],
                                var3[(((var6 - 1) + var9) % var6) as usize],
                            );
                            var14 = var1[var10 as usize];
                            if !self.boolean_combinatoric2(var14, var17, var12, var13) {
                                return false;
                            }
                            return true;
                        }
                        var12 = self.boolean_combinatoric3(
                            var2[((1 + var8) % var6) as usize],
                            var2[var9 as usize],
                            var2[var8 as usize],
                            var3[var8 as usize],
                            var3[((1 + var8) % var6) as usize],
                        );
                        var13 = var3[var9 as usize];
                        var14 = self.boolean_combinatoric3(
                            var4[((1 + var10) % var7) as usize],
                            var2[var9 as usize],
                            var4[var10 as usize],
                            var1[var10 as usize],
                            var1[((var10 + 1) % var7) as usize],
                        );
                        var15 = self.boolean_combinatoric3(
                            var4[(((var11 - 1) + var7) % var7) as usize],
                            var2[var9 as usize],
                            var4[var11 as usize],
                            var1[var11 as usize],
                            var1[(((var11 + var7) - 1) % var7) as usize],
                        );
                        if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                            return true;
                        }
                        var9 = (1 + var9) % var6;
                        if var8 == var9 {
                            var16 = 0;
                        }
                    } else if var2[var8 as usize] >= var2[var9 as usize] {
                        var12 = self.boolean_combinatoric3(
                            var2[((var8 + 1) % var6) as usize],
                            var2[var9 as usize],
                            var2[var8 as usize],
                            var3[var8 as usize],
                            var3[((1 + var8) % var6) as usize],
                        );
                        var13 = var3[var9 as usize];
                        var14 = self.boolean_combinatoric3(
                            var4[((1 + var10) % var7) as usize],
                            var2[var9 as usize],
                            var4[var10 as usize],
                            var1[var10 as usize],
                            var1[((1 + var10) % var7) as usize],
                        );
                        var15 = self.boolean_combinatoric3(
                            var4[((var11 - (1 - var7)) % var7) as usize],
                            var2[var9 as usize],
                            var4[var11 as usize],
                            var1[var11 as usize],
                            var1[(((var11 + var7) - 1) % var7) as usize],
                        );
                        if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                            return true;
                        }
                        var9 = (1 + var9) % var6;
                        if var8 == var9 {
                            var16 = 0;
                        }
                    } else {
                        var12 = var3[var8 as usize];
                        var13 = self.boolean_combinatoric3(
                            var2[(((var9 + var6) - 1) % var6) as usize],
                            var2[var8 as usize],
                            var2[var9 as usize],
                            var3[var9 as usize],
                            var3[(((var6 + var9) - 1) % var6) as usize],
                        );
                        var14 = self.boolean_combinatoric3(
                            var4[((var10 + 1) % var7) as usize],
                            var2[var8 as usize],
                            var4[var10 as usize],
                            var1[var10 as usize],
                            var1[((var10 + 1) % var7) as usize],
                        );
                        var15 = self.boolean_combinatoric3(
                            var4[((var11 + (var7 - 1)) % var7) as usize],
                            var2[var8 as usize],
                            var4[var11 as usize],
                            var1[var11 as usize],
                            var1[(((var7 + var11) - 1) % var7) as usize],
                        );
                        if self.boolean_combinatoric(var17, var13, var15, var12, var14) {
                            return true;
                        }
                        var8 = ((var6 + var8) - 1) % var6;
                        if var9 == var8 {
                            var16 = 0;
                        }
                    }
                }
                if var4[var10 as usize] <= var2[var8 as usize] {
                    var12 = self.boolean_combinatoric3(
                        var2[((1 + var8) % var6) as usize],
                        var4[var10 as usize],
                        var2[var8 as usize],
                        var3[var8 as usize],
                        var3[((var8 + 1) % var6) as usize],
                    );
                    var13 = self.boolean_combinatoric3(
                        var2[(((var9 - 1) + var6) % var6) as usize],
                        var4[var10 as usize],
                        var2[var9 as usize],
                        var3[var9 as usize],
                        var3[((var6 + (var9 - 1)) % var6) as usize],
                    );
                    var14 = var1[var10 as usize];
                    self.boolean_combinatoric2(var14, var17, var12, var13)
                } else {
                    var12 = var3[var8 as usize];
                    var14 = self.boolean_combinatoric3(
                        var4[((1 + var10) % var7) as usize],
                        var2[var8 as usize],
                        var4[var10 as usize],
                        var1[var10 as usize],
                        var1[((var10 + 1) % var7) as usize],
                    );
                    var15 = self.boolean_combinatoric3(
                        var4[((var7 + (var11 - 1)) % var7) as usize],
                        var2[var8 as usize],
                        var4[var11 as usize],
                        var1[var11 as usize],
                        var1[(((var7 - 1) + var11) % var7) as usize],
                    );
                    self.boolean_combinatoric2(var12, !var17, var14, var15)
                }
            }
        } else {
            false
        }
    }

    /// `setFrustum(int[], RSModel, ..)` (Scene.java:2075): a polygon (`var1`, `var6` and `var7` its corners' camera
    /// coordinates, `var4` their count) filled with texture `var5`, or the gradient of its colour where it is negative,
    /// over the rows `scanlines` made.
    fn draw_polygon(
        &mut self,
        var1: &[i32],
        model: &ModelRef,
        var3: i32,
        mut var4: i32,
        mut var5: i32,
        var6: &[i32],
        var7: &[i32],
        mut var8: i32,
        mut var9: i32,
    ) {
        let (model_kb, model_cb) = {
            let m = model.borrow();
            (m.m_kb_u, m.m_cb)
        };
        if var5 != -2 {
            let mut var10: i32;
            let mut var11: i32;
            let mut var12: i32;
            let mut var13: i32;
            let mut var14: i32;
            let mut var15: i32;
            let mut var16: i32;
            let mut var17: i32;
            let mut var18: i32;
            let mut var19: i32;
            if var5 >= 0 {
                if var5 >= self.m_cb {
                    var5 = 0;
                }
                self.use_texture(var5, true);
                var10 = var7[0_usize];
                var11 = var1[0_usize];
                var12 = var6[0_usize];
                var13 = var10 - var7[1_usize];
                var14 = var11 - var1[1_usize];
                var4 -= 1;
                var15 = var12 - var6[1_usize];
                var16 = var7[var4 as usize] - var10;
                var17 = var1[var4 as usize] - var11;
                var18 = var6[var4 as usize] - var12;
                let mut var20: i32;
                let mut var21: i32;
                let mut var22: i32;
                let mut var23: i32;
                let mut var24: i32;
                let mut var25: i32;
                let mut var26: i32;
                let mut var27: i32;
                let mut var28: i32;
                let mut var29: i32;
                let mut var30: i32;
                let var31: i32;
                let mut var32: i32;
                let mut var33: i32;
                let mut var34: i32;
                let mut var35: usize;
                let mut var36: i32;
                let mut var37: i32;
                let mut var38: i32;
                let mut var39: i32;
                if self.m_hb_u[var5 as usize] == 1 {
                    var19 = (var11 * var16 - var17 * var10) << 12;
                    var20 = (var17 * var12 - var18 * var11) << ((4 - self.rot1024_vp_src) + 5 + 7);
                    var21 = (var18 * var10 - var16 * var12) << ((7 - self.rot1024_vp_src) + 5);
                    var22 = (var11 * var13 - var10 * var14) << 12;
                    var23 = (var14 * var12 - var15 * var11) << ((5 - self.rot1024_vp_src) + 11);
                    var24 = (var10 * var15 - var12 * var13) << (7 + (5 - self.rot1024_vp_src));
                    var25 = (var16 * var14 - var17 * var13) << 5;
                    var26 = (var15 * var17 - var14 * var18) << (4 + (5 - self.rot1024_vp_src));
                    var27 = (var13 * var18 - var15 * var16) >> (self.rot1024_vp_src - 5);
                    var28 = var20 >> 4;
                    var29 = var23 >> 4;
                    var30 = var26 >> 4;
                    if self.ortho_scale != 0 {
                        var20 = (((var17 as i64) << 24) / i64::from(self.ortho_scale)) as i32;
                        var21 = (-((var16 as i64) << 20) / i64::from(self.ortho_scale)) as i32;
                        var23 = (((var14 as i64) << 24) / i64::from(self.ortho_scale)) as i32;
                        var24 = (-((var13 as i64) << 20) / i64::from(self.ortho_scale)) as i32;
                        var26 = 0;
                        var27 = 0;
                        var28 = var20 >> 4;
                        var29 = var23 >> 4;
                        var30 = 0;
                    }
                    var31 = self.m_xb_u - self.m_nb_u;
                    var32 = self.m_vb;
                    var33 = var32 * self.m_xb_u + self.m_zb_u;
                    var22 += var31 * var24;
                    var34 = 1;
                    var25 += var27 * var31;
                    var19 += var21 * var31;
                    if self.m_f {
                        if (self.m_xb_u & 1) == 1 {
                            var22 += var24;
                            var33 += var32;
                            var19 += var21;
                            var25 += var27;
                            self.m_xb_u += 1;
                        }
                        var27 <<= 1;
                        var24 <<= 1;
                        var34 = 2;
                        var21 <<= 1;
                        var32 <<= 1;
                    }
                    if !model_kb {
                        if self.m_s_u[var5 as usize] {
                            var9 = self.m_xb_u;
                            while var9 < self.m_cb_u {
                                var35 = (var9) as usize;
                                var8 = self.m_x[var35].m_d >> 8;
                                var36 = self.m_x[var35].m_k >> 8;
                                var37 = var36 - var8;
                                if var37 <= 0 {
                                    var22 += var24;
                                    var19 += var21;
                                    var33 += var32;
                                    var25 += var27;
                                } else {
                                    var38 = self.m_x[var35].m_e;
                                    var39 = (self.m_x[var35].m_l - var38) / var37;
                                    if -self.m_a_u > var8 {
                                        var38 += (-var8 - self.m_a_u) * var39;
                                        var8 = -self.m_a_u;
                                        var37 = var36 - var8;
                                    }
                                    if var36 > self.m_a_u {
                                        var36 = self.m_a_u;
                                        var37 = var36 - var8;
                                    }
                                    shader::textured128_masked(
                                        var23,
                                        10,
                                        0,
                                        0,
                                        &mut self.graphics.pixel_data,
                                        var25 + var8 * var30,
                                        var38,
                                        var8 * var28 + var19,
                                        var22 + var8 * var29,
                                        var8 + var33,
                                        var26,
                                        var39,
                                        0,
                                        var20,
                                        self.resource_database[var5 as usize].as_deref().expect("a texture in use"),
                                        var37,
                                    );
                                    var33 += var32;
                                    var22 += var24;
                                    var25 += var27;
                                    var19 += var21;
                                }
                                var9 += var34;
                            }
                        } else {
                            var9 = self.m_xb_u;
                            while var9 < self.m_cb_u {
                                var35 = (var9) as usize;
                                var8 = self.m_x[var35].m_d >> 8;
                                var36 = self.m_x[var35].m_k >> 8;
                                var37 = var36 - var8;
                                if var37 <= 0 {
                                    var25 += var27;
                                    var19 += var21;
                                    var33 += var32;
                                    var22 += var24;
                                } else {
                                    var38 = self.m_x[var35].m_e;
                                    var39 = (self.m_x[var35].m_l - var38) / var37;
                                    if var8 < -self.m_a_u {
                                        var38 += (-self.m_a_u - var8) * var39;
                                        var8 = -self.m_a_u;
                                        var37 = var36 - var8;
                                    }
                                    if self.m_a_u < var36 {
                                        var36 = self.m_a_u;
                                        var37 = var36 - var8;
                                    }
                                    shader::textured128(
                                        var22 + var29 * var8,
                                        var20,
                                        50,
                                        var25 + var8 * var30,
                                        var38,
                                        var39 << 2,
                                        self.resource_database[var5 as usize].as_deref().expect("a texture in use"),
                                        var8 + var33,
                                        var8 * var28 + var19,
                                        var26,
                                        0,
                                        0,
                                        &mut self.graphics.pixel_data,
                                        var23,
                                        var37,
                                    );
                                    var19 += var21;
                                    var25 += var27;
                                    var33 += var32;
                                    var22 += var24;
                                }
                                var9 += var34;
                            }
                        }
                    } else {
                        var9 = self.m_xb_u;
                        while var9 < self.m_cb_u {
                            var35 = (var9) as usize;
                            var8 = self.m_x[var35].m_d >> 8;
                            var36 = self.m_x[var35].m_k >> 8;
                            var37 = var36 - var8;
                            if var37 > 0 {
                                var38 = self.m_x[var35].m_e;
                                var39 = (self.m_x[var35].m_l - var38) / var37;
                                if -self.m_a_u > var8 {
                                    var38 += var39 * (-var8 - self.m_a_u);
                                    var8 = -self.m_a_u;
                                    var37 = var36 - var8;
                                }
                                if var36 > self.m_a_u {
                                    var36 = self.m_a_u;
                                    var37 = var36 - var8;
                                }
                                shader::textured128_translucent(
                                    var33 + var8,
                                    var22 + var8 * var29,
                                    var19 + var8 * var28,
                                    0,
                                    var38,
                                    var23,
                                    0,
                                    var25 + var8 * var30,
                                    var20,
                                    var39 << 2,
                                    self.resource_database[var5 as usize].as_deref().expect("a texture in use"),
                                    var37,
                                    var26,
                                    &mut self.graphics.pixel_data,
                                    119,
                                );
                                var33 += var32;
                                var22 += var24;
                                var19 += var21;
                                var25 += var27;
                            } else {
                                var33 += var32;
                                var25 += var27;
                                var19 += var21;
                                var22 += var24;
                            }
                            var9 += var34;
                        }
                    }
                } else {
                    var19 = (var16 * var11 - var10 * var17) << 11;
                    var20 = (var12 * var17 - var18 * var11) << (4 + 6 + (5 - self.rot1024_vp_src));
                    var21 = (var18 * var10 - var16 * var12) << (11 - self.rot1024_vp_src);
                    var22 = (var11 * var13 - var14 * var10) << 11;
                    var23 = (var12 * var14 - var11 * var15) << ((4 - self.rot1024_vp_src) + 11);
                    var24 = (var15 * var10 - var12 * var13) << (11 - self.rot1024_vp_src);
                    var25 = (var16 * var14 - var17 * var13) << 5;
                    var26 = (var17 * var15 - var14 * var18) << (4 + (5 - self.rot1024_vp_src));
                    var27 = (var18 * var13 - var16 * var15) >> (self.rot1024_vp_src - 5);
                    var28 = var20 >> 4;
                    var29 = var23 >> 4;
                    var30 = var26 >> 4;
                    if self.ortho_scale != 0 {
                        var20 = (((var17 as i64) << 23) / i64::from(self.ortho_scale)) as i32;
                        var21 = (-((var16 as i64) << 19) / i64::from(self.ortho_scale)) as i32;
                        var23 = (((var14 as i64) << 23) / i64::from(self.ortho_scale)) as i32;
                        var24 = (-((var13 as i64) << 19) / i64::from(self.ortho_scale)) as i32;
                        var26 = 0;
                        var27 = 0;
                        var28 = var20 >> 4;
                        var29 = var23 >> 4;
                        var30 = 0;
                    }
                    var31 = self.m_xb_u - self.m_nb_u;
                    var32 = self.m_vb;
                    var33 = var32 * self.m_xb_u + self.m_zb_u;
                    var22 += var31 * var24;
                    var34 = 1;
                    var19 += var31 * var21;
                    var25 += var27 * var31;
                    if self.m_f {
                        if (1 & self.m_xb_u) == 1 {
                            var22 += var24;
                            var25 += var27;
                            var19 += var21;
                            self.m_xb_u += 1;
                            var33 += var32;
                        }
                        var21 <<= 1;
                        var32 <<= 1;
                        var27 <<= 1;
                        var34 = 2;
                        var24 <<= 1;
                    }
                    if model_kb {
                        var9 = self.m_xb_u;
                        while self.m_cb_u > var9 {
                            var35 = (var9) as usize;
                            var8 = self.m_x[var35].m_d >> 8;
                            var36 = self.m_x[var35].m_k >> 8;
                            var37 = var36 - var8;
                            if var37 <= 0 {
                                var22 += var24;
                                var25 += var27;
                                var33 += var32;
                                var19 += var21;
                            } else {
                                var38 = self.m_x[var35].m_e;
                                var39 = (self.m_x[var35].m_l - var38) / var37;
                                if var8 < -self.m_a_u {
                                    var38 += var39 * (-self.m_a_u - var8);
                                    var8 = -self.m_a_u;
                                    var37 = var36 - var8;
                                }
                                if var36 > self.m_a_u {
                                    var36 = self.m_a_u;
                                    var37 = var36 - var8;
                                }
                                shader::textured64_translucent(
                                    &mut self.graphics.pixel_data,
                                    var23,
                                    var26,
                                    var8 * var30 + var25,
                                    var39,
                                    var38,
                                    var8 + var33,
                                    var37,
                                    var28 * var8 + var19,
                                    0,
                                    self.resource_database[var5 as usize].as_deref().expect("a texture in use"),
                                    false,
                                    var20,
                                    var8 * var29 + var22,
                                    0,
                                );
                                var33 += var32;
                                var25 += var27;
                                var19 += var21;
                                var22 += var24;
                            }
                            var9 += var34;
                        }
                    } else if !self.m_s_u[var5 as usize] {
                        var9 = self.m_xb_u;
                        while self.m_cb_u > var9 {
                            var35 = (var9) as usize;
                            var8 = self.m_x[var35].m_d >> 8;
                            var36 = self.m_x[var35].m_k >> 8;
                            var37 = var36 - var8;
                            if var37 > 0 {
                                var38 = self.m_x[var35].m_e;
                                var39 = (self.m_x[var35].m_l - var38) / var37;
                                if -self.m_a_u > var8 {
                                    var38 += (-self.m_a_u - var8) * var39;
                                    var8 = -self.m_a_u;
                                    var37 = var36 - var8;
                                }
                                if self.m_a_u < var36 {
                                    var36 = self.m_a_u;
                                    var37 = var36 - var8;
                                }
                                shader::textured64(
                                    var39,
                                    1121159302,
                                    var23,
                                    var8 * var29 + var22,
                                    var20,
                                    self.resource_database[var5 as usize].as_deref().expect("a texture in use"),
                                    var38,
                                    0,
                                    var19 + var28 * var8,
                                    0,
                                    &mut self.graphics.pixel_data,
                                    var33 + var8,
                                    var25 + var8 * var30,
                                    var26,
                                    var37,
                                );
                                var33 += var32;
                                var22 += var24;
                                var19 += var21;
                                var25 += var27;
                            } else {
                                var33 += var32;
                                var25 += var27;
                                var22 += var24;
                                var19 += var21;
                            }
                            var9 += var34;
                        }
                    } else {
                        var9 = self.m_xb_u;
                        while self.m_cb_u > var9 {
                            var35 = (var9) as usize;
                            var8 = self.m_x[var35].m_d >> 8;
                            var36 = self.m_x[var35].m_k >> 8;
                            var37 = var36 - var8;
                            if var37 <= 0 {
                                var25 += var27;
                                var33 += var32;
                                var19 += var21;
                                var22 += var24;
                            } else {
                                var38 = self.m_x[var35].m_e;
                                var39 = (self.m_x[var35].m_l - var38) / var37;
                                if var8 < -self.m_a_u {
                                    var38 += var39 * (-self.m_a_u - var8);
                                    var8 = -self.m_a_u;
                                    var37 = var36 - var8;
                                }
                                if var36 > self.m_a_u {
                                    var36 = self.m_a_u;
                                    var37 = var36 - var8;
                                }
                                shader::textured64_masked(
                                    var37,
                                    var30 * var8 + var25,
                                    0,
                                    25,
                                    0,
                                    var20,
                                    var26,
                                    var39,
                                    self.resource_database[var5 as usize].as_deref().expect("a texture in use"),
                                    &mut self.graphics.pixel_data,
                                    var8 + var33,
                                    var8 * var28 + var19,
                                    0,
                                    var23,
                                    var38,
                                    var29 * var8 + var22,
                                );
                                var25 += var27;
                                var22 += var24;
                                var33 += var32;
                                var19 += var21;
                            }
                            var9 += var34;
                        }
                    }
                }
            } else {
                var10 = 0;
                while var10 < self.m_ib {
                    if self.m_v[var10 as usize] == var5 {
                        self.m_h_u = Some(var10 as usize);
                        break;
                    }
                    if var10 == (self.m_ib - 1) {
                        var11 = (self.random() * (self.m_ib as f64)) as i32;
                        self.m_v[var11 as usize] = var5;
                        var5 = -1 - var5;
                        var12 = ((32025 & var5) >> 10) * 8;
                        var13 = ((1019 & var5) >> 5) * 8;
                        var14 = (31 & var5) * 8;
                        var15 = 0;
                        while var15 < 256 {
                            var16 = var15 * var15;
                            var17 = (var12 * var16) / 65536;
                            var18 = (var16 * var13) / 65536;
                            var19 = (var14 * var16) / 65536;
                            self.m_ib_u[var11 as usize][(255 - var15) as usize] = var19 + (var18 << 8) + (var17 << 16);
                            var15 += 1;
                        }
                        self.m_h_u = Some(var11 as usize);
                    }
                    var10 += 1;
                }
                var10 = self.m_vb;
                var11 = self.m_xb_u * var10 + self.m_zb_u;
                let mut var41: i32 = 1;
                if self.m_f {
                    if (self.m_xb_u & 1) == 1 {
                        self.m_xb_u += 1;
                        var11 += var10;
                    }
                    var10 <<= 1;
                    var41 = 2;
                }
                let mut var42: usize;
                if model_cb {
                    var9 = self.m_xb_u;
                    while self.m_cb_u > var9 {
                        var42 = (var9) as usize;
                        var8 = self.m_x[var42].m_d >> 8;
                        var14 = self.m_x[var42].m_k >> 8;
                        var15 = var14 - var8;
                        if var15 > 0 {
                            var16 = self.m_x[var42].m_e;
                            var17 = (self.m_x[var42].m_l - var16) / var15;
                            if var8 < -self.m_a_u {
                                var16 += var17 * (-self.m_a_u - var8);
                                var8 = -self.m_a_u;
                                var15 = var14 - var8;
                            }
                            if self.m_a_u < var14 {
                                var14 = self.m_a_u;
                                var15 = var14 - var8;
                            }
                            GraphicsController::a(
                                var16,
                                &self.m_ib_u[self.m_h_u.expect("a gradient")],
                                -var15,
                                &mut self.graphics.pixel_data,
                                0,
                                var17,
                                var8 + var11,
                                var3 - 1,
                            );
                            var11 += var10;
                        } else {
                            var11 += var10;
                        }
                        var9 += var41;
                    }
                } else if !self.m_ub_u {
                    var9 = self.m_xb_u;
                    while self.m_cb_u > var9 {
                        var42 = (var9) as usize;
                        var8 = self.m_x[var42].m_d >> 8;
                        var14 = self.m_x[var42].m_k >> 8;
                        var15 = var14 - var8;
                        if var15 > 0 {
                            var16 = self.m_x[var42].m_e;
                            var17 = (self.m_x[var42].m_l - var16) / var15;
                            if var8 < -self.m_a_u {
                                var16 += (-var8 - self.m_a_u) * var17;
                                var8 = -self.m_a_u;
                                var15 = var14 - var8;
                            }
                            if self.m_a_u < var14 {
                                var14 = self.m_a_u;
                                var15 = var14 - var8;
                            }
                            copy_block16(
                                0,
                                var17,
                                -var15,
                                &mut self.graphics.pixel_data,
                                &self.m_ib_u[self.m_h_u.expect("a gradient")],
                                var16,
                                var11 + var8,
                            );
                            var11 += var10;
                        } else {
                            var11 += var10;
                        }
                        var9 += var41;
                    }
                } else {
                    var9 = self.m_xb_u;
                    while var9 < self.m_cb_u {
                        var42 = (var9) as usize;
                        var8 = self.m_x[var42].m_d >> 8;
                        var14 = self.m_x[var42].m_k >> 8;
                        var15 = var14 - var8;
                        if var15 > 0 {
                            var16 = self.m_x[var42].m_e;
                            var17 = (self.m_x[var42].m_l - var16) / var15;
                            if var8 < -self.m_a_u {
                                var16 += (-self.m_a_u - var8) * var17;
                                var8 = -self.m_a_u;
                                var15 = var14 - var8;
                            }
                            if self.m_a_u < var14 {
                                var14 = self.m_a_u;
                                var15 = var14 - var8;
                            }
                            copy_block4(
                                var17,
                                0,
                                &self.m_ib_u[self.m_h_u.expect("a gradient")],
                                var16,
                                var8 + var11,
                                &mut self.graphics.pixel_data,
                                -var15,
                            );
                            var11 += var10;
                        } else {
                            var11 += var10;
                        }
                        var9 += var41;
                    }
                }
            }
        }
    }

    pub fn add_model(&mut self, model: &ModelRef) {
        if self.model_count < self.m_u {
            self.m_jb[self.model_count as usize] = 0;
            self.models[self.model_count as usize] = Some(model.clone());
            self.model_count += 1;
        }
    }

    /// `b(int, boolean)` (Scene.java:2675): texture `var1` given a buffer, the least recently used one of its size
    /// when all are taken, and drawn into it.
    fn use_texture(&mut self, var1: i32, var2: bool) {
        if !var2 {
            self.m_k_u = false;
        }
        if var1 >= 0 {
            self.m_d_u[var1 as usize] = self.texture_stamp;
            self.texture_stamp += 1;
            if self.resource_database[var1 as usize].is_none() {
                let (slots, size, kind) = if self.m_hb_u[var1 as usize] != 0 {
                    (&mut self.m_ec, 65536, 1)
                } else {
                    (&mut self.m_i, 16384, 0)
                };
                if let Some(free) = slots.iter().position(|made| !made) {
                    slots[free] = true;
                    self.resource_database[var1 as usize] = Some(vec![0; size]);
                    self.texture_pixels(var1);
                    return;
                }
                let mut var8: i64 = 1 << 30;
                let mut var5 = 0;
                for var6 in 0..self.m_cb {
                    if var1 != var6
                        && self.m_hb_u[var6 as usize] == kind
                        && self.resource_database[var6 as usize].is_some()
                        && self.m_d_u[var6 as usize] < var8
                    {
                        var8 = self.m_d_u[var6 as usize];
                        var5 = var6;
                    }
                }
                let taken = self.resource_database[var5 as usize].take();
                self.resource_database[var1 as usize] = taken;
                self.resource_database[var5 as usize] = None;
                self.texture_pixels(var1);
            }
        }
    }

    /// `b(int, int)` (Scene.java:2748): sprite polygon `var2`'s bounds, facing the camera.
    fn sprite_polygon(&mut self, var2: i32) {
        let var4 = &mut self.pool[self.polygons[var2 as usize]];
        let var5 = var4.model();
        let mut var5 = var5.borrow_mut();
        let var6: i32 = var4.face_id;
        let var7 = var5.face_indices[var6 as usize].clone();
        let var9: i32 = 0;
        let var10: i32 = 0;
        let var11: i32 = 1;
        let var12: i32 = var5.vert_x_rot[(var7[0_usize]) as usize];
        let var13: i32 = var5.vert_y_rot[(var7[0_usize]) as usize];
        let var14: i32 = var5.vert_z_rot[(var7[0_usize]) as usize];
        var5.scene_poly_normal_magnitude[var6 as usize] = 1;
        var5.scene_poly_normal_shift[var6 as usize] = 0;
        var4.normal_y = var10;
        var4.normal_x = var9;
        var4.normal_z = var11;
        var4.orientation = var14 * var11 + var12 * var9 + var13 * var10;
        let mut var15: i32 = var5.vert_z_rot[(var7[0_usize]) as usize];
        let mut var16: i32 = var15;
        let mut var17: i32 = var5.vertex_param6[(var7[0_usize]) as usize];
        let mut var18: i32 = var17;
        if var5.vertex_param6[(var7[1_usize]) as usize] >= var17 {
            var18 = var5.vertex_param6[(var7[1_usize]) as usize];
        } else {
            var17 = var5.vertex_param6[(var7[1_usize]) as usize];
        }
        let mut var19: i32 = var5.vertex_param2[(var7[1_usize]) as usize];
        let mut var20: i32 = var5.vertex_param2[(var7[0_usize]) as usize];
        let mut var8: i32 = var5.vert_z_rot[(var7[1_usize]) as usize];
        if var8 <= var15 {
            if var15 > var8 {
                var15 = var8;
            }
        } else {
            var16 = var8;
        }
        var8 = var5.vertex_param6[(var7[1_usize]) as usize];
        if var18 >= var8 {
            if var17 > var8 {
                var17 = var8;
            }
        } else {
            var18 = var8;
        }
        var8 = var5.vertex_param2[(var7[1_usize]) as usize];
        var4.max_p6 = var18 + 20;
        var4.min_p6 = var17 - 20;
        if var20 < var8 {
            var20 = var8;
        } else if var8 < var19 {
            var19 = var8;
        }
        var4.max_z = var16;
        var4.min_z = var15;
        var4.max_p2 = var20;
        var4.min_p2 = var19;
    }

    pub fn end_scene(&mut self, var1: i32) {
        self.m_f = self.graphics.interlace;
        let var7: i32 = (self.m_a_u * self.fog_landscape_distance) >> self.rot1024_vp_src;
        self.frustum.far_z = 0;
        self.frustum.near_z = 0;
        self.frustum.max_x = 0;
        self.frustum.min_x = 0;
        let var8: i32 = (self.fog_landscape_distance * self.m_wb) >> self.rot1024_vp_src;
        self.frustum.min_y = 0;
        self.frustum.max_y = 0;
        if self.ortho_scale != 0 {
            let half_w: i32 = (((self.m_a_u << 8) + self.ortho_scale) - 1) / self.ortho_scale;
            let half_h: i32 = (((self.m_wb << 8) + self.ortho_scale) - 1) / self.ortho_scale;
            self.frustum_corner(self.fog_landscape_distance, -half_w, -half_h);
            self.frustum_corner(self.fog_landscape_distance, -half_w, half_h);
            self.frustum_corner(self.fog_landscape_distance, half_w, -half_h);
            self.frustum_corner(self.fog_landscape_distance, half_w, half_h);
            self.frustum_corner(0, -half_w, -half_h);
            self.frustum_corner(0, -half_w, half_h);
            self.frustum_corner(0, half_w, -half_h);
            self.frustum_corner(0, half_w, half_h);
        } else {
            self.frustum_corner(self.fog_landscape_distance, -var7, -var8);
            self.frustum_corner(self.fog_landscape_distance, -var7, var8);
            self.frustum_corner(self.fog_landscape_distance, var7, -var8);
            self.frustum_corner(self.fog_landscape_distance, var7, var8);
            self.frustum_corner(0, -self.m_a_u, -self.m_wb);
            self.frustum_corner(0, -self.m_a_u, self.m_wb);
            self.frustum_corner(0, self.m_a_u, -self.m_wb);
            self.frustum_corner(0, self.m_a_u, self.m_wb);
        }
        self.frustum.near_z += self.rot1024_off_y;
        self.frustum.min_x += self.rot1024_off_z;
        self.frustum.far_z += self.rot1024_off_y;
        self.frustum.max_y += self.rot1024_off_x;
        self.frustum.max_x += self.rot1024_off_z;
        self.frustum.min_y += self.rot1024_off_x;
        self.models[self.model_count as usize] = Some(self.m_t_u.clone());
        self.m_t_u.borrow_mut().m_yb_u = 2;
        let frustum = self.frustum;
        for var3 in 0..=self.model_count {
            // The models placed, then the sprites' model.
            let var4 = if var3 < self.model_count { -122 } else { -114 };
            self.models[var3 as usize].as_ref().expect("a placed model").borrow_mut().rotate1024(
                self.rot1024_off_y,
                self.rot1024_vp_src,
                self.rot1024_off_x,
                var4,
                self.rot1024_off_z,
                self.camera_proj_y,
                self.camera_proj_z,
                self.camera_proj_x,
                self.rot1024_z_top,
                self.ortho_scale,
                &frustum,
            );
        }
        self.m_zb = 0;
        for var9 in 0..self.model_count {
            let var2 = self.models[var9 as usize].clone().expect("a placed model");
            if !var2.borrow().m_dc {
                continue;
            }
            let face_head = var2.borrow().face_head;
            for var3 in 0..face_head {
                let (var10, var11) = {
                    let m = var2.borrow();
                    (m.face_index_count[var3 as usize], m.face_indices[var3 as usize].clone())
                };
                let shown = {
                    let m = var2.borrow();
                    let mut var5 = false;
                    for var12 in 0..var10 {
                        let var4 = m.vert_z_rot[var11[var12 as usize] as usize];
                        if self.rot1024_z_top < var4 && self.fog_landscape_distance > var4 {
                            var5 = true;
                            break;
                        }
                    }
                    let mut var23 = 0;
                    if var5 {
                        for var12 in 0..var10 {
                            let var4 = m.vertex_param6[var11[var12 as usize] as usize];
                            if -self.m_a_u < var4 {
                                var23 |= 1;
                            }
                            if self.m_a_u > var4 {
                                var23 |= 2;
                            }
                            if var23 == 3 {
                                break;
                            }
                        }
                        if var23 == 3 {
                            var23 = 0;
                            for var12 in 0..var10 {
                                let var4 = m.vertex_param2[var11[var12 as usize] as usize];
                                if -self.m_wb < var4 {
                                    var23 |= 1;
                                }
                                if self.m_wb > var4 {
                                    var23 |= 2;
                                }
                                if var23 == 3 {
                                    break;
                                }
                            }
                        }
                    }
                    var5 && var23 == 3
                };
                if shown {
                    let var27 = self.polygons[self.m_zb as usize];
                    self.pool[var27].model = Some(var2.clone());
                    self.pool[var27].face_id = var3;
                    self.compute_polygon(self.m_zb);
                    let m = var2.borrow();
                    let var13 = if self.pool[var27].orientation < 0 {
                        m.face_texture_front[var3 as usize]
                    } else {
                        m.face_texture_back[var3 as usize]
                    };
                    if var13 != TRANSPARENT {
                        let mut var6 = 0;
                        for var14 in 0..var10 {
                            var6 += m.vert_z_rot[var11[var14 as usize] as usize];
                        }
                        self.pool[var27].m_t = m.m_hc + var6 / var10;
                        self.m_zb += 1;
                        self.pool[var27].m_b = var13;
                    }
                }
            }
        }
        if var1 > -99 {
            self.m_h_u = None;
        }
        let var2 = self.m_t_u.clone();
        if var2.borrow().m_dc {
            let face_head = var2.borrow().face_head;
            for var3 in 0..face_head {
                let (var24, var26, var12, var13) = {
                    let m = var2.borrow();
                    let var24 = m.face_indices[var3 as usize].clone();
                    let var10 = var24[0] as usize;
                    (var24, m.vertex_param6[var10], m.vertex_param2[var10], m.vert_z_rot[var10])
                };
                if self.rot1024_z_top < var13 && var13 < self.fog_entity_distance {
                    let var14 = self.sprite_size(self.m_ob[var3 as usize], var13);
                    let var15 = self.sprite_size(self.m_eb_u[var3 as usize], var13);
                    if self.m_a_u >= var26 - var14 / 2
                        && -self.m_a_u <= var26 + var14 / 2
                        && var12 - var15 <= self.m_wb
                        && var12 >= -self.m_wb
                    {
                        let var16 = self.polygons[self.m_zb as usize];
                        self.pool[var16].face_id = var3;
                        self.pool[var16].model = Some(var2.clone());
                        self.sprite_polygon(self.m_zb);
                        self.pool[var16].m_t = (var2.borrow().vert_z_rot[var24[1] as usize] + var13) / 2;
                        self.m_zb += 1;
                    }
                }
            }
        }
        if self.m_zb != 0 {
            self.sort_polygons(0, self.m_zb - 1);
            self.order_polygons(self.m_zb, 100);
            for var9 in 0..self.m_zb {
                let var25 = self.polygons[var9 as usize];
                let var3 = self.pool[var25].face_id;
                let var2 = self.pool[var25].model();
                if Rc::ptr_eq(&var2, &self.m_t_u) {
                    let (var13, var14, var15, var29, p6_1) = {
                        let m = var2.borrow();
                        let var11 = &m.face_indices[var3 as usize];
                        let var12 = var11[0] as usize;
                        let p2_1 = m.vertex_param2[var11[1] as usize];
                        (
                            m.vertex_param6[var12],
                            m.vertex_param2[var12],
                            m.vert_z_rot[var12],
                            m.vertex_param2[var12] - p2_1,
                            m.vertex_param6[var11[1] as usize],
                        )
                    };
                    let var28 = self.sprite_size(self.m_ob[var3 as usize], var15);
                    let var17 = self.sprite_size(self.m_eb_u[var3 as usize], var15);
                    let _ = (var29 * (p6_1 - var13)) / var17;
                    let var19 = p6_1 - var13;
                    let mut var20 = var13 - var28 / 2;
                    let var21 = self.m_nb_u - (var17 - var14);
                    let skew = self.sprite_size(256, var15);
                    self.graphics.draw_entity(
                        self.m_gb[var3 as usize],
                        var20 + self.m_zb_u,
                        var21,
                        var28,
                        var17,
                        skew,
                        var19,
                    );
                    if self.m_k_u && self.m_db > self.m_cc {
                        var20 += (self.m_q_u[var3 as usize] << self.rot1024_vp_src) / var15;
                        let m = var2.borrow();
                        if var21 <= self.m_wb_u
                            && var21 + var17 >= self.m_wb_u
                            && var20 <= self.m_j
                            && self.m_j <= var20 + var28
                            && !m.m_db
                            && m.m_zb[var3 as usize] == 0
                        {
                            self.m_ab_u[self.m_cc as usize] = Some(var2.clone());
                            self.m_qb[self.m_cc as usize] = var3;
                            self.m_cc += 1;
                        }
                    }
                } else {
                    let mut var14 = 0;
                    let mut var28 = 0;
                    let var17;
                    {
                        let m = var2.borrow();
                        var17 = m.face_index_count[var3 as usize];
                        if m.face_diffuse_light[var3 as usize] != TRANSPARENT {
                            if self.pool[var25].orientation < 0 {
                                var28 = m.diffuse_param1 - m.face_diffuse_light[var3 as usize];
                            } else {
                                var28 = m.diffuse_param1 + m.face_diffuse_light[var3 as usize];
                            }
                        }
                        let var18 = &m.face_indices[var3 as usize];
                        for var19 in 0..var17 {
                            let var6 = var18[var19 as usize] as usize;
                            self.m_qb_u[var19 as usize] = m.vert_x_rot[var6];
                            self.m_vb_u[var19 as usize] = m.vert_y_rot[var6];
                            self.m_j_u[var19 as usize] = m.vert_z_rot[var6];
                            if m.face_diffuse_light[var3 as usize] == TRANSPARENT {
                                if self.pool[var25].orientation < 0 {
                                    var28 = (m.diffuse_param1 + i32::from(m.vert_light_other[var6]))
                                        - m.vert_diffuse_light[var6];
                                } else {
                                    var28 = i32::from(m.vert_light_other[var6])
                                        + m.diffuse_param1
                                        + m.vert_diffuse_light[var6];
                                }
                            }
                            if m.vert_z_rot[var6] >= self.rot1024_z_top {
                                self.m_yb[var14 as usize] = m.vertex_param6[var6];
                                self.m_b_u[var14 as usize] = m.vertex_param2[var6];
                                self.m_r[var14 as usize] = var28;
                                if m.vert_z_rot[var6] > self.fog_smoothing_start_distance {
                                    self.m_r[var14 as usize] +=
                                        (m.vert_z_rot[var6] - self.fog_smoothing_start_distance) / self.fog_z_falloff;
                                }
                                var14 += 1;
                            } else {
                                let mut var15 =
                                    if var19 != 0 { var18[(var19 - 1) as usize] } else { var18[(var17 - 1) as usize] }
                                        as usize;
                                if m.vert_z_rot[var15] >= self.rot1024_z_top {
                                    let var13 = m.vert_z_rot[var6] - m.vert_z_rot[var15];
                                    let var12 = m.vert_y_rot[var6]
                                        - ((m.vert_z_rot[var6] - self.rot1024_z_top)
                                            * (m.vert_y_rot[var6] - m.vert_y_rot[var15]))
                                            / var13;
                                    let var26 = m.vert_x_rot[var6]
                                        - ((m.vert_x_rot[var6] - m.vert_x_rot[var15])
                                            * (m.vert_z_rot[var6] - self.rot1024_z_top))
                                            / var13;
                                    self.m_yb[var14 as usize] = (var26 << self.rot1024_vp_src) / self.rot1024_z_top;
                                    self.m_b_u[var14 as usize] = (var12 << self.rot1024_vp_src) / self.rot1024_z_top;
                                    self.m_r[var14 as usize] = var28;
                                    var14 += 1;
                                }
                                var15 =
                                    if var17 - 1 == var19 { var18[0] } else { var18[(var19 + 1) as usize] } as usize;
                                if m.vert_z_rot[var15] >= self.rot1024_z_top {
                                    let var13 = m.vert_z_rot[var6] - m.vert_z_rot[var15];
                                    let var12 = m.vert_y_rot[var6]
                                        - ((m.vert_z_rot[var6] - self.rot1024_z_top)
                                            * (m.vert_y_rot[var6] - m.vert_y_rot[var15]))
                                            / var13;
                                    let var26 = m.vert_x_rot[var6]
                                        - ((m.vert_x_rot[var6] - m.vert_x_rot[var15])
                                            * (m.vert_z_rot[var6] - self.rot1024_z_top))
                                            / var13;
                                    self.m_yb[var14 as usize] = (var26 << self.rot1024_vp_src) / self.rot1024_z_top;
                                    self.m_b_u[var14 as usize] = (var12 << self.rot1024_vp_src) / self.rot1024_z_top;
                                    self.m_r[var14 as usize] = var28;
                                    var14 += 1;
                                }
                            }
                        }
                    }
                    let m_b = self.pool[var25].m_b;
                    for var19 in 0..var17 {
                        if 0 <= self.m_r[var19 as usize] {
                            if self.m_r[var19 as usize] > 255 {
                                self.m_r[var19 as usize] = 255;
                            }
                        } else {
                            self.m_r[var19 as usize] = 0;
                        }
                        if m_b >= 0 {
                            if self.m_hb_u[m_b as usize] != 1 {
                                self.m_r[var19 as usize] <<= 6;
                            } else {
                                self.m_r[var19 as usize] <<= 9;
                            }
                        }
                    }
                    let mut m_b_u = std::mem::take(&mut self.m_b_u);
                    let (m_yb, m_r) = (std::mem::take(&mut self.m_yb), std::mem::take(&mut self.m_r));
                    self.scanlines(0, var3, &mut m_b_u, 0, 0, &var2, &m_yb, &m_r, 0, 5960, var14);
                    self.m_b_u = m_b_u;
                    self.m_yb = m_yb;
                    self.m_r = m_r;
                    if self.m_xb_u < self.m_cb_u {
                        let (m_vb_u, m_j_u, m_qb_u) = (
                            std::mem::take(&mut self.m_vb_u),
                            std::mem::take(&mut self.m_j_u),
                            std::mem::take(&mut self.m_qb_u),
                        );
                        self.draw_polygon(&m_vb_u, &var2, 1, var17, m_b, &m_j_u, &m_qb_u, 0, 0);
                        self.m_vb_u = m_vb_u;
                        self.m_j_u = m_j_u;
                        self.m_qb_u = m_qb_u;
                    }
                }
            }
            self.m_k_u = false;
        }
    }

    /// `loadTexture` (Scene.java:3175): texture `var1`'s palette `var3` and texels `var5`, 128 pixels a side when
    /// `var4` is not 0, else 64.
    pub fn load_texture(&mut self, var1: i32, var3: Vec<i32>, var4: i32, var5: Vec<i8>) {
        self.m_g[var1 as usize] = var5;
        self.m_l_u[var1 as usize] = var3;
        self.m_hb_u[var1 as usize] = var4;
        self.m_d_u[var1 as usize] = 0;
        self.m_s_u[var1 as usize] = false;
        self.resource_database[var1 as usize] = None;
        self.use_texture(var1, true);
    }

    /// `reduceSprites((byte) 67, count)`: the last `var2` sprites taken away.
    pub fn reduce_sprites(&mut self, var2: i32) {
        self.m_n -= var2;
        self.m_t_u.borrow_mut().remove_faces_and_or_verts(var2 * 2, var2);
        if self.m_n < 0 {
            self.m_n = 0;
        }
    }

    pub fn remove_all_game_objects(&mut self, var1: bool) {
        self.reset_mt_vert_head();
        if var1 {
            self.m_xb_u = -11;
        }
        for var2 in 0..self.model_count {
            self.models[var2 as usize] = None;
        }
        self.model_count = 0;
    }

    /// `removeModel`: the model taken out of the scene, the next after each one taken left where the client leaves it.
    pub fn remove_model(&mut self, var1: &ModelRef) {
        let mut i = 0;
        while i < self.model_count {
            if self.models[i as usize].as_ref().is_some_and(|m| Rc::ptr_eq(m, var1)) {
                self.model_count -= 1;
                for j in i..self.model_count {
                    self.models[j as usize] = self.models[(j + 1) as usize].clone();
                    self.m_jb[j as usize] = self.m_jb[(1 + j) as usize];
                }
            }
            i += 1;
        }
    }

    pub fn set_camera(
        &mut self,
        center_x: i32,
        center_y: i32,
        center_z: i32,
        mut x_rot: i32,
        mut y_rot: i32,
        mut z_rot: i32,
        offset: i32,
    ) {
        z_rot &= 1023;
        x_rot &= 1023;
        y_rot &= 1023;
        self.camera_proj_z = (1024 - z_rot) & 1023;
        self.camera_proj_x = (1024 - x_rot) & 1023;
        self.camera_proj_y = (1024 - y_rot) & 1023;
        let mut off_x: i32 = 0;
        let mut off_y: i32 = 0;
        let mut off_z: i32 = offset;
        let mut sin: i32;
        let mut cos: i32;
        let mut tmp: i32;
        if x_rot != 0 {
            sin = TRIG_TABLE_1024[x_rot as usize];
            cos = TRIG_TABLE_1024[(x_rot + 1024) as usize];
            tmp = (cos * off_y - sin * offset) >> 15;
            off_z = (sin * off_y + offset * cos) >> 15;
            off_y = tmp;
        }
        if y_rot != 0 {
            sin = TRIG_TABLE_1024[y_rot as usize];
            cos = TRIG_TABLE_1024[(y_rot + 1024) as usize];
            tmp = (off_x * cos + off_z * sin) >> 15;
            off_z = (cos * off_z - sin * off_x) >> 15;
            off_x = tmp;
        }
        if z_rot != 0 {
            cos = TRIG_TABLE_1024[(z_rot + 1024) as usize];
            sin = TRIG_TABLE_1024[z_rot as usize];
            tmp = (off_x * cos + sin * off_y) >> 15;
            off_y = (off_y * cos - sin * off_x) >> 15;
            off_x = tmp;
        }
        self.rot1024_off_z = center_z - off_z;
        self.rot1024_off_y = center_y - off_y;
        self.rot1024_off_x = center_x - off_x;
    }

    /// `setMidpoints`: the surface's centre and projection, and its rows' spans.
    pub fn set_midpoints(&mut self, var1: i32, var2: bool, var3: i32, var4: i32, var5: i32, var6: i32, var7: i32) {
        self.rot1024_vp_src = var6;
        self.m_zb_u = var7;
        self.m_vb = var3;
        self.m_nb_u = var5;
        self.m_x = vec![Scanline::default(); (var1 + var5) as usize];
        self.m_wb = var1;
        self.m_a_u = var4;
        if !var2 {
            self.m_f = false;
        }
    }
}
