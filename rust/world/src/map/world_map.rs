use std::path::Path;

use super::landscape_loader::LandscapeLoader;
use super::population::Population;
use super::{Landscape, TileStore};
use crate::config::ServerConfig;
use crate::defs::Definitions;
use crate::error::WorldError;
use crate::spawn::{Locs, Spawns};

/// A world's map as upstream boots it: the landscape loaded, then populated.
pub struct WorldMap;

/// The tiles and spawns of a booted world.
///
/// `broken_npcs`: the spawns upstream logs as broken: outside their roaming box, or on a tile whose overlay has bit
/// 64 (`World.java:660-665`). They still spawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub landscape: Landscape,
    pub spawns: Spawns,
    pub broken_npcs: Vec<String>,
}

impl WorldMap {
    /// `RegionManager.load` then `WorldPopulator.populateWorld`, from the data under `server_dir` (upstream's working
    /// directory).
    pub fn build(
        server_dir: &Path,
        config: &ServerConfig,
        defs: &Definitions,
        locs: &Locs,
    ) -> Result<Built, WorldError> {
        let mut tiles = TileStore::new();
        LandscapeLoader::load(server_dir, config, defs, &mut tiles)?;
        let populated = Population::populate(config, defs, &mut tiles, locs)?;
        Ok(Built { landscape: Landscape::freeze(&tiles), spawns: populated.spawns, broken_npcs: populated.broken_npcs })
    }

    /// `WorldLoader.loadWorld` alone (WorldLoader.java:452-555): the landscape from the map files, each tile's
    /// traversal mask from them (:378) and the regions whose tiles are all equal collapsed, with no scenery or
    /// boundary.
    pub fn landscape(server_dir: &Path, config: &ServerConfig, defs: &Definitions) -> Result<Landscape, WorldError> {
        let mut tiles = TileStore::new();
        LandscapeLoader::load(server_dir, config, defs, &mut tiles)?;
        Ok(Landscape::freeze(&tiles))
    }
}
