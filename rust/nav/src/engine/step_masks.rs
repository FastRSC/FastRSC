//! `StepMasks`: every tile's legal single steps on the static map, as a mask in [`cluster_edges`]' direction
//! numbering, but with the steps that leave a cluster kept: what a search that crosses clusters (`LocalField`,
//! `FlatWalk`) reads instead of asking `CollisionMap::can_step` eight times a tile. Baked a cluster at a time on first
//! ask and kept; safe for concurrent use.

use std::sync::OnceLock;

use fastrsc_game_data::world::collision_map::CollisionMap;

use super::cluster_edges::{self, CENTRE, DIRS, DX, DY};
use super::cluster_geometry::{self, CLUSTER_SIZE, TOTAL_CLUSTERS};

pub struct StepMasks<'a> {
    map: &'a CollisionMap,
    clusters: Vec<OnceLock<Vec<i16>>>,
}

impl<'a> StepMasks<'a> {
    pub fn new(map: &'a CollisionMap) -> StepMasks<'a> {
        StepMasks { map, clusters: (0..TOTAL_CLUSTERS).map(|_| OnceLock::new()).collect() }
    }

    /// The steps out of `(x, y)`, which must be in bounds.
    pub fn at(&self, x: i32, y: i32) -> i32 {
        let c = cluster_geometry::cluster_of(x, y);
        let masks = self.clusters[c as usize].get_or_init(|| self.bake(c));
        let i = (y - cluster_geometry::min_y(c)) * CLUSTER_SIZE + (x - cluster_geometry::min_x(c));
        masks[i as usize] as i32
    }

    fn bake(&self, cluster: i32) -> Vec<i16> {
        let cs = CLUSTER_SIZE;
        let x0 = cluster_geometry::min_x(cluster);
        let y0 = cluster_geometry::min_y(cluster);
        let mut masks = vec![0i16; (cs * cs) as usize];
        for ly in 0..cs {
            for lx in 0..cs {
                let x = x0 + lx;
                let y = y0 + ly;
                // A cluster's grid runs past the map's edge and its floor's last row: those tiles are none of its own.
                if !self.map.in_bounds(x, y) || cluster_geometry::cluster_of(x, y) != cluster {
                    continue;
                }
                let mut mask = 0;
                for d in 0..DIRS {
                    let nx = x + DX[d];
                    let ny = y + DY[d];
                    if d != CENTRE && self.map.in_bounds(nx, ny) && cluster_edges::can_step(self.map, x, y, nx, ny) {
                        mask |= 1 << d;
                    }
                }
                masks[(ly * cs + lx) as usize] = mask as i16;
            }
        }
        masks
    }
}
