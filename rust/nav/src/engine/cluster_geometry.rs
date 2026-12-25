//! `ClusterGeometry`: the fixed partition of the map into square clusters of [`CLUSTER_SIZE`] tiles, one grid per
//! floor: no cluster spans two floors. Cluster ids run floor by floor, then row by row, then column by column, from 0
//! to [`TOTAL_CLUSTERS`] exclusive.
//!
//! The grid does not divide the map evenly. The last column runs past `CollisionMap::WIDTH`, and each floor's last
//! row runs past `FLOOR_HEIGHT` into the next floor. Those tiles are not the cluster's ([`cluster_of`] puts them in
//! the next floor's clusters, or none), but its bounds ([`max_x`], [`max_y`]) still count them.

use fastrsc_game_data::world::collision_map::{FLOOR_COUNT, FLOOR_HEIGHT, WIDTH};

pub const CLUSTER_SIZE: i32 = 64;

pub const CLUSTERS_X: i32 = (WIDTH + CLUSTER_SIZE - 1) / CLUSTER_SIZE;
pub const CLUSTERS_PER_FLOOR_Y: i32 = (FLOOR_HEIGHT + CLUSTER_SIZE - 1) / CLUSTER_SIZE;
pub const CLUSTERS_PER_FLOOR: i32 = CLUSTERS_X * CLUSTERS_PER_FLOOR_Y;
pub const TOTAL_CLUSTERS: i32 = CLUSTERS_PER_FLOOR * FLOOR_COUNT;

/// The cluster holding tile `(x, y)`. A tile off the map clamps to the nearest cluster, so the answer is always a
/// valid id; whether the tile exists is the caller's question.
pub fn cluster_of(x: i32, y: i32) -> i32 {
    // Java's int division truncates toward zero.
    let floor = (y / FLOOR_HEIGHT).clamp(0, FLOOR_COUNT - 1);
    let intra_y = y - floor * FLOOR_HEIGHT;
    let cx = (x / CLUSTER_SIZE).clamp(0, CLUSTERS_X - 1);
    let cy = (intra_y / CLUSTER_SIZE).clamp(0, CLUSTERS_PER_FLOOR_Y - 1);
    floor * CLUSTERS_PER_FLOOR + cy * CLUSTERS_X + cx
}

pub fn floor_of(cluster_id: i32) -> i32 {
    cluster_id / CLUSTERS_PER_FLOOR
}

pub fn cx_of(cluster_id: i32) -> i32 {
    (cluster_id % CLUSTERS_PER_FLOOR) % CLUSTERS_X
}

pub fn cy_of(cluster_id: i32) -> i32 {
    (cluster_id % CLUSTERS_PER_FLOOR) / CLUSTERS_X
}

pub fn min_x(cluster_id: i32) -> i32 {
    cx_of(cluster_id) * CLUSTER_SIZE
}

/// One past the cluster's last column; may lie past the map's width.
pub fn max_x(cluster_id: i32) -> i32 {
    min_x(cluster_id) + CLUSTER_SIZE
}

/// Absolute: the floor's offset included.
pub fn min_y(cluster_id: i32) -> i32 {
    floor_of(cluster_id) * FLOOR_HEIGHT + cy_of(cluster_id) * CLUSTER_SIZE
}

/// One past the cluster's last row; may lie past the floor (see the module).
pub fn max_y(cluster_id: i32) -> i32 {
    min_y(cluster_id) + CLUSTER_SIZE
}
