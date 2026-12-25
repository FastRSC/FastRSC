//! `WorldCapacity`: how many players fill a world of each realm, for `/api/worlds`' `full`: its conf's `max_players`,
//! by the realm's key, at most the world list's [`SLOTS`], which a login is refused past whatever the conf says
//! (`Logins.claim`). A realm not named, and the map without the website, take the slots alone.

use std::collections::HashMap;

use fastrsc_server::model::pid_order::SLOTS;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldCapacity {
    pub max_players: HashMap<String, i32>,
}

impl WorldCapacity {
    pub fn slots_only() -> WorldCapacity {
        WorldCapacity::default()
    }

    /// The players at which a world of `realm` refuses a player's login as full.
    pub fn full_at(&self, realm: &str) -> i32 {
        let slots = i32::try_from(SLOTS).expect("the slots are an int");
        self.max_players.get(realm).copied().unwrap_or(slots).min(slots)
    }
}
