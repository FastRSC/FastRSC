//! `DangerMap`: where aggressive NPCs make walking costly, for every bot at once: three values per tile, built once
//! from the static spawns of attackable, aggressive NPCs.
//!
//! - The base, on the tiles a spawn would pick a target on from its box ([`stamp`]): [`PEAK`] times the NPC's
//!   [`threat_weight`] on its spawn tile, fading with distance to nothing just past the tiles it stamps. The most of
//!   overlapping spawns, capped at [`TILE_CAP`].
//! - The ceiling: the highest aggression threshold, `2 * npcLevel + 1`, among the spawns that stamped the tile. A bot
//!   whose combat level is below it is charged the base; at or above it, nothing.
//! - The exposure, on every tile a spawn may pick a target on once another player has drawn it out of its box
//!   ([`stamp_exposure`]): the highest threshold among those spawns, or [`ANY_LEVEL`] where one would attack any level
//!   there. It says who is exposed, never who is charged.
//!
//! The distinct thresholds make the rung ladder ([`DangerMap::rung_of`]) (NpcBehavior.java:380 at df86308af).

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use fastrsc_account_data::eligibility::account_facts;
use fastrsc_game_data::data::npc_id;
use fastrsc_game_data::defs::NpcDef;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::NpcSpawn;
use fastrsc_game_data::world::collision_map::CollisionMap;

use super::cluster_geometry::{self, CLUSTER_SIZE, TOTAL_CLUSTERS};
use super::cluster_graph::ClusterGraph;
use super::danger_field::DangerField;
use crate::walk::berth;

/// How far outside its box an NPC still picks a target, in tiles (NpcBehavior.java:387 at df86308af).
pub const AGGRO_BOUNDS: i32 = 4;

pub const PEAK: i32 = 24;
pub const TILE_CAP: i32 = PEAK * 3;
pub const THREAT_REF: f64 = 40.0;
pub const THREAT_MIN: f64 = 0.25;
pub const THREAT_MAX: f64 = 2.0;
/// A cluster's `DangerField::cluster_penalty` is its charged tiles' sum over this, at most [`CLUSTER_CAP`].
pub const CLUSTER_DIVISOR: i64 = 4;

pub const CLUSTER_CAP: i64 = 400;

/// The exposure of a tile where an aggressor would pick a bot of any level.
pub const ANY_LEVEL: i32 = 0xFFFF;

pub struct DangerMap {
    pub(crate) base_by_cluster: Vec<Option<Vec<i16>>>,
    pub(crate) ceil_by_cluster: Vec<Option<Vec<i16>>>,
    pub(crate) exposure_by_cluster: Vec<Option<Vec<i16>>>,
    pub(crate) ladder: Vec<i32>,
    any: bool,
    /// Per cluster, the distinct ceilings of its charged tiles, ascending; none where it has none.
    ceilings_by_cluster: Vec<Option<Vec<i32>>>,
    /// Per cluster, the highest exposure of its tiles.
    max_exposure: Vec<i32>,
    any_exposure: bool,
    /// Danger-aware intra matrices by `cluster << 32 | view`: a cache of what the planes make, not data.
    view_matrices: Mutex<HashMap<i64, Arc<[Vec<i32>; 2]>>>,
}

impl DangerMap {
    fn new(
        base: Vec<Option<Vec<i16>>>,
        ceil: Vec<Option<Vec<i16>>>,
        exposure: Vec<Option<Vec<i16>>>,
        ladder: Vec<i32>,
        any: bool,
    ) -> DangerMap {
        let n = base.len();
        let mut ceilings_by_cluster = vec![None; n];
        let mut max_exposure = vec![0; n];
        let mut exposed = false;
        for c in 0..n {
            if let Some(e) = &exposure[c] {
                for &v in e {
                    max_exposure[c] = max_exposure[c].max(v as i32 & 0xFFFF);
                }
                exposed |= max_exposure[c] > 0;
            }
            let Some(b) = &base[c] else {
                continue;
            };
            let ce = ceil[c].as_ref().expect("a ceiling beside every base");
            let mut distinct = BTreeSet::new();
            for i in 0..b.len() {
                if b[i] > 0 {
                    distinct.insert(ce[i] as i32);
                }
            }
            ceilings_by_cluster[c] = Some(distinct.into_iter().collect());
        }
        DangerMap {
            base_by_cluster: base,
            ceil_by_cluster: ceil,
            exposure_by_cluster: exposure,
            ladder,
            any,
            ceilings_by_cluster,
            max_exposure,
            any_exposure: exposed,
            view_matrices: Mutex::new(HashMap::new()),
        }
    }

