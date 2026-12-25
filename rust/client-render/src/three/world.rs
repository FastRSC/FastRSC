//! `orsc.graphics.three.World`: the loaded window of landscape, its terrain, wall and roof models, and its collision
//! flags.

use std::cell::RefCell;
use std::rc::Rc;

use fastrsc_world::io::zip::ZipFile;

use crate::defs::EntityHandler;
use crate::fast_math::ushr;
use crate::model::{Sector, Tile};
use crate::three::collision_flag;
use crate::three::rs_model::RsModel;
use crate::three::scene::{ModelRef, Scene, TRANSPARENT};

/// `SectorProvider`: the sectors a world loads, in place of the cache's landscape archive.
pub trait SectorProvider {
    fn get_section(&mut self, height: i32, section_x: i32, section_y: i32) -> Option<Sector>;
}

/// `GenUtil.colorToResource`.
pub fn color_to_resource(mut r: i32, mut g: i32, mut b: i32) -> i32 {
    b >>= 3;
    r >>= 3;
    g >>= 3;
    -(g << 5) - 1 - (r << 10) - b
}

pub struct World {
    color_to_resource: [i32; 256],
    defs: Rc<EntityHandler>,
    span: i32,
    size: i32,
    cells_per_side: i32,
    tile_elevation_cache: Vec<Vec<i32>>,
    tile_direction: Vec<Vec<i32>>,
    show_invisible_walls: bool,
    pub collision_flags: Vec<Vec<i32>>,
    pub face_tile_x: Vec<i32>,
    pub face_tile_z: Vec<i32>,
    pub model_wall_grid: Vec<Vec<Option<ModelRef>>>,
    pub model_roof_grid: Vec<Vec<Option<ModelRef>>>,
    /// The scene, and through it the surface the client's minimap is drawn on.
    pub scene: Scene,
    model_accumulate: Option<ModelRef>,
    model_landscape_grid: Vec<Option<ModelRef>>,
    tile_archive: Option<ZipFile>,
    sectors: Vec<Option<Sector>>,
    sector_provider: Option<Box<dyn SectorProvider>>,
    model_cache: Option<Vec<Option<ModelRef>>>,
}

impl World {
    /// `World(scene, surface, defs, span)` (World.java:282): `span` by `span` sectors round the point
    /// `load_sections` names; the surface is the scene's.
    pub fn new(scene: Scene, defs: Rc<EntityHandler>, span: i32) -> World {
        let size = span * 48;
        let cells_per_side = size / 12;
        let mut color_to_resource = [0; 256];
        for var3 in 0..64 {
            color_to_resource[var3 as usize] =
                self::color_to_resource(255 - var3 * 4, 255 - (f64::from(var3) * 1.75) as i32, 255 - var3 * 4);
        }
        for var3 in 0..64 {
            color_to_resource[(64 + var3) as usize] = self::color_to_resource(var3 * 3, 144, 0);
        }
        for var3 in 0..64 {
            color_to_resource[(128 + var3) as usize] =
                self::color_to_resource(192 - (f64::from(var3) * 1.5) as i32, 144 - (f64::from(var3) * 1.5) as i32, 0);
        }
        for var3 in 0..64 {
            color_to_resource[(192 + var3) as usize] =
                self::color_to_resource(96 - (f64::from(var3) * 1.5) as i32, (f64::from(var3) * 1.5) as i32 + 48, 0);
        }
        let landscape = if defs.config.has("S_WANT_CUSTOM_LANDSCAPE") {
            "Custom_Landscape.orsc"
        } else {
            "Authentic_Landscape.orsc"
        };
        // A missing or unreadable archive is no archive: the bake feeds sectors through a provider.
        let tile_archive = std::fs::read(std::path::Path::new(&defs.config.cache_dir).join("video").join(landscape))
            .ok()
            .and_then(|bytes| ZipFile::open(bytes).ok());
        let grid = || vec![None; (cells_per_side * cells_per_side) as usize];
        World {
            color_to_resource,
            span,
            size,
            cells_per_side,
            tile_elevation_cache: vec![vec![0; size as usize]; size as usize],
            tile_direction: vec![vec![0; size as usize]; size as usize],
            show_invisible_walls: false,
            collision_flags: vec![vec![0; size as usize]; size as usize],
            face_tile_x: vec![0; (size * size * 2) as usize],
            face_tile_z: vec![0; (size * size * 2) as usize],
            model_wall_grid: (0..4).map(|_| grid()).collect(),
            model_roof_grid: (0..4).map(|_| grid()).collect(),
            scene,
            model_accumulate: None,
            model_landscape_grid: grid(),
            tile_archive,
            sectors: vec![None; (span * span) as usize],
            sector_provider: None,
            model_cache: None,
            defs,
        }
    }

    pub fn defs(&self) -> &Rc<EntityHandler> {
        &self.defs
    }

    pub fn set_sector_provider(&mut self, provider: Box<dyn SectorProvider>) {
        self.sector_provider = Some(provider);
    }

    /// `removeRoofs` (World.java:70): this floor's roofs, and the roofs and walls of the two floors over it.
    pub fn remove_roofs(&mut self, floor: i32) {
        for offset in 0..=2 {
            let f = floor + offset;
            if f >= self.model_roof_grid.len() as i32 {
                break;
            }
            let roofs = self.model_roof_grid[f as usize].clone();
            self.remove_grid(&roofs);
            if offset >= 1 {
                let walls = self.model_wall_grid[f as usize].clone();
                self.remove_grid(&walls);
            }
        }
    }

    pub fn remove_all_walls(&mut self) {
        for grid in self.model_wall_grid.clone() {
            self.remove_grid(&grid);
        }
    }

    pub fn remove_landscape(&mut self) {
        let grid = self.model_landscape_grid.clone();
        self.remove_grid(&grid);
    }

    pub fn landscape_chunks(&self) -> &[Option<ModelRef>] {
        &self.model_landscape_grid
    }

    pub fn wall_chunks(&self, floor: i32) -> &[Option<ModelRef>] {
        &self.model_wall_grid[floor as usize]
    }

    pub fn roof_chunks(&self, floor: i32) -> &[Option<ModelRef>] {
        &self.model_roof_grid[floor as usize]
    }

    /// `placeObjectClient(id, localX, localZ, direction)`: with the definition's model.
    pub fn place_object_client(&mut self, id: i32, local_x: i32, local_z: i32, direction: i32) -> Option<ModelRef> {
        let model = self.defs.object_def(id).model_id;
        self.place_object_client_with(id, local_x, local_z, direction, model)
    }

    /// `placeObjectClient` (World.java:143): the scenery placed as the client spawns it.
    pub fn place_object_client_with(
        &mut self,
        id: i32,
        local_x: i32,
        local_z: i32,
        direction: i32,
        model_id: i32,
    ) -> Option<ModelRef> {
        let cache = self.model_cache.as_ref()?;
        let def = self.defs.object_def(id);
        if model_id < 0 || model_id >= cache.len() as i32 {
            return None;
        }
        let base = cache[model_id as usize].as_ref()?;
        if base.borrow().vert_head <= 1 {
            return None;
        }
        let (x_size, z_size) =
            if direction == 0 || direction == 4 { (def.width, def.height) } else { (def.height, def.width) };
        let x_world = (local_x * 2 + x_size) * 128 / 2;
        let z_world = (local_z * 2 + z_size) * 128 / 2;
        let m = Rc::new(RefCell::new(base.borrow_mut().copy()));
        self.scene.add_model(&m);
        let elevation = self.get_elevation(x_world, z_world);
        {
            let mut model = m.borrow_mut();
            model.add_rotation(0, direction * 32, 0);
            model.translate2(x_world, -elevation, z_world);
            model.set_diffuse_light_and_color(-50, -10, -50, 48, 48, true);
            if id == 74 {
                model.translate2(0, -480, 0);
            }
        }
        Some(m)
    }

    pub fn remove_model(&mut self, m: &ModelRef) {
        self.scene.remove_model(m);
    }

    pub fn add_model(&mut self, m: &ModelRef) {
        self.scene.add_model(m);
    }

    /// `placeBoundaryClient` (World.java:192).
    pub fn place_boundary_client(&mut self, id: i32, local_x: i32, local_z: i32, direction: i32) -> Option<ModelRef> {
        let def = self.defs.door_def(id)?.clone();
        let mut x1 = local_x;
        let mut x2 = local_x;
        let mut z2 = local_z;
        if direction == 0 {
            x2 = local_x + 1;
        } else if direction == 1 {
            z2 = local_z + 1;
        } else if direction == 2 {
            x1 = local_x + 1;
            z2 = local_z + 1;
        } else if direction == 3 {
            x2 = local_x + 1;
            z2 = local_z + 1;
        }
        x1 *= 128;
        let z1 = local_z * 128;
        x2 *= 128;
        z2 *= 128;
        let height = def.wall_object_height;
        let mut m = RsModel::new(4, 1);
        let v1 = m.insert_vertex(x1, -self.get_elevation(x1, z1), z1);
        let v2 = m.insert_vertex(x1, -self.get_elevation(x1, z1) - height, z1);
        let v3 = m.insert_vertex(x2, -height - self.get_elevation(x2, z2), z2);
        let v4 = m.insert_vertex(x2, -self.get_elevation(x2, z2), z2);
        m.insert_face(4, vec![v1, v2, v3, v4], def.model_var2, def.model_var3, false);
        m.set_diffuse_light_and_color(-50, -10, -50, 60, 24, false);
        let m = Rc::new(RefCell::new(m));
        self.scene.add_model(&m);
        Some(m)
    }

