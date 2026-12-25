//! rsc-map-renderer's `map-bake` (`openrsc.mapbake`): a world's map baked ahead of its host ([`world_bake`]), and the
//! bake as a host reads it ([`baked_tree`]).

#![forbid(unsafe_code)]

pub mod baked_tree;
pub mod console_log;
pub mod drops;
pub mod files;
pub mod floor_tiles;
pub mod item_views;
pub mod main_args;
pub mod public_transports;
pub mod realms;
pub mod world_bake;
