//! `DangerField`: one danger class's view of the [`DangerMap`]: its gate applied at one rung and its base scaled by
//! one weight. A tile is charged its base times the scale where the rung's level is below the tile's ceiling, else
//! nothing ([`DangerField::penalty_at`]); charges are weight in deci-tick units, never time. Every bot on a rung shares
//! one view, and every cache keyed on its [`DangerField::signature`]. Immutable but for the intra matrices it builds on
//! demand; safe for concurrent use.

use std::sync::{Arc, OnceLock};

use fastrsc_game_data::world::collision_map::CollisionMap;

use super::DangerClass;
use super::cluster_geometry::{self, CLUSTER_SIZE, CLUSTERS_X, TOTAL_CLUSTERS};
use super::cluster_graph::ClusterGraph;
use super::danger_map::{self, DangerMap};

const SCALE_BITS: i32 = 11;

/// A cluster's danger-aware matrices, `[weights, times]`.
type ViewMatrices = Arc<[Vec<i32>; 2]>;

pub struct DangerField {
    map: Arc<DangerMap>,
    gate_cl: i32,
    scale: i32,
    danger_class: DangerClass,
    signature: i32,
    cluster_penalty: Vec<i32>,
    charges: Vec<bool>,
    any_danger: bool,
    view_sig: Vec<i32>,
    /// Per cluster, its danger-aware matrices `[weights, times]`; none where nothing is charged anywhere.
    danger_intra: Option<Vec<OnceLock<ViewMatrices>>>,
}

impl DangerField {
    /// `weight` is clamped to [0, 1000]; 0 charges nothing.
    pub fn new(map: Arc<DangerMap>, rung: i32, weight: i32) -> DangerField {
        let gate_cl = map.representative_cl(rung);
        let scale = clamp_weight(weight);
        let signature = ((rung + 1) << SCALE_BITS) | scale;
        let total = map.cluster_count() as usize;
        let mut pen = vec![0; total];
        let mut charging = vec![false; total];
        let mut any = false;
        if scale != 0 && map.any() {
            let cs = CLUSTER_SIZE;
            for c in 0..total as i32 {
                if !map.cluster_has_danger(c) {
                    continue;
                }
                let mut sum: i64 = 0;
                for i in 0..cs * cs {
                    if gate_cl < map.ceiling_at(c, i) {
                        sum += map.raw_base_at(c, i) as i64;
                    }
                }
                if sum > 0 {
                    charging[c as usize] = true;
                    pen[c as usize] = danger_map::CLUSTER_CAP.min(sum / danger_map::CLUSTER_DIVISOR) as i32;
                    any = true;
                }
            }
        }
        let mut view_sig = vec![0; total];
        for c in 0..total {
            if pen[c] != 0 {
                view_sig[c] = ((map.view_of(c as i32, gate_cl) + 1) << SCALE_BITS) | scale;
            }
        }
        let danger_intra = any.then(|| (0..TOTAL_CLUSTERS).map(|_| OnceLock::new()).collect());
        DangerField {
            map,
            gate_cl,
            scale,
            danger_class: DangerClass { gate: gate_cl, scale },
            signature,
            cluster_penalty: pen,
            charges: charging,
            any_danger: any,
            view_sig,
            danger_intra,
        }
    }

    pub fn danger_class(&self) -> DangerClass {
        self.danger_class
    }

    /// The danger class as a key: (rung, scale), the same in every run, and never 0, which keys use for none.
    pub fn signature(&self) -> i32 {
        self.signature
    }

    /// What this field charges in one cluster, as a key: 0 where [`DangerField::cluster_penalty`] is 0, else the
    /// cluster's view ([`DangerMap::view_of`]) and the scale. Per-cluster planes and matrices key on it, so rungs that
    /// see a cluster alike share them.
    pub fn view_signature(&self, cluster: i32) -> i32 {
        if self.any_danger { self.view_sig[cluster as usize] } else { 0 }
    }

    pub fn any_danger(&self) -> bool {
        self.any_danger
    }

    /// [`DangerField::penalty_at`] for every tile of the `width x height` window at `(x0, y0)`, row-major.
    pub fn penalties_into(&self, x0: i32, y0: i32, width: i32, height: i32, out: &mut [i32]) {
        let last_cluster_x = (CLUSTERS_X - 1) * CLUSTER_SIZE;
        for r in 0..height {
            let y = y0 + r;
            let row = r * width;
            let end = x0 + width;
            let mut x = x0;
            while x < end {
                let span_end = if x < 0 {
                    end.min(0)
                } else if x >= last_cluster_x {
                    end
                } else {
                    end.min((x / CLUSTER_SIZE + 1) * CLUSTER_SIZE)
                };
                if !self.any_danger || !self.charges[cluster_geometry::cluster_of(x, y) as usize] {
                    out[(row + (x - x0)) as usize..(row + (span_end - x0)) as usize].fill(0);
                } else {
                    for tx in x..span_end {
                        out[(row + (tx - x0)) as usize] = self.penalty_at(tx, y);
                    }
                }
                x = span_end;
            }
        }
    }

    /// Whether any tile of the inclusive rectangle may be charged: false guarantees [`DangerField::penalty_at`] is 0
    /// on every one. Answered per cluster, so true may only mean a cluster it touches charges elsewhere.
    pub fn charges_any_in(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        if !self.any_danger {
            return false;
        }
        // Every cluster is at least 48 tiles a side, so a 32-tile stride and the far edge land in each.
        let mut y = y0;
        loop {
            let mut x = x0;
            loop {
                if self.charges[cluster_geometry::cluster_of(x, y) as usize] {
                    return true;
                }
                if x == x1 {
                    break;
                }
                x = (x + 32).min(x1);
            }
            if y == y1 {
                break;
            }
            y = (y + 32).min(y1);
        }
        false
    }

