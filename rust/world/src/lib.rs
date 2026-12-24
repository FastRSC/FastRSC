//! The world image: everything a world loads before any player connects, from a data root's conf files, definition
//! files, map archives, location files and the tables compiled in. The loaders are the Java module
//! `fastrsc.world`'s, ported file by file, and read every file as upstream's server reads it.

#![forbid(unsafe_code)]

/// A table of the Java module's resources, compiled in from where that module keeps it.
macro_rules! resource {
    ($name:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../world/src/main/resources/fastrsc/world/", $name))
    };
}
pub(crate) use resource;

pub mod config;
pub mod defs;
pub mod drops;
pub mod dump;
pub mod error;
mod image_key;
pub mod io;
pub mod languages;
mod long_map;
pub mod map;
pub mod ordered;
pub mod org_json;
pub mod quests;
pub mod shape;
pub mod spawn;
#[cfg(test)]
mod testing;
mod world_image;
pub mod xml;

pub use error::WorldError;
pub use image_key::ImageKey;
pub use long_map::LongMap;
pub use world_image::WorldImage;