    /// `collectWallSegments` (World.java:233): the walls drawn, as tile corners `[x1, z1, x2, z2]`.
    pub fn collect_wall_segments(&self) -> Vec<[i32; 4]> {
        let mut segs = Vec::new();
        for x in 0..self.size - 1 {
            for z in 0..self.size - 1 {
                if self.is_visible_wall(self.get_vertical_wall(x, z)) {
                    segs.push([x, z, x + 1, z]);
                }
                if self.is_visible_wall(self.get_horizontal_wall(x, z)) {
                    segs.push([x, z, x, z + 1]);
                }
                let d = self.get_wall_diagonal(x, z);
                if d > 0 && d < 12000 && self.is_visible_door(d - 1) {
                    segs.push([x, z, x + 1, z + 1]);
                } else if d > 12000 && d < 24000 && self.is_visible_door(d - 12001) {
                    segs.push([x + 1, z, x, z + 1]);
                }
            }
        }
        segs
    }

    fn is_visible_wall(&self, wall: i32) -> bool {
        wall > 0 && self.is_visible_door(wall - 1)
    }

    fn is_visible_door(&self, door_id: i32) -> bool {
        self.defs.door_def(door_id).is_some_and(|def| def.unknown == 0)
    }

    fn remove_grid(&mut self, grid: &[Option<ModelRef>]) {
        for chunk in grid.iter().flatten() {
            self.scene.remove_model(chunk);
        }
    }

    pub fn set_model_cache(&mut self, model_cache: Vec<Option<ModelRef>>) {
        self.model_cache = Some(model_cache);
    }

    fn accumulate(&self) -> ModelRef {
        self.model_accumulate.clone().expect("the accumulating model")
    }

    fn acc_vertex(&self, x: i32, y: i32, z: i32) -> i32 {
        self.model_accumulate.as_ref().expect("the accumulating model").borrow_mut().insert_vertex(x, y, z)
    }

    fn tile(&self, chunk: i32, x: i32, z: i32) -> &Tile {
        self.sectors[chunk as usize].as_ref().expect("a loaded sector").tile(x, z)
    }

    fn tile_mut(&mut self, chunk: i32, x: i32, z: i32) -> &mut Tile {
        self.sectors[chunk as usize].as_mut().expect("a loaded sector").tile_mut(x, z)
    }

    fn load_sectors(&mut self, plane: i32, chunk_x: i32, chunk_z: i32) {
        for dz in 0..self.span {
            for dx in 0..self.span {
                let s = self.fetch_section(plane, chunk_x - 1 + dx, chunk_z - 1 + dz);
                self.sectors[(dz * self.span + dx) as usize] = Some(s);
            }
        }
    }

    /// `fetchSection` (World.java:1609): the provider's sector, else the archive's; blank where neither has one.
    fn fetch_section(&mut self, height: i32, section_x: i32, section_y: i32) -> Sector {
        if let Some(provider) = self.sector_provider.as_mut() {
            return provider.get_section(height, section_x, section_y).unwrap_or_else(|| blank_section(height));
        }
        let filename = format!("h{height}x{section_x}y{section_y}");
        let archive = self.tile_archive.as_ref().expect("a landscape archive or a sector provider");
        match archive.read(&filename, usize::MAX) {
            Ok(None) => blank_section(height),
            Ok(Some(data)) => Sector::unpack(&data).expect("a whole sector"),
            Err(e) => panic!("reading {filename}: {e}"),
        }
    }

    pub fn add_game_object_update_collision_map(&mut self, x_tile: i32, z_tile: i32, object_id: i32, var3: bool) {
        if !var3
            && (x_tile >= 0)
            && (z_tile >= 0)
            && (x_tile < (self.size - 1))
            && (z_tile < (self.size - 1))
            && ((self.defs.object_def(object_id).kind == 1) || (self.defs.object_def(object_id).kind == 2))
        {
            let dir: i32 = self.get_tile_direction(x_tile, z_tile);
            let x_size: i32;
            let z_size: i32;
            if (dir == 0) || (dir == 4) {
                x_size = self.defs.object_def(object_id).width;
                z_size = self.defs.object_def(object_id).height;
            } else {
                x_size = self.defs.object_def(object_id).height;
                z_size = self.defs.object_def(object_id).width;
            }
            let mut x: i32 = x_tile;
            while x < (x_size + x_tile) {
                let mut z: i32 = z_tile;
                while (z_tile + z_size) > z {
                    if self.defs.object_def(object_id).kind == 1 {
                        let t1 = z as usize;
                        self.collision_flags[x as usize][t1] =
                            self.collision_flags[x as usize][z as usize] | collision_flag::FULL_BLOCK_C;
                    } else if dir != 0 {
                        if dir == 2 {
                            let t2 = z as usize;
                            self.collision_flags[x as usize][t2] =
                                self.collision_flags[x as usize][z as usize] | collision_flag::WALL_SOUTH;
                            if z < (self.size - 1) {
                                self.collision_flag_bitwise_or(x, 1 + z, collision_flag::WALL_NORTH);
                            }
                        } else if dir != 4 {
                            if dir == 6 {
                                let t3 = z as usize;
                                self.collision_flags[x as usize][t3] =
                                    self.collision_flags[x as usize][z as usize] | collision_flag::WALL_NORTH;
                                if z > 0 {
                                    self.collision_flag_bitwise_or(x, z - 1, collision_flag::WALL_SOUTH);
                                }
                            }
                        } else {
                            let t4 = z as usize;
                            self.collision_flags[x as usize][t4] =
                                self.collision_flags[x as usize][z as usize] | collision_flag::WALL_WEST;
                            if x < (self.size - 1) {
                                self.collision_flag_bitwise_or(x + 1, z, collision_flag::WALL_EAST);
                            }
                        }
                    } else {
                        let t5 = z as usize;
                        self.collision_flags[x as usize][t5] =
                            self.collision_flags[x as usize][z as usize] | collision_flag::WALL_EAST;
                        if x > 0 {
                            self.collision_flag_bitwise_or(x - 1, z, collision_flag::WALL_WEST);
                        }
                    }
                    z += 1;
                }
                x += 1;
            }
            self.set_vertex_light_area(x_tile, z_tile, x_size, z_size);
        }
    }

    fn apply_wall_to_elevation_cache(&mut self, wall_id: i32, x1: i32, z1: i32, x2: i32, z2: i32) {
        let height: i32 = self.defs.door_def(wall_id).expect("a door definition").wall_object_height;
        if self.tile_elevation_cache[x1 as usize][z1 as usize] < 80000 {
            self.tile_elevation_cache[x1 as usize][z1 as usize] += height + 80000;
        }
        if self.tile_elevation_cache[x2 as usize][z2 as usize] < 80000 {
            self.tile_elevation_cache[x2 as usize][z2 as usize] += height + 80000;
        }
    }

    fn collision_flag_bitwise_or(&mut self, x: i32, z: i32, val: i32) {
        let t6 = z as usize;
        self.collision_flags[x as usize][t6] = self.collision_flags[x as usize][z as usize] | val;
    }

    fn collision_flag_safe(&self, x: i32, z: i32) -> i32 {
        if (x >= 0) && (z >= 0) && (x < self.size) && (z < self.size) {
            self.collision_flags[x as usize][z as usize]
        } else {
            0
        }
    }

    fn draw_minimap_tile(&mut self, tile_x: i32, tile_z: i32, bridge00_11: i32, res01: i32, res10: i32) {
        let mx: i32 = tile_x * 3;
        let my: i32 = tile_z * 3;
        let mut a: i32 = self.scene.resource_to_color(res10, true);
        a = (a >> 1) & 0x7F7F7F;
        let mut b: i32 = self.scene.resource_to_color(res01, true);
        b = (0xFEFEFF & b) >> 1;
        if bridge00_11 == 0 {
            self.scene.graphics.draw_line_horiz(mx, my, 3, a);
            self.scene.graphics.draw_line_horiz(mx, 1 + my, 2, a);
            self.scene.graphics.draw_line_horiz(mx, my + 2, 1, a);
            self.scene.graphics.draw_line_horiz(2 + mx, my + 1, 1, b);
            self.scene.graphics.draw_line_horiz(mx + 1, my + 2, 2, b);
        } else if bridge00_11 == 1 {
            self.scene.graphics.draw_line_horiz(mx, my, 3, b);
            self.scene.graphics.draw_line_horiz(1 + mx, 1 + my, 2, b);
            self.scene.graphics.draw_line_horiz(mx + 2, my + 2, 1, b);
            self.scene.graphics.draw_line_horiz(mx, my + 1, 1, a);
            self.scene.graphics.draw_line_horiz(mx, 2 + my, 2, a);
        }
    }