    /// How many of cluster `c`'s ceilings a bot at combat level `gate_cl` has reached. Two levels with the same view
    /// are charged exactly the same tiles of `c`, so what is built per cluster keys on the view rather than the rung.
    pub fn view_of(&self, c: i32, gate_cl: i32) -> i32 {
        let Some(ceilings) = &self.ceilings_by_cluster[c as usize] else {
            return 0;
        };
        upper_bound(ceilings, gate_cl)
    }

    /// `field`'s danger-aware matrices for `c`, `[weights, times]`, built once per view.
    pub fn view_matrices(
        &self,
        map: &CollisionMap,
        graph: &ClusterGraph,
        field: &DangerField,
        c: i32,
    ) -> Arc<[Vec<i32>; 2]> {
        let key = ((c as i64) << 32) | (field.view_signature(c) as i64 & 0xFFFF_FFFF);
        if let Some(m) = self.view_matrices.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return Arc::clone(m);
        }
        let n = graph.cluster_node_count(c) as usize;
        let mut times = vec![0; n * n];
        let weights = graph.compute_danger_aware_matrix(map, c, field, Some(&mut times));
        let made = Arc::new([weights, times]);
        Arc::clone(self.view_matrices.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert(made))
    }

    /// The map of `spawns`.
    pub fn build<'d>(spawns: &[NpcSpawn], defs: impl Fn(i32) -> Option<&'d NpcDef>, map: &CollisionMap) -> DangerMap {
        let total = TOTAL_CLUSTERS as usize;
        let mut base: Vec<Option<Vec<i16>>> = vec![None; total];
        let mut ceil: Vec<Option<Vec<i16>>> = vec![None; total];
        let mut exposure: Vec<Option<Vec<i16>>> = vec![None; total];
        let mut ceilings = BTreeSet::new();
        let mut any = false;
        for s in spawns {
            let Some(def) = defs(s.id) else {
                continue;
            };
            if !def.attackable || !def.aggressive || draynor_manor_skeleton(s) {
                continue;
            }
            let threshold = def.combat_level * 2 + 1;
            if stamp(&mut base, &mut ceil, s, def.combat_level, threshold, berth::aggro_radius(Some(def)), map) {
                any = true;
            }
            stamp_exposure(&mut exposure, s, threshold);
            ceilings.insert(threshold);
        }
        DangerMap::new(base, ceil, exposure, ceilings.into_iter().collect(), any)
    }

    pub fn any(&self) -> bool {
        self.any
    }

    /// How many thresholds lie at or below `combat_level`: every level on one rung sees the same tiles charged.
    pub fn rung_of(&self, combat_level: i32) -> i32 {
        upper_bound(&self.ladder, combat_level)
    }

    /// A combat level on `rung`.
    pub fn representative_cl(&self, rung: i32) -> i32 {
        if rung == 0 { 0 } else { self.ladder[rung as usize - 1] }
    }

    /// Cluster `c`'s base at local row-major index `idx`, before any gate; 0 where it has none.
    pub fn raw_base_at(&self, c: i32, idx: i32) -> i32 {
        self.base_by_cluster[c as usize].as_ref().map_or(0, |a| a[idx as usize] as i32)
    }

    /// As [`DangerMap::raw_base_at`], the ceiling.
    pub fn ceiling_at(&self, c: i32, idx: i32) -> i32 {
        self.ceil_by_cluster[c as usize].as_ref().map_or(0, |a| a[idx as usize] as i32)
    }

    /// As [`DangerMap::raw_base_at`], the exposure: 0 for none, [`ANY_LEVEL`] for any level.
    pub fn exposure_at(&self, c: i32, idx: i32) -> i32 {
        self.exposure_by_cluster[c as usize].as_ref().map_or(0, |a| a[idx as usize] as i32 & 0xFFFF)
    }

    /// Cluster `c`'s exposure by local index, or none where it has none.
    pub fn exposure_cells(&self, c: i32) -> Option<&[i16]> {
        self.exposure_by_cluster[c as usize].as_deref()
    }

    /// Whether any tile exposes any level of bot.
    pub fn any_exposure(&self) -> bool {
        self.any_exposure
    }

    pub fn cluster_has_danger(&self, c: i32) -> bool {
        self.base_by_cluster[c as usize].is_some()
    }

    /// Whether a tile of cluster `c` exposes a bot at combat level `gate_cl`.
    pub fn exposes_in(&self, c: i32, gate_cl: i32) -> bool {
        self.max_exposure[c as usize] > gate_cl
    }

    /// Whether the tile of cluster `c` at local index `idx` exposes a bot at combat level `gate_cl`.
    pub fn exposes_at(&self, c: i32, idx: i32, gate_cl: i32) -> bool {
        self.exposure_at(c, idx) > gate_cl
    }

    /// Cluster `c`'s base by local index, or none where it has no danger.
    pub fn base_cells(&self, c: i32) -> Option<&[i16]> {
        self.base_by_cluster[c as usize].as_deref()
    }

    /// Cluster `c`'s ceilings by local index, or none where it has no danger.
    pub fn ceil_cells(&self, c: i32) -> Option<&[i16]> {
        self.ceil_by_cluster[c as usize].as_deref()
    }

    pub fn cluster_count(&self) -> i32 {
        self.base_by_cluster.len() as i32
    }
}

