//! A world's map: the landscape's tiles, and what stands on them once the world is populated.

mod jag_archive;
mod landscape;
mod landscape_loader;
mod population;
mod tile_directions;
pub mod tile_store;
pub mod world_area;
mod world_map;

pub use jag_archive::{JagArchive, Reader};
pub use landscape::Landscape;
pub use population::is_p2p;
pub use tile_directions::TileDirections;
pub use tile_store::TileStore;
pub use world_map::{Built, WorldMap};

#[cfg(test)]
mod tests;
