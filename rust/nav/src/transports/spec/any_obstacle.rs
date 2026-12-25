//! `openrsc.nav.transports.spec.AnyObstacle`.

use fastrsc_game_data::server_data::ServerData;

use super::scenery_obstacle::SceneryObstacle;
use super::transport_spec::TransportSpec;
use crate::transport::Transport;

/// A [`SceneryObstacle`] at every placement of its object; the declaration's own tile is not read. Built by
/// [`super::scenery_obstacle::obstacle_anywhere`].
#[derive(Clone, Debug)]
pub struct AnyObstacle {
    pub crossing: SceneryObstacle,
}

impl TransportSpec for AnyObstacle {
    fn named_by_placement(&self) -> bool {
        true
    }

    fn expand(&self, env: &ServerData, constant: &str) -> Vec<Box<dyn Transport>> {
        let mut out = Vec::new();
        for loc in env.scenery_locs() {
            if loc.id == self.crossing.id {
                out.extend(self.crossing.expand_at(env, constant, loc.pos.x, loc.pos.y));
            }
        }
        out
    }
}
