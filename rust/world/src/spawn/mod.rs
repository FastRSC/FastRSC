//! The location files' spawns, and Jagex's spawn tables laid over them.

mod loc_loader;
mod move_restrict;
mod scenery_ids;
mod spawn_changes;
mod spawn_tiles;
mod spawns;
mod still_spawns;
mod wander2001;

pub use loc_loader::{LocLoader, Locs};
pub use move_restrict::MoveRestrict;
pub use scenery_ids::SceneryIds;
pub use spawn_changes::SpawnChanges;
pub use spawn_tiles::SpawnTiles;
pub use spawns::{ItemLoc, NpcLoc, SceneryLoc, Spawns};
pub use still_spawns::StillSpawns;
pub use wander2001::Wander2001;

use fastrsc_java::{number, string};

/// A table's rows: its lines that are neither empty nor a `#` comment, each split on tabs as `String.split("\t")`
/// splits it.
pub(crate) fn rows(text: &'static str) -> impl Iterator<Item = (&'static str, Vec<&'static str>)> {
    string::lines(text)
        .into_iter()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| (line, string::split(line, '\t')))
}

/// `Integer.parseInt` of a field of a table compiled in, which holds numbers where the loaders read them.
pub(crate) fn int(field: &str) -> i32 {
    number::parse_int(field, 10).unwrap_or_else(|_| panic!("{}", number::parse_message(field, 10)))
}

/// The key the spawn tables hold a spawn under: its type and start tile.
pub(crate) fn key(id: i32, x: i32, y: i32) -> i64 {
    ((id as i64) << 40) | ((x as i64) << 20) | y as i64
}

#[cfg(test)]
mod tests;