    pub fn penalty_at(&self, x: i32, y: i32) -> i32 {
        if !self.any_danger {
            return 0;
        }
        let c = cluster_geometry::cluster_of(x, y);
        if !self.map.cluster_has_danger(c) {
            return 0;
        }
        let idx = (y - cluster_geometry::min_y(c)) * CLUSTER_SIZE + (x - cluster_geometry::min_x(c));
        if self.gate_cl >= self.map.ceiling_at(c, idx) {
            return 0;
        }
        self.map.raw_base_at(c, idx) * self.scale
    }

    /// [`DangerField::penalty_at`] before the scale.
    pub fn raw_penalty_at(&self, x: i32, y: i32) -> i32 {
        if !self.any_danger {
            return 0;
        }
        let c = cluster_geometry::cluster_of(x, y);
        if !self.map.cluster_has_danger(c) {
            return 0;
        }
        let idx = (y - cluster_geometry::min_y(c)) * CLUSTER_SIZE + (x - cluster_geometry::min_x(c));
        if self.gate_cl >= self.map.ceiling_at(c, idx) { 0 } else { self.map.raw_base_at(c, idx) }
    }

    /// The cluster's charged tiles' base summed, over `CLUSTER_DIVISOR` and at most `CLUSTER_CAP`, times the scale. 0
    /// for a cluster charged so lightly that the division rounds it away, whose tiles [`DangerField::penalty_at`]
    /// still charges.
    pub fn cluster_penalty(&self, cluster_id: i32) -> i32 {
        if self.any_danger { self.cluster_penalty[cluster_id as usize] * self.scale } else { 0 }
    }

    /// The map's base cells for the cluster, or none when this field charges nothing anywhere. With
    /// [`DangerField::ceil_cells`]: a tile's charge is `base[i] * scale()` where `ceil[i] > gate()`.
    pub fn base_cells(&self, cluster: i32) -> Option<&[i16]> {
        if self.any_danger { self.map.base_cells(cluster) } else { None }
    }

    pub fn ceil_cells(&self, cluster: i32) -> Option<&[i16]> {
        if self.any_danger { self.map.ceil_cells(cluster) } else { None }
    }

    /// The rung's representative combat level.
    pub fn gate(&self) -> i32 {
        self.gate_cl
    }

    pub fn scale(&self) -> i32 {
        self.scale
    }

    /// The intra-cluster matrix to price the cluster with: danger-aware where [`DangerField::cluster_penalty`] is not
    /// 0, else the graph's plain one.
    pub fn intra_matrix<'s>(&'s self, map: &CollisionMap, graph: &'s ClusterGraph, cluster: i32) -> &'s [i32] {
        match self.intra(map, graph, cluster) {
            Some(both) => &both[0],
            None => graph.intra_matrix(cluster).expect("a cluster with nodes"),
        }
    }

    /// Each path's time in [`DangerField::intra_matrix`], its charge left out; the plain matrix where nothing is
    /// charged.
    pub fn intra_matrix_times<'s>(&'s self, map: &CollisionMap, graph: &'s ClusterGraph, cluster: i32) -> &'s [i32] {
        match self.intra(map, graph, cluster) {
            Some(both) => &both[1],
            None => graph.intra_matrix(cluster).expect("a cluster with nodes"),
        }
    }

    fn intra(&self, map: &CollisionMap, graph: &ClusterGraph, cluster: i32) -> Option<&Arc<[Vec<i32>; 2]>> {
        let intra = self.danger_intra.as_ref()?;
        if self.cluster_penalty[cluster as usize] == 0 {
            return None;
        }
        Some(intra[cluster as usize].get_or_init(|| self.map.view_matrices(map, graph, self, cluster)))
    }

    /// Whether a charged tile lies in the inclusive window: tile-exact, unlike [`DangerField::charges_any_in`].
    pub fn intersects(&self, x_min: i32, y_min: i32, x_max: i32, y_max: i32) -> bool {
        if !self.any_danger {
            return false;
        }
        let cs = CLUSTER_SIZE;
        let x_min = x_min.max(0);
        let y_min = y_min.max(0);
        let mut y = y_min;
        while y <= y_max {
            let mut x = x_min;
            while x <= x_max {
                let c = cluster_geometry::cluster_of(x, y);
                if c >= 0
                    && c < self.map.cluster_count()
                    && self.map.cluster_has_danger(c)
                    && self.has_danger_in_window(c, x_min, y_min, x_max, y_max)
                {
                    return true;
                }
                x = (x / cs + 1) * cs;
            }
            y = (y / cs + 1) * cs;
        }
        false
    }

    fn has_danger_in_window(&self, c: i32, x_min: i32, y_min: i32, x_max: i32, y_max: i32) -> bool {
        let c_min_x = cluster_geometry::min_x(c);
        let c_min_y = cluster_geometry::min_y(c);
        let cs = CLUSTER_SIZE;
        let x0 = x_min.max(c_min_x);
        let x1 = x_max.min(c_min_x + cs - 1);
        let y0 = y_min.max(c_min_y);
        let y1 = y_max.min(c_min_y + cs - 1);
        for y in y0..=y1 {
            let base = (y - c_min_y) * cs;
            for x in x0..=x1 {
                let idx = base + (x - c_min_x);
                if self.map.raw_base_at(c, idx) != 0 && self.gate_cl < self.map.ceiling_at(c, idx) {
                    return true;
                }
            }
        }
        false
    }
}

pub fn clamp_weight(weight: i32) -> i32 {
    weight.clamp(0, 1000)
}
