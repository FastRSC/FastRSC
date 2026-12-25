//! rsc-map-renderer's `game-data` (`openrsc.gamedata`): one world's server data as the map's bake reads it, from a
//! server's `conf/server` tree and its landscape. Each module is the Java class or package of the same name.
//!
//! Of `CollisionMap`'s live overlays, only the `LocalOverlay` and `Overlays` interfaces are here; the overlays the bot
//! builds from the server's stream (`WallOverlay`, `ChunkBox`, `ChunkBoxOverlay`) are not.

#![forbid(unsafe_code)]

pub mod data;
pub mod data_views;
pub mod defs;
pub mod geometry;
pub mod jag;
pub mod json;
pub mod landscape;
pub mod log;
pub mod server_conf;
pub mod server_data;
pub mod server_data_snapshot;
pub mod server_properties;
pub mod server_rules;
pub mod world;
pub mod world_profile;

use std::io;

/// Java's `IOException` with its message: what a loader refuses a file with.
pub fn error(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}