/// How many of the ascending `values` are at most `v`.
fn upper_bound(values: &[i32], v: i32) -> i32 {
    let mut lo = 0usize;
    let mut hi = values.len();
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if values[mid] <= v {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo as i32
}

/// The skeletons of Draynor Manor's cellar, which the server never lets pick a target (NpcBehavior.java:47 and
/// NpcBehavior.java:106 at df86308af).
fn draynor_manor_skeleton(s: &NpcSpawn) -> bool {
    s.id == npc_id::SKELETON_LVL21 && s.start_x >= 208 && s.start_x <= 211 && s.start_z >= 545 && s.start_z <= 546
}

/// Stamps spawn `s` on the tiles it would pick a target on: those within `radius` (Chebyshev) of a tile of its box it
/// can stand on and inside the box grown by [`AGGRO_BOUNDS`], that it reaches from that tile, or for a radius past one
/// step walks to inside the grown box. Whether it stamped any (NpcBehavior.java:111, NpcBehavior.java:387 and
/// Entity.java:62 at df86308af).
fn stamp(
    base: &mut [Option<Vec<i16>>],
    ceil: &mut [Option<Vec<i16>>],
    s: &NpcSpawn,
    npc_cl: i32,
    threshold: i32,
    radius: i32,
    map: &CollisionMap,
) -> bool {
    let cs = CLUSTER_SIZE;
    let w = threat_weight(npc_cl);
    let spawn_x = s.start_x;
    let spawn_z = s.start_z;
    let (min_x, min_z, max_x, max_z) = (s.min_x, s.min_z, s.max_x, s.max_z);
    let out = radius.min(AGGRO_BOUNDS);
    let roam_reach = (max_x - spawn_x).max(spawn_x - min_x).max((max_z - spawn_z).max(spawn_z - min_z));
    let reach = roam_reach + out;
    let standable = reachable_in_box(map, s, spawn_x, spawn_z);
    let wx0 = min_x - out;
    let wz0 = min_z - out;
    let win_w = max_x - min_x + 1 + 2 * out;
    let win_h = max_z - min_z + 1 + 2 * out;
    let walked = match &standable {
        Some(st) if radius > 1 => Some(walked_from(map, s, st, wx0, wz0, win_w, win_h)),
        _ => None,
    };
    let mut any = false;
    for x in wx0..wx0 + win_w {
        for z in wz0..wz0 + win_h {
            let d_spawn = Point::chebyshev(x, z, spawn_x, spawn_z);
            if d_spawn > reach {
                continue;
            }
            // The fade never takes a tile the server would pick a target on to nothing.
            let add = 1
                .max(fastrsc_java::number::round(PEAK as f64 * w * (reach + 1 - d_spawn) as f64 / (reach + 1) as f64)
                    as i32);
            let walked_to = walked.as_ref().is_some_and(|wk| wk[((z - wz0) * win_w + (x - wx0)) as usize]);
            if let Some(st) = &standable
                && !threatened_from(st, s, x, z, radius, walked_to, map)
            {
                continue;
            }
            let c = cluster_geometry::cluster_of(x, z);
            if c < 0 || c as usize >= base.len() {
                continue;
            }
            let lx = x - cluster_geometry::min_x(c);
            let ly = z - cluster_geometry::min_y(c);
            if lx < 0 || ly < 0 || lx >= cs || ly >= cs {
                continue;
            }
            let cu = c as usize;
            if base[cu].is_none() {
                base[cu] = Some(vec![0; (cs * cs) as usize]);
                ceil[cu] = Some(vec![0; (cs * cs) as usize]);
            }
            let idx = (ly * cs + lx) as usize;
            let b = base[cu].as_mut().expect("made above");
            b[idx] = TILE_CAP.min((b[idx] as i32).max(add)) as i16;
            let ce = ceil[cu].as_mut().expect("made above");
            ce[idx] = (ce[idx] as i32).max(threshold.min(i16::MAX as i32)) as i16;
            any = true;
        }
    }
    any
}

/// The tiles of the window (`wx0`, `wz0`, `win_w` by `win_h`) the spawn walks to from a tile of its box it can stand
/// on, without leaving the window.
fn walked_from(
    map: &CollisionMap,
    s: &NpcSpawn,
    standable: &[bool],
    wx0: i32,
    wz0: i32,
    win_w: i32,
    win_h: i32,
) -> Vec<bool> {
    let box_w = s.max_x - s.min_x + 1;
    let mut seen = vec![false; (win_w * win_h) as usize];
    let mut queue = vec![0i32; (win_w * win_h) as usize];
    let mut tail = 0usize;
    for (i, &st) in standable.iter().enumerate() {
        if st {
            let i = i as i32;
            let at = (s.min_z + i / box_w - wz0) * win_w + (s.min_x + i % box_w - wx0);
            seen[at as usize] = true;
            queue[tail] = at;
            tail += 1;
        }
    }
    let mut head = 0usize;
    while head < tail {
        let cx = wx0 + queue[head] % win_w;
        let cz = wz0 + queue[head] / win_w;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let nx = cx + dx;
                let nz = cz + dz;
                if (dx == 0 && dz == 0) || nx < wx0 || nz < wz0 || nx >= wx0 + win_w || nz >= wz0 + win_h {
                    continue;
                }
                let n = ((nz - wz0) * win_w + (nx - wx0)) as usize;
                if !seen[n] && map.can_step(cx, cz, nx, nz) {
                    seen[n] = true;
                    queue[tail] = n as i32;
                    tail += 1;
                }
            }
        }
        head += 1;
    }
    seen
}

