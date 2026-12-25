//! `openrsc.nav.transports.Webs`.

use fastrsc_game_data::server_data::ServerData;

use crate::registry_enum;
use crate::transport::Transport;
use crate::transports::spec::cut_boundary::webs;
use crate::transports::spec::transport_def::{Registry, TransportDef};

registry_enum! {
    /// Every web the world places, cut to pass. One constant, since the server matches the web by its id alone.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/CutWeb.java#L22>.
    pub enum Webs: Registry::Webs {
        WEB => webs(),
    }
}

pub fn all(env: &ServerData) -> Vec<Box<dyn Transport>> {
    let mut out = Vec::new();
    for v in Webs::VALUES {
        out.extend(v.expand(env));
    }
    out
}
