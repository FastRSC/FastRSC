//! `openrsc.nav.transports.Climbs`.

use fastrsc_game_data::server_data::ServerData;

use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::climb_scenery::every_climb;
use crate::transports::spec::transport_def::{Registry, TransportDef};

registry_enum! {
    /// Every ladder and staircase the server's generic climb handles: one constant whose transports are the world's
    /// placements, named by tile. A placement with a handler of its own is declared elsewhere and left out here.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L269>.
    pub enum Climbs: Registry::Climbs {
        CLIMB => every_climb(),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for c in Climbs::VALUES {
        out.extend(c.expand(env));
    }
    out
}