    fn generate_landscape_model(&mut self, var1: i32, var2: i32, show_wall_on_minimap: bool, plane: i32, var5: i32) {
        let chunk_x: i32 = (24 + var1) / 48;
        let chunk_z: i32 = (24 + var5) / 48;
        self.load_sectors(plane, chunk_x, chunk_z);
        if var2 >= 66 {
            self.set_tile_decoration_on_bridge();
            if self.model_accumulate.is_none() {
                let n = self.size * self.size * 2 + 256;
                self.model_accumulate =
                    Some(Rc::new(RefCell::new(RsModel::with_flags(n, n, true, true, false, false, true))));
            }
            if show_wall_on_minimap {
                self.scene.graphics.black_screen(true);
                let mut x: i32 = 0;
                while x < self.size {
                    let mut z: i32 = 0;
                    while z < self.size {
                        self.collision_flags[x as usize][z as usize] = 0;
                        z += 1;
                    }
                    x += 1;
                }
                let world_mod = self.accumulate();
                world_mod.borrow_mut().reset_face_vert_head();
                let mut x: i32 = 0;
                while x < self.size {
                    let mut z: i32 = 0;
                    while z < self.size {
                        let mut y: i32 = -self.get_tile_elevation(x, z);
                        if (self.get_tile_decoration_id(x, z, plane) > 0)
                            && (self
                                .defs
                                .tile_def(self.get_tile_decoration_id(x, z, plane) - 1)
                                .expect("a tile definition")
                                .tile_value
                                == 4)
                        {
                            y = 0;
                        }
                        if (self.get_tile_decoration_id(x - 1, z, plane) > 0)
                            && (self
                                .defs
                                .tile_def(self.get_tile_decoration_id(x - 1, z, plane) - 1)
                                .expect("a tile definition")
                                .tile_value
                                == 4)
                        {
                            y = 0;
                        }
                        if (self.get_tile_decoration_id(x, z - 1, plane) > 0)
                            && (self
                                .defs
                                .tile_def(self.get_tile_decoration_id(x, z - 1, plane) - 1)
                                .expect("a tile definition")
                                .tile_value
                                == 4)
                        {
                            y = 0;
                        }
                        if (self.get_tile_decoration_id(x - 1, z - 1, plane) > 0)
                            && (self
                                .defs
                                .tile_def(self.get_tile_decoration_id(x - 1, z - 1, plane) - 1)
                                .expect("a tile definition")
                                .tile_value
                                == 4)
                        {
                            y = 0;
                        }
                        let v_id: i32 = world_mod.borrow_mut().insert_vertex(x * 128, y, z * 128);
                        let wx: i32 = ((24 + var1) / 48 - 1) * 48 + x;
                        let wz: i32 = ((24 + var5) / 48 - 1) * 48 + z;
                        let mut h: i32 = (wx * 73856093) ^ (wz * 19349663) ^ (plane * 83492791);
                        h ^= ushr(h, 13);
                        let val: i32 = (ushr(h, 4)) % 10 - 5;
                        world_mod.borrow_mut().set_vertex_light_other(v_id, val);
                        z += 1;
                    }
                    x += 1;
                }
                let mut x: i32 = 0;
                while x < (self.size - 1) {
                    let mut z: i32 = 0;
                    while z < (self.size - 1) {
                        let mut color_resource: i32 = self.color_to_resource[(self.get_terrain_colour(x, z)) as usize];
                        let mut res01: i32 = color_resource;
                        let mut default_val: i32 = color_resource;
                        if (plane == 1) || (plane == 2) {
                            color_resource = TRANSPARENT;
                            res01 = TRANSPARENT;
                            default_val = TRANSPARENT;
                        }
                        let mut bridge00_11: i32 = 0;
                        if self.get_tile_decoration_id(x, z, plane) > 0 {
                            let decor_id: i32 = self.get_tile_decoration_id(x, z, plane);
                            let decor_type: i32 =
                                self.defs.tile_def(decor_id - 1).expect("a tile definition").tile_value;
                            let decor_type2: i32 = self.is_tile_type2(x, z, plane, 15282);
                            color_resource = {
                                res01 = self.defs.tile_def(decor_id - 1).expect("a tile definition").colour;
                                res01
                            };
                            if decor_type == 4 {
                                color_resource = 1;
                                res01 = 1;
                                if decor_id == 12 {
                                    color_resource = 31;
                                    res01 = 31;
                                }
                            }
                            if decor_type == 5 {
                                if (self.get_wall_diagonal(x, z) > 0) && (self.get_wall_diagonal(x, z) < 24000) {
                                    if (self.get_tile_decoration_cache_val(x - 1, z, plane, default_val) != TRANSPARENT)
                                        && (self.get_tile_decoration_cache_val(x, z - 1, plane, default_val)
                                            != TRANSPARENT)
                                    {
                                        bridge00_11 = 0;
                                        color_resource =
                                            self.get_tile_decoration_cache_val(x - 1, z, plane, default_val);
                                    } else if (self.get_tile_decoration_cache_val(1 + x, z, plane, default_val)
                                        != TRANSPARENT)
                                        && (self.get_tile_decoration_cache_val(x, 1 + z, plane, default_val)
                                            != TRANSPARENT)
                                    {
                                        res01 = self.get_tile_decoration_cache_val(x + 1, z, plane, default_val);
                                        bridge00_11 = 0;
                                    } else if (self.get_tile_decoration_cache_val(1 + x, z, plane, default_val)
                                        != TRANSPARENT)
                                        && (self.get_tile_decoration_cache_val(x, z - 1, plane, default_val)
                                            != TRANSPARENT)
                                    {
                                        res01 = self.get_tile_decoration_cache_val(x + 1, z, plane, default_val);
                                        bridge00_11 = 1;
                                    } else if (self.get_tile_decoration_cache_val(x - 1, z, plane, default_val)
                                        != TRANSPARENT)
                                        && (self.get_tile_decoration_cache_val(x, z + 1, plane, default_val)
                                            != TRANSPARENT)
                                    {
                                        bridge00_11 = 1;
                                        color_resource =
                                            self.get_tile_decoration_cache_val(x - 1, z, plane, default_val);
                                    }
                                }
                            } else if (decor_type != 2)
                                || ((self.get_wall_diagonal(x, z) > 0) && (self.get_wall_diagonal(x, z) < 24000))
                            {
                                if (decor_type2 != self.is_tile_type2(x - 1, z, plane, 15282))
                                    && (self.is_tile_type2(x, z - 1, plane, 15282) != decor_type2)
                                {
                                    color_resource = default_val;
                                    bridge00_11 = 0;
                                } else if (decor_type2 != self.is_tile_type2(x + 1, z, plane, 15282))
                                    && (self.is_tile_type2(x, z + 1, plane, 15282) != decor_type2)
                                {
                                    bridge00_11 = 0;
                                    res01 = default_val;
                                } else if (decor_type2 != self.is_tile_type2(1 + x, z, plane, 15282))
                                    && (self.is_tile_type2(x, z - 1, plane, 15282) != decor_type2)
                                {
                                    res01 = default_val;
                                    bridge00_11 = 1;
                                } else if (decor_type2 != self.is_tile_type2(x - 1, z, plane, 15282))
                                    && (decor_type2 != self.is_tile_type2(x, 1 + z, plane, 15282))
                                {
                                    color_resource = default_val;
                                    bridge00_11 = 1;
                                }
                            }
                            if self.defs.tile_def(decor_id - 1).expect("a tile definition").object_type != 0 {
                                let t7 = z as usize;
                                self.collision_flags[x as usize][t7] =
                                    self.collision_flags[x as usize][z as usize] | collision_flag::FULL_BLOCK_C;
                            }
                            if self.defs.tile_def(decor_id - 1).expect("a tile definition").tile_value == 2 {
                                let t8 = z as usize;
                                self.collision_flags[x as usize][t8] =
                                    self.collision_flags[x as usize][z as usize] | collision_flag::OBJECT;
                            }
                        }
                        self.draw_minimap_tile(x, z, bridge00_11, res01, color_resource);
                        let slope: i32 = ((self.get_tile_elevation(x + 1, 1 + z) - self.get_tile_elevation(x, z))
                            + self.get_tile_elevation(x, z + 1))
                            - self.get_tile_elevation(x + 1, z);
                        let mut face_indicies: Vec<i32>;
                        if (color_resource == res01) && (slope == 0) {
                            if color_resource != TRANSPARENT {
                                face_indicies = vec![
                                    z - (-(x * self.size) - self.size),
                                    z + x * self.size,
                                    1 + x * self.size + z,
                                    (z - (-(x * self.size) - self.size)) + 1,
                                ];
                                let face_id: i32 = world_mod.borrow_mut().insert_face(
                                    4,
                                    face_indicies,
                                    TRANSPARENT,
                                    color_resource,
                                    false,
                                );
                                self.face_tile_x[face_id as usize] = x;
                                self.face_tile_z[face_id as usize] = z;
                                world_mod.borrow_mut().face_pick_index[face_id as usize] = face_id + 200000;
                            }
                        } else {
                            face_indicies = vec![0; 3_usize];
                            let mut face_indices2: Vec<i32> = vec![0; 3_usize];
                            if bridge00_11 == 0 {
                                if color_resource != TRANSPARENT {
                                    face_indicies[1_usize] = x * self.size + z;
                                    face_indicies[0_usize] = self.size + z + x * self.size;
                                    face_indicies[2_usize] = 1 + z + x * self.size;
                                    let face_id: i32 = world_mod.borrow_mut().insert_face(
                                        3,
                                        face_indicies,
                                        TRANSPARENT,
                                        color_resource,
                                        false,
                                    );
                                    self.face_tile_x[face_id as usize] = x;
                                    self.face_tile_z[face_id as usize] = z;
                                    world_mod.borrow_mut().face_pick_index[face_id as usize] = face_id + 200000;
                                }
                                if res01 != TRANSPARENT {
                                    face_indices2[2_usize] = z + x * self.size + self.size;
                                    face_indices2[1_usize] = (self.size + 1) + x * self.size + z;
                                    face_indices2[0_usize] = 1 + x * self.size + z;
                                    let face_id: i32 =
                                        world_mod.borrow_mut().insert_face(3, face_indices2, TRANSPARENT, res01, false);
                                    self.face_tile_x[face_id as usize] = x;
                                    self.face_tile_z[face_id as usize] = z;
                                    world_mod.borrow_mut().face_pick_index[face_id as usize] = face_id + 200000;
                                }
                            } else {
                                if color_resource != TRANSPARENT {
                                    face_indicies[2_usize] = z + x * self.size;
                                    face_indicies[1_usize] = self.size + x * self.size + z + 1;
                                    face_indicies[0_usize] = 1 + x * self.size + z;
                                    let face_id: i32 = world_mod.borrow_mut().insert_face(
                                        3,
                                        face_indicies,
                                        TRANSPARENT,
                                        color_resource,
                                        false,
                                    );
                                    self.face_tile_x[face_id as usize] = x;
                                    self.face_tile_z[face_id as usize] = z;
                                    world_mod.borrow_mut().face_pick_index[face_id as usize] = 200000 + face_id;
                                }
                                if res01 != TRANSPARENT {
                                    face_indices2[1_usize] = z + x * self.size;
                                    face_indices2[2_usize] = z - (-(x * self.size) - (self.size + 1));
                                    face_indices2[0_usize] = x * self.size + z + self.size;
                                    let face_id: i32 =
                                        world_mod.borrow_mut().insert_face(3, face_indices2, TRANSPARENT, res01, false);
                                    self.face_tile_x[face_id as usize] = x;
                                    self.face_tile_z[face_id as usize] = z;
                                    world_mod.borrow_mut().face_pick_index[face_id as usize] = face_id + 200000;
                                }
                            }
                        }
                        z += 1;
                    }
                    x += 1;
                }
                let mut x: i32 = 1;
                while x < (self.size - 1) {
                    let mut z: i32 = 1;
                    while z < (self.size - 1) {
                        if (self.get_tile_decoration_id(x, z, plane) > 0)
                            && (self
                                .defs
                                .tile_def(self.get_tile_decoration_id(x, z, plane) - 1)
                                .expect("a tile definition")
                                .tile_value
                                == 4)
                        {
                            let tile_decor: i32 = self
                                .defs
                                .tile_def(self.get_tile_decoration_id(x, z, plane) - 1)
                                .expect("a tile definition")
                                .colour;
                            let v00: i32 =
                                world_mod.borrow_mut().insert_vertex(x * 128, -self.get_tile_elevation(x, z), z * 128);
                            let v10: i32 = world_mod.borrow_mut().insert_vertex(
                                (x + 1) * 128,
                                -self.get_tile_elevation(1 + x, z),
                                z * 128,
                            );
                            let v11: i32 = world_mod.borrow_mut().insert_vertex(
                                (1 + x) * 128,
                                -self.get_tile_elevation(x + 1, z + 1),
                                (z + 1) * 128,
                            );
                            let v01: i32 = world_mod.borrow_mut().insert_vertex(
                                x * 128,
                                -self.get_tile_elevation(x, 1 + z),
                                128 + z * 128,
                            );
                            let indices: Vec<i32> = vec![v00, v10, v11, v01];
                            let face_id: i32 =
                                world_mod.borrow_mut().insert_face(4, indices, tile_decor, TRANSPARENT, false);
                            self.face_tile_x[face_id as usize] = x;
                            self.face_tile_z[face_id as usize] = z;
                            world_mod.borrow_mut().face_pick_index[face_id as usize] = face_id + 200000;
                            self.draw_minimap_tile(x, z, 0, tile_decor, tile_decor);
                        } else if (self.get_tile_decoration_id(x, z, plane) == 0)
                            || (self
                                .defs
                                .tile_def(self.get_tile_decoration_id(x, z, plane) - 1)
                                .expect("a tile definition")
                                .tile_value
                                != 3)
                        {
                            if (self.get_tile_decoration_id(x, z + 1, plane) > 0)
                                && (self
                                    .defs
                                    .tile_def(self.get_tile_decoration_id(x, 1 + z, plane) - 1)
                                    .expect("a tile definition")
                                    .tile_value
                                    == 4)
                            {
                                let tile_decor: i32 = self
                                    .defs
                                    .tile_def(self.get_tile_decoration_id(x, z + 1, plane) - 1)
                                    .expect("a tile definition")
                                    .colour;
                                let v00: i32 = world_mod.borrow_mut().insert_vertex(
                                    x * 128,
                                    -self.get_tile_elevation(x, z),
                                    z * 128,
                                );
                                let v10: i32 = world_mod.borrow_mut().insert_vertex(
                                    (x + 1) * 128,
                                    -self.get_tile_elevation(1 + x, z),
                                    z * 128,
                                );
                                let v11: i32 = world_mod.borrow_mut().insert_vertex(
                                    128 + x * 128,
                                    -self.get_tile_elevation(1 + x, z + 1),
                                    (z + 1) * 128,
                                );
                                let v01: i32 = world_mod.borrow_mut().insert_vertex(
                                    x * 128,
                                    -self.get_tile_elevation(x, 1 + z),
                                    z * 128 + 128,
                                );
                                let indices: Vec<i32> = vec![v00, v10, v11, v01];
                                let face_id: i32 =
                                    world_mod.borrow_mut().insert_face(4, indices, tile_decor, TRANSPARENT, false);
                                self.face_tile_x[face_id as usize] = x;
                                self.face_tile_z[face_id as usize] = z;
                                world_mod.borrow_mut().face_pick_index[face_id as usize] = face_id + 200000;
                                self.draw_minimap_tile(x, z, 0, tile_decor, tile_decor);
                            }
                            if (self.get_tile_decoration_id(x, z - 1, plane) > 0)
                                && (self
                                    .defs
                                    .tile_def(self.get_tile_decoration_id(x, z - 1, plane) - 1)
                                    .expect("a tile definition")
                                    .tile_value
                                    == 4)
                            {
                                let tile_decor: i32 = self
                                    .defs
                                    .tile_def(self.get_tile_decoration_id(x, z - 1, plane) - 1)
                                    .expect("a tile definition")
                                    .colour;
                                let v00: i32 = world_mod.borrow_mut().insert_vertex(
                                    x * 128,
                                    -self.get_tile_elevation(x, z),
                                    z * 128,
                                );
                                let v10: i32 = world_mod.borrow_mut().insert_vertex(
                                    (1 + x) * 128,
                                    -self.get_tile_elevation(x + 1, z),
                                    z * 128,
                                );
                                let v11: i32 = world_mod.borrow_mut().insert_vertex(
                                    (1 + x) * 128,
                                    -self.get_tile_elevation(x + 1, z + 1),
                                    (z + 1) * 128,
                                );
                                let v01: i32 = world_mod.borrow_mut().insert_vertex(
                                    x * 128,
                                    -self.get_tile_elevation(x, z + 1),
                                    128 + z * 128,
                                );
                                let indices: Vec<i32> = vec![v00, v10, v11, v01];
                                let face_id: i32 =
                                    world_mod.borrow_mut().insert_face(4, indices, tile_decor, TRANSPARENT, false);
                                self.face_tile_x[face_id as usize] = x;
                                self.face_tile_z[face_id as usize] = z;
                                world_mod.borrow_mut().face_pick_index[face_id as usize] = 200000 + face_id;
                                self.draw_minimap_tile(x, z, 0, tile_decor, tile_decor);
                            }
                            if (self.get_tile_decoration_id(x + 1, z, plane) > 0)
                                && (self
                                    .defs
                                    .tile_def(self.get_tile_decoration_id(x + 1, z, plane) - 1)
                                    .expect("a tile definition")
                                    .tile_value
                                    == 4)
                            {
                                let tile_decor: i32 = self
                                    .defs
                                    .tile_def(self.get_tile_decoration_id(1 + x, z, plane) - 1)
                                    .expect("a tile definition")
                                    .colour;
                                let v00: i32 = world_mod.borrow_mut().insert_vertex(
                                    x * 128,
                                    -self.get_tile_elevation(x, z),
                                    z * 128,
                                );
                                let v10: i32 = world_mod.borrow_mut().insert_vertex(
                                    128 + x * 128,
                                    -self.get_tile_elevation(1 + x, z),
                                    z * 128,
                                );
                                let v11: i32 = world_mod.borrow_mut().insert_vertex(
                                    (1 + x) * 128,
                                    -self.get_tile_elevation(1 + x, 1 + z),
                                    z * 128 + 128,
                                );
                                let v01: i32 = world_mod.borrow_mut().insert_vertex(
                                    x * 128,
                                    -self.get_tile_elevation(x, z + 1),
                                    (1 + z) * 128,
                                );
                                let indices: Vec<i32> = vec![v00, v10, v11, v01];
                                let face_id: i32 =
                                    world_mod.borrow_mut().insert_face(4, indices, tile_decor, TRANSPARENT, false);
                                self.face_tile_x[face_id as usize] = x;
                                self.face_tile_z[face_id as usize] = z;
                                world_mod.borrow_mut().face_pick_index[face_id as usize] = face_id + 200000;
                                self.draw_minimap_tile(x, z, 0, tile_decor, tile_decor);
                            }
                            if (self.get_tile_decoration_id(x - 1, z, plane) > 0)
                                && (self
                                    .defs
                                    .tile_def(self.get_tile_decoration_id(x - 1, z, plane) - 1)
                                    .expect("a tile definition")
                                    .tile_value
                                    == 4)
                            {
                                let tile_decor: i32 = self
                                    .defs
                                    .tile_def(self.get_tile_decoration_id(x - 1, z, plane) - 1)
                                    .expect("a tile definition")
                                    .colour;
                                let v00: i32 = world_mod.borrow_mut().insert_vertex(
                                    x * 128,
                                    -self.get_tile_elevation(x, z),
                                    z * 128,
                                );
                                let v10: i32 = world_mod.borrow_mut().insert_vertex(
                                    (x + 1) * 128,
                                    -self.get_tile_elevation(1 + x, z),
                                    z * 128,
                                );
                                let v11: i32 = world_mod.borrow_mut().insert_vertex(
                                    128 + x * 128,
                                    -self.get_tile_elevation(1 + x, 1 + z),
                                    z * 128 + 128,
                                );
                                let v01: i32 = world_mod.borrow_mut().insert_vertex(
                                    x * 128,
                                    -self.get_tile_elevation(x, z + 1),
                                    (1 + z) * 128,
                                );
                                let indices: Vec<i32> = vec![v00, v10, v11, v01];
                                let face_id: i32 =
                                    world_mod.borrow_mut().insert_face(4, indices, tile_decor, TRANSPARENT, false);
                                self.face_tile_x[face_id as usize] = x;
                                self.face_tile_z[face_id as usize] = z;
                                world_mod.borrow_mut().face_pick_index[face_id as usize] = face_id + 200000;
                                self.draw_minimap_tile(x, z, 0, tile_decor, tile_decor);
                            }
                        }
                        z += 1;
                    }
                    x += 1;
                }
                world_mod.borrow_mut().set_diffuse_light_and_color(-50, -10, -50, 40, 48, true);
                self.model_landscape_grid = self
                    .accumulate()
                    .borrow_mut()
                    .divide_model_by_grid(
                        self.cells_per_side,
                        1536,
                        self.cells_per_side * self.cells_per_side,
                        233,
                        1536,
                        false,
                    )
                    .into_iter()
                    .map(|m| Some(Rc::new(RefCell::new(m))))
                    .collect();
                let mut x: i32 = 0;
                while x < (self.cells_per_side * self.cells_per_side) {
                    self.scene.add_model(self.model_landscape_grid[x as usize].as_ref().expect("a cell"));
                    x += 1;
                }
                let mut x: i32 = 0;
                while x < self.size {
                    let mut z: i32 = 0;
                    while z < self.size {
                        let t9 = z as usize;
                        self.tile_elevation_cache[x as usize][t9] = self.get_tile_elevation(x, z);
                        z += 1;
                    }
                    x += 1;
                }
            }
            self.accumulate().borrow_mut().reset_face_vert_head();
            let wall_color: i32 = 6316128;
            let mut x: i32 = 0;
            while x < (self.size - 1) {
                let mut z: i32 = 0;
                while z < (self.size - 1) {
                    let mut wall: i32 = self.get_vertical_wall(x, z);
                    if (wall > 0)
                        && ((self.defs.door_def(wall - 1).expect("a door definition").unknown == 0)
                            || self.show_invisible_walls)
                    {
                        self.insert_wall_into_model(wall - 1, &self.accumulate(), 1 + x, z, x, -14584, z);
                        if show_wall_on_minimap
                            && (self.defs.door_def(wall - 1).expect("a door definition").door_type != 0)
                        {
                            let t10 = z as usize;
                            self.collision_flags[x as usize][t10] =
                                self.collision_flags[x as usize][z as usize] | collision_flag::WALL_NORTH;
                            if z > 0 {
                                self.collision_flag_bitwise_or(x, z - 1, collision_flag::WALL_SOUTH);
                            }
                        }
                        if show_wall_on_minimap {
                            self.scene.graphics.draw_line_horiz(x * 3, z * 3, 3, wall_color);
                        }
                    }
                    wall = self.get_horizontal_wall(x, z);
                    if (wall > 0)
                        && ((self.defs.door_def(wall - 1).expect("a door definition").unknown == 0)
                            || self.show_invisible_walls)
                    {
                        self.insert_wall_into_model(wall - 1, &self.accumulate(), x, z, x, -14584, 1 + z);
                        if show_wall_on_minimap
                            && (self.defs.door_def(wall - 1).expect("a door definition").door_type != 0)
                        {
                            let t11 = z as usize;
                            self.collision_flags[x as usize][t11] =
                                self.collision_flags[x as usize][z as usize] | collision_flag::WALL_EAST;
                            if x > 0 {
                                self.collision_flag_bitwise_or(x - 1, z, collision_flag::WALL_WEST);
                            }
                        }
                        if show_wall_on_minimap {
                            self.scene.graphics.draw_line_vert(x * 3, z * 3, wall_color, 3);
                        }
                    }
                    wall = self.get_wall_diagonal(x, z);
                    if (wall > 0)
                        && (wall < 12000)
                        && ((self.defs.door_def(wall - 1).expect("a door definition").unknown == 0)
                            || self.show_invisible_walls)
                    {
                        self.insert_wall_into_model(wall - 1, &self.accumulate(), x + 1, z, x, -14584, 1 + z);
                        if show_wall_on_minimap
                            && (self.defs.door_def(wall - 1).expect("a door definition").door_type != 0)
                        {
                            let t12 = z as usize;
                            self.collision_flags[x as usize][t12] =
                                self.collision_flags[x as usize][z as usize] | collision_flag::FULL_BLOCK_B;
                        }
                        if show_wall_on_minimap {
                            self.scene.graphics.set_pixel(x * 3, z * 3, wall_color);
                            self.scene.graphics.set_pixel(1 + x * 3, 1 + z * 3, wall_color);
                            self.scene.graphics.set_pixel(x * 3 + 2, 2 + z * 3, wall_color);
                        }
                    }
                    if (wall > 12000)
                        && (wall < 24000)
                        && ((self.defs.door_def(wall - 12001).expect("a door definition").unknown == 0)
                            || self.show_invisible_walls)
                    {
                        self.insert_wall_into_model(wall - 12001, &self.accumulate(), x, z, x + 1, -14584, 1 + z);
                        if show_wall_on_minimap
                            && (self.defs.door_def(wall - 12001).expect("a door definition").door_type != 0)
                        {
                            let t13 = z as usize;
                            self.collision_flags[x as usize][t13] =
                                self.collision_flags[x as usize][z as usize] | collision_flag::FULL_BLOCK_A;
                        }
                        if show_wall_on_minimap {
                            self.scene.graphics.set_pixel(2 + x * 3, z * 3, wall_color);
                            self.scene.graphics.set_pixel(x * 3 + 1, z * 3 + 1, wall_color);
                            self.scene.graphics.set_pixel(x * 3, 2 + z * 3, wall_color);
                        }
                    }
                    z += 1;
                }
                x += 1;
            }
            self.accumulate().borrow_mut().set_diffuse_light_and_color(-50, -10, -50, 60, 24, false);
            let t14 = plane as usize;
            self.model_wall_grid[t14] = self
                .accumulate()
                .borrow_mut()
                .divide_model_by_grid(
                    self.cells_per_side,
                    1536,
                    self.cells_per_side * self.cells_per_side,
                    338,
                    1536,
                    true,
                )
                .into_iter()
                .map(|m| Some(Rc::new(RefCell::new(m))))
                .collect();
            let mut x: i32 = 0;
            while x < (self.cells_per_side * self.cells_per_side) {
                self.scene.add_model(self.model_wall_grid[plane as usize][x as usize].as_ref().expect("a cell"));
                x += 1;
            }
            self.accumulate().borrow_mut().reset_face_vert_head();
            let mut x: i32 = 0;
            while x < (self.size - 1) {
                let mut z: i32 = 0;
                while z < (self.size - 1) {
                    let mut wall: i32 = self.get_vertical_wall(x, z);
                    if wall > 0 {
                        self.apply_wall_to_elevation_cache(wall - 1, x, z, x + 1, z);
                    }
                    wall = self.get_horizontal_wall(x, z);
                    if wall > 0 {
                        self.apply_wall_to_elevation_cache(wall - 1, x, z, x, z + 1);
                    }
                    wall = self.get_wall_diagonal(x, z);
                    if (wall > 0) && (wall < 12000) {
                        self.apply_wall_to_elevation_cache(wall - 1, x, z, x + 1, z + 1);
                    }
                    if (wall > 12000) && (wall < 24000) {
                        self.apply_wall_to_elevation_cache(wall - 12001, x + 1, z, x, z + 1);
                    }
                    z += 1;
                }
                x += 1;
            }
            let mut x: i32 = 1;
            while x < (self.size - 1) {
                let mut z: i32 = 1;
                while z < (self.size - 1) {
                    let roof: i32 = self.get_wall_roof(x, z);
                    if roof > 0 {
                        let xp1: i32 = x + 1;
                        let xp12: i32 = 1 + x;
                        let zp1: i32 = z + 1;
                        let zp12: i32 = 1 + z;
                        let mut max: i32 = 0;
                        let mut ec00: i32 = self.tile_elevation_cache[x as usize][z as usize];
                        let mut ec10: i32 = self.tile_elevation_cache[xp1 as usize][z as usize];
                        let mut ec11: i32 = self.tile_elevation_cache[xp12 as usize][zp1 as usize];
                        let mut ec01: i32 = self.tile_elevation_cache[x as usize][zp12 as usize];
                        if ec00 > 80000 {
                            ec00 -= 80000;
                        }
                        if ec10 > 80000 {
                            ec10 -= 80000;
                        }
                        if ec11 > 80000 {
                            ec11 -= 80000;
                        }
                        if ec01 > 80000 {
                            ec01 -= 80000;
                        }
                        if ec00 > max {
                            max = ec00;
                        }
                        if max < ec10 {
                            max = ec10;
                        }
                        if max < ec11 {
                            max = ec11;
                        }
                        if max < ec01 {
                            max = ec01;
                        }
                        if max >= 80000 {
                            max -= 80000;
                        }
                        if ec00 < 80000 {
                            self.tile_elevation_cache[x as usize][z as usize] = max;
                        } else {
                            self.tile_elevation_cache[x as usize][z as usize] -= 80000;
                        }
                        if ec10 < 80000 {
                            self.tile_elevation_cache[xp1 as usize][z as usize] = max;
                        } else {
                            self.tile_elevation_cache[xp1 as usize][z as usize] -= 80000;
                        }
                        if ec11 < 80000 {
                            self.tile_elevation_cache[xp12 as usize][zp1 as usize] = max;
                        } else {
                            self.tile_elevation_cache[xp12 as usize][zp1 as usize] -= 80000;
                        }
                        if ec01 < 80000 {
                            self.tile_elevation_cache[x as usize][zp12 as usize] = max;
                        } else {
                            self.tile_elevation_cache[x as usize][zp12 as usize] -= 80000;
                        }
                    }
                    z += 1;
                }
                x += 1;
            }
            let mut x: i32 = 1;
            while x < (self.size - 1) {
                let mut z: i32 = 1;
                while z < (self.size - 1) {
                    let mut roof: i32 = self.get_wall_roof(x, z);
                    if roof > 0 {
                        let x10: i32 = x + 1;
                        let x11: i32 = x + 1;
                        let z11: i32 = 1 + z;
                        let z01: i32 = z + 1;
                        let mut p00x: i32 = x * 128;
                        let mut p00z: i32 = z * 128;
                        let mut p10x: i32 = 128 + p00x;
                        let mut p11z: i32 = 128 + p00z;
                        let mut p01x: i32 = p00x;
                        let mut p10z: i32 = p00z;
                        let mut p11x: i32 = p10x;
                        let mut p01z: i32 = p11z;
                        let mut ec00: i32 = self.tile_elevation_cache[x as usize][z as usize];
                        let mut ec10: i32 = self.tile_elevation_cache[x10 as usize][z as usize];
                        let mut ec11: i32 = self.tile_elevation_cache[x11 as usize][z11 as usize];
                        let mut ec01: i32 = self.tile_elevation_cache[x as usize][z01 as usize];
                        let var32: i32 = self.defs.elevation_def(roof - 1).expect("a elevation definition").unknown1;
                        if self.has_roof_tile(x, z) && (ec00 < 80000) {
                            ec00 += var32 + 80000;
                            self.tile_elevation_cache[x as usize][z as usize] = ec00;
                        }
                        if self.has_roof_tile(x10, z) && (ec10 < 80000) {
                            ec10 += var32 + 80000;
                            self.tile_elevation_cache[x10 as usize][z as usize] = ec10;
                        }
                        if self.has_roof_tile(x11, z11) && (ec11 < 80000) {
                            ec11 += 80000 + var32;
                            self.tile_elevation_cache[x11 as usize][z11 as usize] = ec11;
                        }
                        if ec10 >= 80000 {
                            ec10 -= 80000;
                        }
                        if ec11 >= 80000 {
                            ec11 -= 80000;
                        }
                        if self.has_roof_tile(x, z01) && (ec01 < 80000) {
                            ec01 += var32 + 80000;
                            self.tile_elevation_cache[x as usize][z01 as usize] = ec01;
                        }
                        if ec00 >= 80000 {
                            ec00 -= 80000;
                        }
                        if ec01 >= 80000 {
                            ec01 -= 80000;
                        }
                        let eave_size: i32 = 16;
                        if self.has_roof_strut(x - 1, z) {
                            p00x -= eave_size;
                        }
                        if self.has_roof_strut(x + 1, z) {
                            p00x += eave_size;
                        }
                        if self.has_roof_strut(x, z - 1) {
                            p00z -= eave_size;
                        }
                        if self.has_roof_strut(x, 1 + z) {
                            p00z += eave_size;
                        }
                        if self.has_roof_strut(x10 - 1, z) {
                            p10x -= eave_size;
                        }
                        if self.has_roof_strut(x10 + 1, z) {
                            p10x += eave_size;
                        }
                        if self.has_roof_strut(x10, z - 1) {
                            p10z -= eave_size;
                        }
                        if self.has_roof_strut(x10, z + 1) {
                            p10z += eave_size;
                        }
                        if self.has_roof_strut(x11 - 1, z11) {
                            p11x -= eave_size;
                        }
                        if self.has_roof_strut(1 + x11, z11) {
                            p11x += eave_size;
                        }
                        if self.has_roof_strut(x11, z11 - 1) {
                            p11z -= eave_size;
                        }
                        if self.has_roof_strut(x11, 1 + z11) {
                            p11z += eave_size;
                        }
                        if self.has_roof_strut(x - 1, z01) {
                            p01x -= eave_size;
                        }
                        if self.has_roof_strut(x + 1, z01) {
                            p01x += eave_size;
                        }
                        if self.has_roof_strut(x, z01 - 1) {
                            p01z -= eave_size;
                        }
                        if self.has_roof_strut(x, z01 + 1) {
                            p01z += eave_size;
                        }
                        roof = self.defs.elevation_def(roof - 1).expect("a elevation definition").unknown2;
                        ec10 = -ec10;
                        ec01 = -ec01;
                        ec11 = -ec11;
                        ec00 = -ec00;
                        if (self.get_wall_diagonal(x, z) > 12000)
                            && (self.get_wall_diagonal(x, z) < 24000)
                            && (self.get_wall_roof(x - 1, z - 1) == 0)
                        {
                            let index: Vec<i32> = vec![
                                self.acc_vertex(p11x, ec11, p11z),
                                self.acc_vertex(p01x, ec01, p01z),
                                self.acc_vertex(p10x, ec10, p10z),
                            ];
                            self.accumulate().borrow_mut().insert_face(3, index, roof, TRANSPARENT, false);
                        } else if (self.get_wall_diagonal(x, z) > 12000)
                            && (self.get_wall_diagonal(x, z) < 24000)
                            && (self.get_wall_roof(1 + x, z + 1) == 0)
                        {
                            let index: Vec<i32> = vec![
                                self.acc_vertex(p00x, ec00, p00z),
                                self.acc_vertex(p10x, ec10, p10z),
                                self.acc_vertex(p01x, ec01, p01z),
                            ];
                            self.accumulate().borrow_mut().insert_face(3, index, roof, TRANSPARENT, false);
                        } else if (self.get_wall_diagonal(x, z) > 0)
                            && (self.get_wall_diagonal(x, z) < 12000)
                            && (self.get_wall_roof(x + 1, z - 1) == 0)
                        {
                            let index: Vec<i32> = vec![
                                self.acc_vertex(p01x, ec01, p01z),
                                self.acc_vertex(p00x, ec00, p00z),
                                self.acc_vertex(p11x, ec11, p11z),
                            ];
                            self.accumulate().borrow_mut().insert_face(3, index, roof, TRANSPARENT, false);
                        } else if (self.get_wall_diagonal(x, z) > 0)
                            && (self.get_wall_diagonal(x, z) < 12000)
                            && (self.get_wall_roof(x - 1, 1 + z) == 0)
                        {
                            let index: Vec<i32> = vec![
                                self.acc_vertex(p10x, ec10, p10z),
                                self.acc_vertex(p11x, ec11, p11z),
                                self.acc_vertex(p00x, ec00, p00z),
                            ];
                            self.accumulate().borrow_mut().insert_face(3, index, roof, TRANSPARENT, false);
                        } else if (ec10 == ec00) && (ec11 == ec01) {
                            let index: Vec<i32> = vec![
                                self.acc_vertex(p00x, ec00, p00z),
                                self.acc_vertex(p10x, ec10, p10z),
                                self.acc_vertex(p11x, ec11, p11z),
                                self.acc_vertex(p01x, ec01, p01z),
                            ];
                            self.accumulate().borrow_mut().insert_face(4, index, roof, TRANSPARENT, false);
                        } else if (ec00 == ec01) && (ec11 == ec10) {
                            let index: Vec<i32> = vec![
                                self.acc_vertex(p01x, ec01, p01z),
                                self.acc_vertex(p00x, ec00, p00z),
                                self.acc_vertex(p10x, ec10, p10z),
                                self.acc_vertex(p11x, ec11, p11z),
                            ];
                            self.accumulate().borrow_mut().insert_face(4, index, roof, TRANSPARENT, false);
                        } else {
                            let mut var34: bool = true;
                            if self.get_wall_roof(x - 1, z - 1) > 0 {
                                var34 = false;
                            }
                            if self.get_wall_roof(x + 1, z + 1) > 0 {
                                var34 = false;
                            }
                            if !var34 {
                                let var35: Vec<i32> = vec![
                                    self.acc_vertex(p10x, ec10, p10z),
                                    self.acc_vertex(p11x, ec11, p11z),
                                    self.acc_vertex(p00x, ec00, p00z),
                                ];
                                self.accumulate().borrow_mut().insert_face(3, var35, roof, TRANSPARENT, false);
                                let index2: Vec<i32> = vec![
                                    self.acc_vertex(p01x, ec01, p01z),
                                    self.acc_vertex(p00x, ec00, p00z),
                                    self.acc_vertex(p11x, ec11, p11z),
                                ];
                                self.accumulate().borrow_mut().insert_face(3, index2, roof, TRANSPARENT, false);
                            } else {
                                let index1: Vec<i32> = vec![
                                    self.acc_vertex(p00x, ec00, p00z),
                                    self.acc_vertex(p10x, ec10, p10z),
                                    self.acc_vertex(p01x, ec01, p01z),
                                ];
                                self.accumulate().borrow_mut().insert_face(3, index1, roof, TRANSPARENT, false);
                                let index2: Vec<i32> = vec![
                                    self.acc_vertex(p11x, ec11, p11z),
                                    self.acc_vertex(p01x, ec01, p01z),
                                    self.acc_vertex(p10x, ec10, p10z),
                                ];
                                self.accumulate().borrow_mut().insert_face(3, index2, roof, TRANSPARENT, false);
                            }
                        }
                    }
                    z += 1;
                }
                x += 1;
            }
            self.accumulate().borrow_mut().set_diffuse_light_and_color(-50, -10, -50, 50, 50, true);
            let t15 = plane as usize;
            self.model_roof_grid[t15] = self
                .accumulate()
                .borrow_mut()
                .divide_model_by_grid(
                    self.cells_per_side,
                    1536,
                    self.cells_per_side * self.cells_per_side,
                    169,
                    1536,
                    true,
                )
                .into_iter()
                .map(|m| Some(Rc::new(RefCell::new(m))))
                .collect();
            let mut x: i32 = 0;
            while x < (self.cells_per_side * self.cells_per_side) {
                self.scene.add_model(self.model_roof_grid[plane as usize][x as usize].as_ref().expect("a cell"));
                x += 1;
            }
            if self.model_roof_grid[plane as usize][0].is_none() {
                panic!("null roof!");
            } else {
                let mut x: i32 = 0;
                while x < self.size {
                    let mut z: i32 = 0;
                    while z < self.size {
                        if self.tile_elevation_cache[x as usize][z as usize] >= 80000 {
                            self.tile_elevation_cache[x as usize][z as usize] -= 80000;
                        }
                        z += 1;
                    }
                    x += 1;
                }
            }
        }
    }