fn reachable_in_box(map: &CollisionMap, s: &NpcSpawn, spawn_x: i32, spawn_z: i32) -> Option<Vec<bool>> {
    let (min_x, min_z, max_x, max_z) = (s.min_x, s.min_z, s.max_x, s.max_z);
    if spawn_x < min_x
        || spawn_x > max_x
        || spawn_z < min_z
        || spawn_z > max_z
        || map.component_id(spawn_x, spawn_z) == 0
    {
        return None;
    }
    let box_w = max_x - min_x + 1;
    let box_h = max_z - min_z + 1;
    let mut seen = vec![false; (box_w * box_h) as usize];
    let mut queue = vec![0i32; (box_w * box_h) as usize];
    let mut head = 0usize;
    let mut tail = 0usize;
    let seed = (spawn_z - min_z) * box_w + (spawn_x - min_x);
    seen[seed as usize] = true;
    queue[tail] = seed;
    tail += 1;
    while head < tail {
        let cur = queue[head];
        head += 1;
        let cx = min_x + cur % box_w;
        let cz = min_z + cur / box_w;
        for dz in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = cx + dx;
                let nz = cz + dz;
                if nx < min_x || nx > max_x || nz < min_z || nz > max_z {
                    continue;
                }
                let n_idx = ((nz - min_z) * box_w + (nx - min_x)) as usize;
                if seen[n_idx] || !map.can_step(cx, cz, nx, nz) {
                    continue;
                }
                seen[n_idx] = true;
                queue[tail] = n_idx as i32;
                tail += 1;
            }
        }
    }
    Some(seen)
}

