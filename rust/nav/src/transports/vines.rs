//! `openrsc.nav.transports.Vines`.

use fastrsc_game_data::server_data::ServerData;

use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::cut_boundary::vines;
use crate::transports::spec::transport_def::{Registry, TransportDef};

registry_enum! {
    /// Every jungle vine cut through to pass. One constant, since the server matches the vine by its id alone.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L140>.
    pub enum Vines: Registry::Vines {
        VINE => vines(),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for v in Vines::VALUES {
        out.extend(v.expand(env));
    }
    out
}