    pub fn register_object_dir(&mut self, x: i32, y: i32, dir: i32) {
        if (x < 0) || (x >= self.size) || (y < 0) || (y >= self.size) {
            return;
        }
        self.tile_direction[x as usize][y as usize] = dir as i8 as i32;
    }

    pub fn get_elevation(&self, x: i32, z: i32) -> i32 {
        let x_tile: i32 = x >> 7;
        let z_tile: i32 = z >> 7;
        let mut x_lerp: i32 = 127 & x;
        let mut z_lerp: i32 = 127 & z;
        if (x_tile >= 0) && (z_tile >= 0) && (x_tile < (self.size - 1)) && (z_tile < (self.size - 1)) {
            let tile_corner: i32;
            let d_ex: i32;
            let d_ez: i32;
            if x_lerp <= (128 - z_lerp) {
                tile_corner = self.get_tile_elevation(x_tile, z_tile);
                d_ex = self.get_tile_elevation(1 + x_tile, z_tile) - tile_corner;
                d_ez = self.get_tile_elevation(x_tile, 1 + z_tile) - tile_corner;
            } else {
                tile_corner = self.get_tile_elevation(1 + x_tile, z_tile + 1);
                d_ex = self.get_tile_elevation(x_tile, z_tile + 1) - tile_corner;
                d_ez = self.get_tile_elevation(1 + x_tile, z_tile) - tile_corner;
                x_lerp = 128 - x_lerp;
                z_lerp = 128 - z_lerp;
            }
            (d_ez * z_lerp) / 128 + tile_corner + (d_ex * x_lerp) / 128
        } else {
            0
        }
    }

