//! `openrsc.nav.engine`: the planner's hierarchical router.

pub mod cluster_edges;
pub mod cluster_geometry;
pub mod cluster_graph;
pub mod danger_field;
pub mod danger_map;
pub mod flat_walk;
pub mod leg_search;
pub mod legs;
pub mod local_field;
pub mod packed_cost;
pub mod plain_routing;
pub mod plain_search;
mod static_target_tables;
pub mod step_masks;
mod tracer;

/// A chain's root tag.
pub const TAG_SEED: i32 = -1;
/// A chain link walked inside a cluster.
pub const TAG_INTRA: i32 = -2;
/// A chain link stepped across a cluster boundary.
pub const TAG_BOUNDARY: i32 = -3;

pub const STEP_COST: i32 = legs::STEP_COST;

/// `Engine.DangerClass`: a danger field's gate and scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DangerClass {
    pub gate: i32,
    pub scale: i32,
}

#[allow(clippy::module_inception)]
mod engine;

pub use engine::{
    DangerPlane, Engine, NavInputs, RoutingClass, StaticCandidates, TripKey, Waypoint, fare_float, shared_field_slot,
    with_fares, with_floors,
};
