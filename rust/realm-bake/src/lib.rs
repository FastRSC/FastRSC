//! `tools/realm-bake` (`fastrsc.tools.realmbake`): a realm's bake as a deployment makes it ([`realm_bake`]), the
//! map's bake ([`fastrsc_map_bake::world_bake`]) with the route planner's files ([`nav_files`]) and the bot lab's beside
//! it ([`ruler_world`]). `World3dBake` is `fastrsc-map-bake`'s `world3d-bake`.

#![forbid(unsafe_code)]

pub mod lab_nav;
pub mod nav_files;
pub mod planner_files;
pub mod planner_inputs;
pub mod realm_bake;
pub mod rebake;
pub mod ruler_world;