/// Whether the spawn would pick a target on tile `(x, z)` from a tile of its box it can stand on within `radius`.
/// Within one step it must reach the tile from there; farther, `walked_to` says it walks there.
fn threatened_from(
    standable: &[bool],
    s: &NpcSpawn,
    x: i32,
    z: i32,
    radius: i32,
    walked_to: bool,
    map: &CollisionMap,
) -> bool {
    let (min_x, min_z, max_x, max_z) = (s.min_x, s.min_z, s.max_x, s.max_z);
    let box_w = max_x - min_x + 1;
    for rz in min_z.max(z - radius)..=max_z.min(z + radius) {
        for rx in min_x.max(x - radius)..=max_x.min(x + radius) {
            if !standable[((rz - min_z) * box_w + (rx - min_x)) as usize] {
                continue;
            }
            let reaches = (Point::chebyshev(rx, rz, x, z) <= 1 && map.can_reach_mob(rx, rz, x, z, None)) || walked_to;
            if reaches {
                return true;
            }
        }
    }
    false
}

/// Stamps spawn `s`'s exposure on every tile of its box grown by [`AGGRO_BOUNDS`]: an NPC another player drew out of
/// its box picks a target anywhere it chases within those bounds. The tile takes `threshold`, or [`ANY_LEVEL`] where
/// the grown box reaches into the wilderness and the tile lies in it (NpcBehavior.java:380 and NpcBehavior.java:387 at
/// df86308af).
fn stamp_exposure(exposure: &mut [Option<Vec<i16>>], s: &NpcSpawn, threshold: i32) {
    let cs = CLUSTER_SIZE;
    let x0 = s.min_x - AGGRO_BOUNDS;
    let x1 = s.max_x + AGGRO_BOUNDS;
    let z0 = s.min_z - AGGRO_BOUNDS;
    let z1 = s.max_z + AGGRO_BOUNDS;
    let mut wild = false;
    let mut z = z0;
    while z <= z1 && !wild {
        let mut x = x0;
        while x <= x1 && !wild {
            wild = account_facts::wilderness_level(x, z) > 0;
            x += 1;
        }
        z += 1;
    }
    for z in z0..=z1 {
        for x in x0..=x1 {
            let c = cluster_geometry::cluster_of(x, z);
            if c < 0 || c as usize >= exposure.len() {
                continue;
            }
            let lx = x - cluster_geometry::min_x(c);
            let ly = z - cluster_geometry::min_y(c);
            if lx < 0 || ly < 0 || lx >= cs || ly >= cs {
                continue;
            }
            let e = exposure[c as usize].get_or_insert_with(|| vec![0; (cs * cs) as usize]);
            let idx = (ly * cs + lx) as usize;
            let v = if wild && account_facts::wilderness_level(x, z) > 0 {
                ANY_LEVEL
            } else {
                threshold.min(ANY_LEVEL - 1)
            };
            e[idx] = (e[idx] as i32 & 0xFFFF).max(v) as i16;
        }
    }
}

/// An NPC's weight against the others: its combat level over [`THREAT_REF`], clamped to [`THREAT_MIN`] and
/// [`THREAT_MAX`]. The bot's level enters only through the ceiling.
pub fn threat_weight(npc_combat_level: i32) -> f64 {
    THREAT_MIN.max(THREAT_MAX.min(npc_combat_level as f64 / THREAT_REF))
}
