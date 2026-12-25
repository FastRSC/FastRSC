//! `openrsc.nav.transports.FlameWalls`.

use fastrsc_game_data::server_data::ServerData;

use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::transport_def::{Registry, TransportDef};
use crate::transports::spec::wall_teleport::flame_walls;

registry_enum! {
    /// Every segment of the Legends' Quest flame wall, crossed while carrying the magical fire pass. One constant,
    /// since the server matches the wall by its id alone.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java#L131>.
    pub enum FlameWalls: Registry::FlameWalls {
        FLAME_WALL => flame_walls(),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for v in FlameWalls::VALUES {
        out.extend(v.expand(env));
    }
    out
}
