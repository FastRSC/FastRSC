//! `LandscapeSectorProvider`: the renderer's sectors from a [`LandscapeSource`] rather than the client cache's own
//! landscape file, leaving out, when asked, the walls of given boundary placements.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use fastrsc_client_render::model::{Sector, Tile};
use fastrsc_client_render::three::world::SectorProvider;
use fastrsc_game_data::defs::boundary_locs;
use fastrsc_game_data::landscape::LandscapeSource;

pub struct LandscapeSectorProvider {
    landscape: Rc<LandscapeSource>,
    strip: HashMap<i64, Vec<i32>>,
    stripping: bool,
}

impl LandscapeSectorProvider {
    pub fn new(landscape: Rc<LandscapeSource>) -> LandscapeSectorProvider {
        LandscapeSectorProvider { landscape, strip: HashMap::new(), stripping: true }
    }

    /// `setStripping`: whether the walls named by [`LandscapeSectorProvider::strip_boundaries`] are left out of
    /// sectors served from now on. Terrain must be built with it off: the client splits a floor tile crossed by a
    /// diagonal wall into two colours (World.java:584).
    pub fn set_stripping(&mut self, on: bool) {
        self.stripping = on;
    }

    /// `stripBoundaries`: boundary placements, in server coordinates, whose walls stripping leaves out.
    pub fn strip_boundaries(&mut self, locs: &[boundary_locs::Loc]) {
        for loc in locs {
            let floor = loc.pos.y / 944;
            let z_local = loc.pos.y % 944;
            let world_x = loc.pos.x + 2304;
            let world_z = z_local + 1776;
            let sx = world_x / 48;
            let sy = world_z / 48;
            let lx = world_x % 48;
            let lz = world_z % 48;
            let key = (i64::from(floor) << 40) | (i64::from(sx) << 20) | i64::from(sy);
            self.strip.entry(key).or_default().push(lx * 48 * 8 + lz * 8 + (loc.direction & 7));
        }
    }

    /// `getSection` (LandscapeSectorProvider.java:61).
    pub fn get_section(&mut self, height: i32, section_x: i32, section_y: i32) -> Option<Sector> {
        let mut raw = self.landscape.sector(height, section_x, section_y).expect("a readable landscape")?;
        let key = (i64::from(height) << 40) | (i64::from(section_x) << 20) | i64::from(section_y);
        if self.stripping
            && let Some(edges) = self.strip.get(&key)
        {
            // The source reads a fresh sector a call, so zeroing its walls changes no other load.
            for &packed in edges {
                let lx = packed / (48 * 8);
                let lz = (packed / 8) % 48;
                let dir = packed & 7;
                let i = (lx * 48 + lz) as usize;
                if dir == 0 {
                    raw.vertical_wall[i] = 0;
                } else if dir == 1 {
                    raw.horizontal_wall[i] = 0;
                } else {
                    raw.diagonal_walls[i] = 0;
                }
            }
        }
        let mut sector = Sector::new();
        for x in 0..48 {
            for z in 0..48 {
                let i = (x * 48 + z) as usize;
                sector.set_tile(
                    x,
                    z,
                    Tile {
                        ground_elevation: raw.ground_elevation[i] as i8,
                        ground_texture: raw.ground_texture[i] as i8,
                        ground_overlay: raw.ground_overlay[i] as i8,
                        roof_texture: raw.roof_texture[i] as i8,
                        horizontal_wall: raw.horizontal_wall[i] as i8,
                        vertical_wall: raw.vertical_wall[i] as i8,
                        diagonal_walls: raw.diagonal_walls[i],
                    },
                );
            }
        }
        Some(sector)
    }
}

/// The provider as a world holds it, shared with the bake that turns its stripping on and off.
pub struct Shared(pub Rc<RefCell<LandscapeSectorProvider>>);

impl SectorProvider for Shared {
    fn get_section(&mut self, height: i32, section_x: i32, section_y: i32) -> Option<Sector> {
        self.0.borrow_mut().get_section(height, section_x, section_y)
    }
}