    fn get_terrain_colour(&self, mut tile_x: i32, mut tile_z: i32) -> i32 {
        if (tile_x >= 0) && (tile_x < self.size) && (tile_z >= 0) && (tile_z < self.size) {
            let chunk: i32 = (tile_z / 48) * self.span + tile_x / 48;
            tile_x %= 48;
            tile_z %= 48;
            i32::from(self.tile(chunk, tile_x, tile_z).ground_texture) & 0xff
        } else {
            0
        }
    }

    fn get_tile_decoration_cache_val(&self, x_tile: i32, z_tile: i32, plane: i32, default_val: i32) -> i32 {
        let id: i32 = self.get_tile_decoration_id(x_tile, z_tile, plane);
        if id == 0 {
            return default_val;
        }
        self.defs.tile_def(id - 1).expect("a tile definition").colour
    }

    fn get_tile_decoration_id(&self, mut x_tile: i32, mut z_tile: i32, _plane: i32) -> i32 {
        if (x_tile >= 0) && (x_tile < self.size) && (z_tile >= 0) && (z_tile < self.size) {
            let chunk: i32 = (z_tile / 48) * self.span + x_tile / 48;
            x_tile %= 48;
            z_tile %= 48;
            i32::from(self.tile(chunk, x_tile, z_tile).ground_overlay) & 0xFF
        } else {
            0
        }
    }

