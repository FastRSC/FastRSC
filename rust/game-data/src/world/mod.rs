//! `openrsc.gamedata.world`: the collision map, the static locs it was stamped from, and the overlays its queries read
//! it through.

pub mod chunk_box;
pub mod chunk_box_overlay;
pub mod collision_map;
pub mod component_tiles;
pub mod loc_stamps;
pub mod local_overlay;
pub mod overlays;
pub mod static_loc_index;
pub mod wall_overlay;

pub use chunk_box::ChunkBox;
pub use chunk_box_overlay::ChunkBoxOverlay;
pub use collision_map::{CollisionMap, TileOccupancy};
pub use local_overlay::LocalOverlay;
pub use overlays::Overlays;
pub use static_loc_index::StaticLocIndex;
pub use wall_overlay::WallOverlay;
