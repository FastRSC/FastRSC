//! `WorldAssets`: what the world's map is baked from ([`super::BakedWorld`]), and where to.

use std::io;
use std::path::PathBuf;

use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_map_bake::world_bake::Inputs;

#[derive(Clone, Debug)]
pub struct WorldAssets {
    /// The OpenRSC client's cache folder, which the 3D world is baked from; without one only the 2D map is baked.
    pub client_cache: PathBuf,
    /// Where the bake is kept across restarts, in its `map-bake/` folder; one per world.
    pub bake_dir: PathBuf,
    pub conf: ServerConf,
    /// An `.orsc` landscape in place of the world's own; none for its own.
    pub landscape_file: Option<PathBuf>,
}

impl WorldAssets {
    /// The bake's folder.
    pub fn bakes(&self) -> PathBuf {
        self.bake_dir.join("map-bake")
    }

    /// The bake of `world`: its conf beside [`WorldAssets::conf`]'s tree, or the authentic world's.
    pub fn inputs(&self, world: &WorldProfile) -> io::Result<Inputs> {
        let realm_conf = if world.is_authentic() {
            None
        } else {
            Some(self.conf.server_dir()?.join(format!("{}.conf", world.name())))
        };
        let key: String = fastrsc_java::string::to_lower_case(world.name())
            .chars()
            .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' { c } else { '-' })
            .collect();
        Ok(Inputs {
            key,
            conf: self.conf.clone(),
            realm_conf,
            client_cache: self.client_cache.join("video/library.orsc").is_file().then(|| self.client_cache.clone()),
            landscape_file: self.landscape_file.clone(),
            npc_spawns: None,
        })
    }
}