    fn get_tile_direction(&self, x_tile: i32, z_tile: i32) -> i32 {
        if (x_tile >= 0) && (x_tile < self.size) && (z_tile >= 0) && (z_tile < self.size) {
            self.tile_direction[x_tile as usize][z_tile as usize]
        } else {
            0
        }
    }

    fn get_tile_elevation(&self, mut x_tile: i32, mut z_tile: i32) -> i32 {
        if (x_tile >= 0) && (x_tile < self.size) && (z_tile >= 0) && (z_tile < self.size) {
            let region: i32 = (z_tile / 48) * self.span + x_tile / 48;
            x_tile %= 48;
            z_tile %= 48;
            (i32::from(self.tile(region, x_tile, z_tile).ground_elevation) & 0xff) * 3
        } else {
            0
        }
    }

    fn get_wall_diagonal(&self, mut tile_x: i32, mut tile_z: i32) -> i32 {
        if (tile_x >= 0) && (tile_x < self.size) && (tile_z >= 0) && (tile_z < self.size) {
            let chunk: i32 = (tile_z / 48) * self.span + tile_x / 48;
            tile_x %= 48;
            tile_z %= 48;
            self.tile(chunk, tile_x, tile_z).diagonal_walls
        } else {
            0
        }
    }

    fn get_vertical_wall(&self, mut tile_x: i32, mut tile_z: i32) -> i32 {
        if (tile_x >= 0) && (tile_x < self.size) && (tile_z >= 0) && (tile_z < self.size) {
            let chunk: i32 = (tile_z / 48) * self.span + tile_x / 48;
            tile_x %= 48;
            tile_z %= 48;
            i32::from(self.tile(chunk, tile_x, tile_z).vertical_wall) & 0xff
        } else {
            0
        }
    }

