//! `orsc.graphics.three.Buildings`: the buildings of a [`World`]'s shown floor, whose roofs can be opened one building
//! at a time. A building is a run of tiles, joined side to side where no landscape wall blocks the way between them,
//! that are roofed or indoors on that floor; a tile is indoors where the client hides its roofs for a player standing
//! on it (World.java:636, mudclient.java:4945). Opening a building hides what the client hides for a player inside:
//! the floor's roofs over it and the walls and roofs of the two storeys above.

use std::collections::VecDeque;

use crate::three::collision_flag;
use crate::three::scene::{ModelRef, TRANSPARENT};
use crate::three::world::World;

const TILE: i32 = 128;
const INDOORS: i32 = collision_flag::OBJECT;

struct Hidden {
    model: ModelRef,
    face: usize,
    front: i32,
    back: i32,
}

pub struct Buildings {
    size: i32,
    /// Each tile's building, `x * size + z`; -1 for none.
    building: Vec<i32>,
    indoors: Vec<bool>,
    /// Each building's faces.
    faces: Vec<Vec<(ModelRef, usize)>>,
    hidden: Vec<Hidden>,
}

impl Buildings {
    /// `Buildings(world, floor)` (Buildings.java:38): the buildings of `floor`, the floor `world` last loaded.
    pub fn new(world: &World, floor: i32) -> Buildings {
        let size = world.collision_flags.len() as i32;
        let n = (size * size) as usize;
        let mut b =
            Buildings { size, building: vec![-1; n], indoors: vec![false; n], faces: Vec::new(), hidden: Vec::new() };
        for x in 0..size {
            for z in 0..size {
                b.indoors[(x * size + z) as usize] = (world.collision_flags[x as usize][z as usize] & INDOORS) != 0;
            }
        }
        let mut queue = VecDeque::new();
        for x in 0..size {
            for z in 0..size {
                if b.building[(x * size + z) as usize] >= 0 || !inside(world, x, z) {
                    continue;
                }
                let id = b.faces.len() as i32;
                b.faces.push(Vec::new());
                b.building[(x * size + z) as usize] = id;
                queue.push_back(x * size + z);
                while let Some(t) = queue.pop_front() {
                    let tx = t / size;
                    let tz = t % size;
                    if !world.wall_blocks_lower_x(tx, tz) {
                        b.join(world, &mut queue, id, tx - 1, tz);
                    }
                    if tx + 1 < size && !world.wall_blocks_lower_x(tx + 1, tz) {
                        b.join(world, &mut queue, id, tx + 1, tz);
                    }
                    if !world.wall_blocks_lower_z(tx, tz) {
                        b.join(world, &mut queue, id, tx, tz - 1);
                    }
                    if tz + 1 < size && !world.wall_blocks_lower_z(tx, tz + 1) {
                        b.join(world, &mut queue, id, tx, tz + 1);
                    }
                }
            }
        }
        let mut f = floor;
        while f <= floor + 2 && (f as usize) < world.model_roof_grid.len() {
            b.collect(&world.model_roof_grid[f as usize]);
            if f > floor {
                b.collect(&world.model_wall_grid[f as usize]);
            }
            f += 1;
        }
        b
    }

    /// `indoorsAt`: the building whose roofs a player on tile `x, z` opens; -1 where the tile is not indoors.
    pub fn indoors_at(&self, x: i32, z: i32) -> i32 {
        if x < 0 || z < 0 || x >= self.size || z >= self.size {
            return -1;
        }
        let i = (x * self.size + z) as usize;
        if self.indoors[i] { self.building[i] } else { -1 }
    }

    /// `open`: hides building `id`'s faces until [`Buildings::close_all`].
    pub fn open(&mut self, id: i32) {
        for (m, face) in &self.faces[id as usize] {
            let mut model = m.borrow_mut();
            let (front, back) = (model.face_texture_front[*face], model.face_texture_back[*face]);
            if front == TRANSPARENT && back == TRANSPARENT {
                continue;
            }
            self.hidden.push(Hidden { model: m.clone(), face: *face, front, back });
            model.face_texture_front[*face] = TRANSPARENT;
            model.face_texture_back[*face] = TRANSPARENT;
        }
    }

    /// `closeAll`: shows every face [`Buildings::open`] hid.
    pub fn close_all(&mut self) {
        for h in &self.hidden {
            let mut model = h.model.borrow_mut();
            model.face_texture_front[h.face] = h.front;
            model.face_texture_back[h.face] = h.back;
        }
        self.hidden.clear();
    }

    fn join(&mut self, world: &World, queue: &mut VecDeque<i32>, id: i32, x: i32, z: i32) {
        if x < 0
            || z < 0
            || x >= self.size
            || z >= self.size
            || self.building[(x * self.size + z) as usize] >= 0
            || !inside(world, x, z)
        {
            return;
        }
        self.building[(x * self.size + z) as usize] = id;
        queue.push_back(x * self.size + z);
    }

    /// `collect`: files each face of `models` under the buildings of the tiles at its centre, both sides of an edge.
    fn collect(&mut self, models: &[Option<ModelRef>]) {
        for m in models.iter().flatten() {
            let model = m.borrow();
            for face in 0..model.face_head as usize {
                let verts = &model.face_indices[face];
                let n = model.face_index_count[face];
                let mut sx: i64 = 0;
                let mut sz: i64 = 0;
                for &v in &verts[..n as usize] {
                    sx += i64::from(model.vert_x[v as usize]);
                    sz += i64::from(model.vert_z[v as usize]);
                }
                let cx = (sx / i64::from(n)) as i32;
                let cz = (sz / i64::from(n)) as i32;
                let mut last = -1;
                for dx in [-1, 1] {
                    for dz in [-1, 1] {
                        let x = (cx + dx).div_euclid(TILE);
                        let z = (cz + dz).div_euclid(TILE);
                        let id = if x < 0 || z < 0 || x >= self.size || z >= self.size {
                            -1
                        } else {
                            self.building[(x * self.size + z) as usize]
                        };
                        if id >= 0 && id != last {
                            self.faces[id as usize].push((m.clone(), face));
                            last = id;
                        }
                    }
                }
            }
        }
    }
}

fn inside(world: &World, x: i32, z: i32) -> bool {
    (world.collision_flags[x as usize][z as usize] & INDOORS) != 0 || world.get_wall_roof(x, z) > 0
}
