//! `openrsc.nav.transports.spec.WorldGate`.

use std::fmt;
use std::sync::Arc;

use fastrsc_game_data::server_rules::{self, ServerRules};
use fastrsc_game_data::world_profile::{Feature, WorldProfile};

/// Which worlds a declaration exists on, read from the world's configuration. It is settled when the registry is
/// built: a declaration a world does not admit is absent there, unlike an account gate.
#[derive(Clone)]
pub struct WorldGate(Arc<dyn Fn(&WorldProfile) -> bool + Send + Sync>);

impl fmt::Debug for WorldGate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WorldGate")
    }
}

impl WorldGate {
    pub fn new(admits: impl Fn(&WorldProfile) -> bool + Send + Sync + 'static) -> WorldGate {
        WorldGate(Arc::new(admits))
    }

    pub fn admits(&self, world: &WorldProfile) -> bool {
        (self.0)(world)
    }
}

pub fn feature(feature: Feature) -> WorldGate {
    WorldGate::new(move |world| world.has(feature))
}

pub fn rule(rule: impl Fn(&ServerRules) -> bool + Send + Sync + 'static) -> WorldGate {
    WorldGate::new(move |world| rule(world.rules()))
}

/// The worlds whose item id ceiling, `ServerRules::max_item_id`, lets `item_id` exist.
pub fn item(item_id: i32) -> WorldGate {
    rule(move |rules| rules.max_item_id == server_rules::UNRESTRICTED || rules.max_item_id >= item_id)
}

/// The worlds whose `location_data` setting, which picks the extra loc files loaded, is `value`.
pub fn location_data(value: i32) -> WorldGate {
    WorldGate::new(move |world| world.location_data() == value)
}
