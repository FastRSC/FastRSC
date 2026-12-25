//! `openrsc.nav.transports.spec.Bespoke`.

use std::fmt;
use std::sync::Arc;

use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::{Spec, TransportSpec};
use crate::transport::Transport;

/// What a bespoke transport's code builds from the world and the constant's name.
pub type Build = Arc<dyn Fn(&ServerData, &str) -> Vec<Box<dyn Transport>> + Send + Sync>;

/// A transport built by its own code, for a crossing the shared records cannot express. `build` receives the world
/// and the constant's name.
#[derive(Clone)]
pub struct Bespoke {
    pub build: Build,
    pub by_placement: bool,
}

impl fmt::Debug for Bespoke {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bespoke[byPlacement={}]", self.by_placement)
    }
}

pub fn bespoke(build: impl Fn(&ServerData, &str) -> Vec<Box<dyn Transport>> + Send + Sync + 'static) -> Spec {
    Arc::new(Bespoke { build: Arc::new(build), by_placement: false })
}

/// A bespoke transport whose `build` makes one per placement of an object, each named by it.
pub fn bespoke_at_every_placement(
    build: impl Fn(&ServerData, &str) -> Vec<Box<dyn Transport>> + Send + Sync + 'static,
) -> Spec {
    Arc::new(Bespoke { build: Arc::new(build), by_placement: true })
}

impl TransportSpec for Bespoke {
    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        (self.build)(env, id)
    }

    fn named_by_placement(&self) -> bool {
        self.by_placement
    }
}
