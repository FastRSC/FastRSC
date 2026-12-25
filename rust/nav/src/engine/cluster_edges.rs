//! `ClusterEdges`: one cluster's walk graph, baked once from the static map: per cell, a mask of the neighbours a
//! single step reaches. Bit `d` is the neighbour at `(DX[d], DY[d])`, so `d = (dy + 1) * 3 + (dx + 1)`, [`CENTRE`] is
//! never set and `8 - d` is the opposite direction. Steps that leave the cluster are cleared, so a set bit always
//! names a cell of the same grid, [`STEP`]`[d]` cells away, and a sweep needs no bounds test.

use fastrsc_game_data::world::collision_map::CollisionMap;

use super::cluster_geometry::{self, CLUSTER_SIZE};

pub const DIRS: usize = 9;
pub const CENTRE: usize = 4;
pub const FEASIBLE_MASK: i32 = 0x1FF;

pub const DX: [i32; DIRS] = [-1, 0, 1, -1, 0, 1, -1, 0, 1];
pub const DY: [i32; DIRS] = [-1, -1, -1, 0, 0, 0, 1, 1, 1];

/// Each direction's offset between cell indices of a cluster's row-major grid.
pub const STEP: [i32; DIRS] = {
    let mut s = [0; DIRS];
    let mut d = 0;
    while d < DIRS {
        s[d] = DY[d] * CLUSTER_SIZE + DX[d];
        d += 1;
    }
    s
};

pub struct ClusterEdges {
    /// Per cell, row-major: bit `d` when the step from it to its neighbour at `d` is legal.
    pub out: Vec<i32>,
    /// Per cell: bit `d` when its neighbour at `d` can step into it.
    pub in_: Vec<i32>,
}

impl ClusterEdges {
    pub fn build(map: &CollisionMap, cluster: i32) -> ClusterEdges {
        let cs = CLUSTER_SIZE;
        let cells = (cs * cs) as usize;
        let x_min = cluster_geometry::min_x(cluster);
        let y_min = cluster_geometry::min_y(cluster);
        let mut out = vec![0; cells];
        let mut in_ = vec![0; cells];
        for ly in 0..cs {
            for lx in 0..cs {
                let l = (ly * cs + lx) as usize;
                let x = x_min + lx;
                let y = y_min + ly;
                let mut mask = 0;
                for d in 0..DIRS {
                    if d == CENTRE {
                        continue;
                    }
                    let nlx = lx + DX[d];
                    let nly = ly + DY[d];
                    if nlx < 0 || nlx >= cs || nly < 0 || nly >= cs {
                        continue;
                    }
                    if !can_step(map, x, y, x_min + nlx, y_min + nly) {
                        continue;
                    }
                    mask |= 1 << d;
                }
                out[l] = mask;
            }
        }
        // The transpose of out, not a second pass over the map.
        for l in 0..cells as i32 {
            let lx = l % cs;
            let ly = l / cs;
            let mut mask = 0;
            for d in 0..DIRS {
                if d == CENTRE {
                    continue;
                }
                let nlx = lx + DX[d];
                let nly = ly + DY[d];
                if nlx < 0 || nlx >= cs || nly < 0 || nly >= cs {
                    continue;
                }
                let opposite = 8 - d;
                let n_out = out[(nly * cs + nlx) as usize];
                if n_out & (1 << opposite) == 0 {
                    continue;
                }
                mask |= 1 << d;
            }
            in_[l as usize] = mask;
        }
        ClusterEdges { out, in_ }
    }
}

/// `CollisionMap::can_step` with no overlay and no occupancy: the answer every mask is baked from.
pub fn can_step(map: &CollisionMap, ax: i32, ay: i32, bx: i32, by: i32) -> bool {
    map.can_step(ax, ay, bx, by)
}
