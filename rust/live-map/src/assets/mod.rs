//! `openrsc.livemap.assets`: the world's assets the maps draw. The baked map ([`baked_world`], served by
//! [`baked_assets_controller`] through [`baked_files`]), and what the 2D map draws of the world and its navigation
//! ([`map_controller`], [`nav_layers_controller`]).

pub mod baked_assets_controller;
pub mod baked_files;
pub mod baked_world;
pub mod danger_renderer;
pub mod map_controller;
pub mod map_nav;
pub mod nav_layers_controller;
pub mod world_assets;

pub use baked_world::BakedWorld;
pub use map_nav::MapNav;
pub use world_assets::WorldAssets;
