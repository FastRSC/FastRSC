//! `openrsc.nav.transports.spec.OnlyIn`.

use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::{Spec, TransportSpec};
use super::world_gate::WorldGate;
use crate::transport::Transport;

/// `spec` on the worlds `world` admits, and nothing on any other.
#[derive(Clone, Debug)]
pub struct OnlyIn {
    pub world: WorldGate,
    pub spec: Spec,
}

impl TransportSpec for OnlyIn {
    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        if self.world.admits(env.world()) { self.spec.expand(env, id) } else { Vec::new() }
    }

    fn named_by_placement(&self) -> bool {
        self.spec.named_by_placement()
    }
}