    fn get_horizontal_wall(&self, mut x_tile: i32, mut z_tile: i32) -> i32 {
        if (x_tile >= 0) && (x_tile < self.size) && (z_tile >= 0) && (z_tile < self.size) {
            let chunk: i32 = (z_tile / 48) * self.span + x_tile / 48;
            x_tile %= 48;
            z_tile %= 48;
            i32::from(self.tile(chunk, x_tile, z_tile).horizontal_wall) & 0xFF
        } else {
            0
        }
    }

    pub fn wall_blocks_lower_x(&self, x: i32, z: i32) -> bool {
        self.blocks(self.get_horizontal_wall(x, z))
    }

    pub fn wall_blocks_lower_z(&self, x: i32, z: i32) -> bool {
        self.blocks(self.get_vertical_wall(x, z))
    }

    fn blocks(&self, wall: i32) -> bool {
        (wall > 0) && (self.defs.door_def(wall - 1).expect("a door definition").door_type != 0)
    }

    pub fn get_wall_roof(&self, mut tile_x: i32, mut tile_z: i32) -> i32 {
        if (tile_x >= 0) && (tile_x < self.size) && (tile_z >= 0) && (tile_z < self.size) {
            let chunk: i32 = (tile_z / 48) * self.span + tile_x / 48;
            tile_x %= 48;
            tile_z %= 48;
            i32::from(self.tile(chunk, tile_x, tile_z).roof_texture)
        } else {
            0
        }
    }

