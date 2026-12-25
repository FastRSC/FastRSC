//! rsc-map-renderer's `world3d-bake` (`openrsc.maprender.bake`): the 3D world's bake for the browser's viewer.

#![forbid(unsafe_code)]
#![allow(clippy::too_many_arguments)]
// The loops index as the Java they translate does.
#![allow(clippy::needless_range_loop)]

pub mod bake_json;
pub mod bake_png;
pub mod door_lib;
pub mod drawn_rect;
pub mod font_atlas;
pub mod item_atlas;
pub mod java2d;
pub mod landscape_sector_provider;
pub mod mesh_bundles;
pub mod nav_site_bakers;
pub mod npc_atlas;
pub mod object_lib;
pub mod object_previews;
pub mod occluder_field;
pub mod player_layers;
pub mod realm_scene;
pub mod scenery_atlas;
pub mod texture_pack;
pub mod true_type_writer;
pub mod world_mesh;
