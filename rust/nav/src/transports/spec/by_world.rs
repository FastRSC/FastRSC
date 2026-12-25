//! `openrsc.nav.transports.spec.ByWorld`.

use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::{Spec, TransportSpec};
use super::world_gate::WorldGate;
use crate::transport::Transport;

/// One constant declared two ways: `admitted` on the worlds `world` admits and `otherwise` on the rest. Both must
/// agree on [`TransportSpec::named_by_placement`], or the constructor panics.
#[derive(Clone, Debug)]
pub struct ByWorld {
    pub world: WorldGate,
    pub admitted: Spec,
    pub otherwise: Spec,
}

impl ByWorld {
    pub fn new(world: WorldGate, admitted: Spec, otherwise: Spec) -> ByWorld {
        if admitted.named_by_placement() != otherwise.named_by_placement() {
            panic!("one crossing named two ways by world: {admitted:?} / {otherwise:?}");
        }
        ByWorld { world, admitted, otherwise }
    }
}

impl TransportSpec for ByWorld {
    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        (if self.world.admits(env.world()) { &self.admitted } else { &self.otherwise }).expand(env, id)
    }

    fn named_by_placement(&self) -> bool {
        self.admitted.named_by_placement()
    }
}
