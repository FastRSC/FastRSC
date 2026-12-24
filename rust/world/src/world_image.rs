use std::path::Path;

use crate::ImageKey;
use crate::config::ServerConfig;
use crate::defs::{DefinitionLoader, Definitions};
use crate::drops::NpcDrops;
use crate::error::WorldError;
use crate::languages::Languages;
use crate::map::{Landscape, WorldMap};
use crate::quests::QuestList;
use crate::spawn::{LocLoader, Spawns};

/// Everything a world loads before any player connects, built once and shared, read only, by every world whose
/// config has the same [`ImageKey`]: the definitions, the landscape with its base collision, the spawns, the quests
/// and the NPC drop tables. A world's own changes (scenery that comes and goes, the collision that follows) belong in
/// an overlay over it.
///
/// `problems`: what upstream would have logged while loading: data files that failed part-way, NPC spawns it calls
/// broken
#[derive(Clone, Debug, PartialEq)]
pub struct WorldImage {
    pub key: ImageKey,
    pub definitions: Definitions,
    pub landscape: Landscape,
    pub spawns: Spawns,
    pub quests: QuestList,
    pub drops: &'static NpcDrops,
    /// `I18NService`'s bundles (I18NService.java:39-64), the same for every config, or the refusal its constructor
    /// throws. The world's loaders read no bundle; the content module's install does (`ContentModule.java:32`), so a
    /// data root without one boots a world and fails at that install.
    pub languages: Result<Languages, WorldError>,
    /// `conf/server/defs/extras/CombatOdyssey.json` as `new String(Files.readAllBytes(file))` reads it, or the
    /// `IOException`'s text: what `World.getCombatOdyssey` parses on a world with the odyssey (World.java:564-572,
    /// CombatOdysseyData.java:29-95). Read for every config, so the key need not hold `want_combat_odyssey`.
    pub combat_odyssey: Result<String, String>,
    pub problems: Vec<String>,
}

impl WorldImage {
    /// The image a server started from `server_dir`, upstream's working directory (it holds `conf/server`), boots for
    /// `config`: `EntityHandler.load`, then the landscape and `WorldPopulator`, as `Server.start` orders them
    /// (`Server.java:403-422`), and the quests the plugins register. The quest list depends on `want_custom_quests`
    /// alone, and the drop tables on it and `want_openpk_points`, all in the key.
    pub fn build(server_dir: &Path, config: &ServerConfig) -> Result<WorldImage, WorldError> {
        let config_dir = server_dir.join("conf/server");
        let defs = DefinitionLoader::load(&config_dir, config)?;
        let locs = LocLoader::load(&config_dir, config);
        let map = WorldMap::build(server_dir, config, &defs.definitions, &locs)?;
        let mut problems = defs.problems;
        problems.extend(locs.problems);
        problems.extend(map.broken_npcs);
        Ok(WorldImage {
            key: ImageKey::of(config),
            definitions: defs.definitions,
            landscape: map.landscape,
            spawns: map.spawns,
            quests: QuestList::registered(config)?,
            drops: NpcDrops::for_config(config),
            languages: Languages::load(&config_dir),
            combat_odyssey: std::fs::read(config_dir.join("defs/extras/CombatOdyssey.json"))
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .map_err(|e| e.to_string()),
            problems,
        })
    }
}
