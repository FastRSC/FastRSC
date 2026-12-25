//! `MapNav`: what the map reads of the world's navigation: the transports it draws on every floor, and the
//! pathfinder its danger layer is computed with. [`MapNav::pathfinder`] may load the pathfinder on its first call, for
//! an application that holds one only once something asks for it. Both live as long as the application.

use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::engine::cluster_graph::Transports;
use fastrsc_nav::pathfinder::Pathfinder;

pub trait MapNav: Send + Sync {
    fn server_data(&self) -> &'static ServerData;

    fn transports(&self) -> Transports;

    fn pathfinder(&self) -> &'static Pathfinder<'static>;
}

/// The navigation of a pathfinder already loaded.
pub fn of(pathfinder: &'static Pathfinder<'static>) -> impl MapNav {
    Loaded(pathfinder)
}

struct Loaded(&'static Pathfinder<'static>);

impl MapNav for Loaded {
    fn server_data(&self) -> &'static ServerData {
        self.0.server_data()
    }

    fn transports(&self) -> Transports {
        self.0.transports().clone()
    }

    fn pathfinder(&self) -> &'static Pathfinder<'static> {
        self.0
    }
}
