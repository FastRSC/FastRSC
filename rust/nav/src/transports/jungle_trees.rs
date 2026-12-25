//! `openrsc.nav.transports.JungleTrees`.

use fastrsc_game_data::server_data::ServerData;

use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::cut_scenery::jungle_trees;
use crate::transports::spec::transport_def::{Registry, TransportDef};

registry_enum! {
    /// Every jungle tree cut through with a machete and an axe. One constant, since the server matches the trees by
    /// their ids alone.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L31>.
    pub enum JungleTrees: Registry::JungleTrees {
        JUNGLE_TREE => jungle_trees(),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for v in JungleTrees::VALUES {
        out.extend(v.expand(env));
    }
    out
}