    fn has_roof_strut(&self, tile_x: i32, tile_z: i32) -> bool {
        (self.get_wall_roof(tile_x, tile_z) <= 0)
            && (self.get_wall_roof(tile_x - 1, tile_z) <= 0)
            && (self.get_wall_roof(tile_x - 1, tile_z - 1) <= 0)
            && (self.get_wall_roof(tile_x, tile_z - 1) <= 0)
    }

    fn has_roof_tile(&self, tile_x: i32, tile_z: i32) -> bool {
        (self.get_wall_roof(tile_x, tile_z) > 0)
            && (self.get_wall_roof(tile_x - 1, tile_z) > 0)
            && (self.get_wall_roof(tile_x - 1, tile_z - 1) > 0)
            && (self.get_wall_roof(tile_x, tile_z - 1) > 0)
    }

    fn insert_wall_into_model(
        &mut self,
        var1: i32,
        model: &ModelRef,
        t2_x: i32,
        t1_z: i32,
        t1_x: i32,
        var6: i32,
        t2_z: i32,
    ) {
        self.set_vertex_light_other(t1_x, t1_z, 40);
        self.set_vertex_light_other(t2_x, t2_z, 40);
        let height: i32 = self.defs.door_def(var1).expect("a door definition").wall_object_height;
        let front_tex: i32 = self.defs.door_def(var1).expect("a door definition").model_var2;
        if var6 != -14584 {
            self.get_terrain_colour(104_i32, -113);
        }
        let back_tex: i32 = self.defs.door_def(var1).expect("a door definition").model_var3;
        let x1: i32 = t1_x * 128;
        let z1: i32 = t1_z * 128;
        let x2: i32 = t2_x * 128;
        let z2: i32 = t2_z * 128;
        let v1: i32 =
            model.borrow_mut().insert_vertex(x1, -self.tile_elevation_cache[t1_x as usize][t1_z as usize], z1);
        let v2: i32 =
            model.borrow_mut().insert_vertex(x1, -self.tile_elevation_cache[t1_x as usize][t1_z as usize] - height, z1);
        let v3: i32 =
            model.borrow_mut().insert_vertex(x2, -height - self.tile_elevation_cache[t2_x as usize][t2_z as usize], z2);
        let v4: i32 =
            model.borrow_mut().insert_vertex(x2, -self.tile_elevation_cache[t2_x as usize][t2_z as usize], z2);
        let var19: Vec<i32> = vec![v1, v2, v3, v4];
        let face: i32 = model.borrow_mut().insert_face(4, var19, front_tex, back_tex, false);
        if self.defs.door_def(var1).expect("a door definition").unknown == 5 {
            model.borrow_mut().face_pick_index[face as usize] = 30000 + var1;
        } else {
            model.borrow_mut().face_pick_index[face as usize] = 0;
        }
    }

    fn is_tile_type2(&self, x_tile: i32, z_tile: i32, plane: i32, _var3: i32) -> i32 {
        let id: i32 = self.get_tile_decoration_id(x_tile, z_tile, plane);
        if id == 0 {
            -1
        } else {
            let kind: i32 = self.defs.tile_def(id - 1).expect("a tile definition").tile_value;
            if kind != 2 { 0 } else { 1 }
        }
    }

    pub fn load_sections(&mut self, world_x: i32, world_z: i32, plane: i32) {
        self.reset_models();
        let x: i32 = (24 + world_x) / 48;
        self.generate_landscape_model(world_x, 122, true, plane, world_z);
        let z: i32 = (24 + world_z) / 48;
        if plane == 0 {
            self.generate_landscape_model(world_x, 112, false, 1, world_z);
            self.generate_landscape_model(world_x, 69, false, 2, world_z);
            self.load_sectors(plane, x, z);
            self.set_tile_decoration_on_bridge();
        }
    }

    fn reset_models(&mut self) {
        let remove_all_objects_on_reset: bool = true;
        if remove_all_objects_on_reset {
            self.scene.remove_all_game_objects(false);
        }
        let mut j: i32 = 0;
        while j < (self.cells_per_side * self.cells_per_side) {
            self.model_landscape_grid[j as usize] = None;
            let mut i: i32;
            i = 0;
            while i < 4 {
                self.model_wall_grid[i as usize][j as usize] = None;
                i += 1;
            }
            i = 0;
            while i < 4 {
                self.model_roof_grid[i as usize][j as usize] = None;
                i += 1;
            }
            j += 1;
        }
    }

    fn set_tile_decoration(&mut self, mut x_tile: i32, mut z_tile: i32, val: i32) {
        if (x_tile >= 0) && (x_tile < self.size) && (z_tile >= 0) && (z_tile < self.size) {
            let chunk: i32 = (z_tile / 48) * self.span + x_tile / 48;
            x_tile %= 48;
            z_tile %= 48;
            self.tile_mut(chunk, x_tile, z_tile).ground_overlay = val as i8;
        }
    }

    fn set_tile_decoration_on_bridge(&mut self) {
        let mut x: i32 = 0;
        while x < self.size {
            let mut z: i32 = 0;
            while z < self.size {
                if self.get_tile_decoration_id(x, z, 0) == 250 {
                    if ((x % 48) == 47)
                        && (x < (self.size - 1))
                        && (self.get_tile_decoration_id(x + 1, z, 0) != 250)
                        && (self.get_tile_decoration_id(1 + x, z, 0) != 2)
                    {
                        self.set_tile_decoration(x, z, 9);
                    } else if ((z % 48) == 47)
                        && (z < (self.size - 1))
                        && (self.get_tile_decoration_id(x, z + 1, 0) != 250)
                        && (self.get_tile_decoration_id(x, 1 + z, 0) != 2)
                    {
                        self.set_tile_decoration(x, z, 9);
                    } else {
                        self.set_tile_decoration(x, z, 2);
                    }
                }
                z += 1;
            }
            x += 1;
        }
    }

    fn set_vertex_light_area(&mut self, tile_x: i32, tile_z: i32, width: i32, height: i32) {
        if (tile_x >= 1) && (tile_z >= 1) && ((width + tile_x) < self.size) && ((height + tile_z) < self.size) {
            let mut x: i32 = tile_x;
            while x <= (width + tile_x) {
                let mut z: i32 = tile_z;
                while (tile_z + height) >= z {
                    let flag00: i32 = collision_flag::FULL_BLOCK_C
                        | collision_flag::FULL_BLOCK_B
                        | collision_flag::WALL_NORTH
                        | collision_flag::WALL_EAST;
                    let flag10: i32 = collision_flag::FULL_BLOCK_C
                        | collision_flag::FULL_BLOCK_A
                        | collision_flag::WALL_WEST
                        | collision_flag::WALL_NORTH;
                    let flag01: i32 = collision_flag::FULL_BLOCK_C
                        | collision_flag::FULL_BLOCK_A
                        | collision_flag::WALL_SOUTH
                        | collision_flag::WALL_EAST;
                    let flag11: i32 = collision_flag::FULL_BLOCK_C
                        | collision_flag::FULL_BLOCK_B
                        | collision_flag::WALL_WEST
                        | collision_flag::WALL_SOUTH;
                    if ((flag00 & self.collision_flag_safe(x, z)) == 0)
                        && ((flag10 & self.collision_flag_safe(x - 1, z)) == 0)
                        && ((self.collision_flag_safe(x, z - 1) & flag01) == 0)
                        && ((self.collision_flag_safe(x - 1, z - 1) & flag11) == 0)
                    {
                        self.set_vertex_light_other(x, z, 0);
                    } else {
                        self.set_vertex_light_other(x, z, 35);
                    }
                    z += 1;
                }
                x += 1;
            }
        }
    }

    fn set_vertex_light_other(&mut self, x: i32, z: i32, light: i32) {
        let chunk_x: i32 = x / 12;
        let chunk_z: i32 = z / 12;
        let chunk_xm1: i32 = (x - 1) / 12;
        let chunk_zm1: i32 = (z - 1) / 12;
        self.set_vertex_light_other_in(chunk_x, chunk_z, x, z, light);
        if chunk_x != chunk_xm1 {
            self.set_vertex_light_other_in(chunk_xm1, chunk_z, x, z, light);
        }
        if chunk_zm1 != chunk_z {
            self.set_vertex_light_other_in(chunk_x, chunk_zm1, x, z, light);
        }
        if (chunk_xm1 != chunk_x) && (chunk_z != chunk_zm1) {
            self.set_vertex_light_other_in(chunk_xm1, chunk_zm1, x, z, light);
        }
    }

    fn set_vertex_light_other_in(&mut self, chunk_x: i32, chunk_z: i32, tile_x: i32, tile_z: i32, light: i32) {
        let m = self.model_landscape_grid[(chunk_x + chunk_z * self.cells_per_side) as usize]
            .clone()
            .expect("a landscape cell");
        let mut m = m.borrow_mut();
        let mut id: i32 = 0;
        while m.vert_head > id {
            if (m.vert_x[id as usize] == (tile_x * 128)) && ((tile_z * 128) == m.vert_z[id as usize]) {
                m.set_vertex_light_other(id, light);
                return;
            }
            id += 1;
        }
    }
}

/// `blankSection` (World.java:1630): a sector with the overlay an absent one has.
fn blank_section(height: i32) -> Sector {
    let mut s = Sector::new();
    if height == 0 || height == 3 {
        for i in 0..2304 {
            s.tile_at_mut(i).ground_overlay = if height == 0 { -6 } else { 8 };
        }
    }
    s
}
