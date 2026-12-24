//! `fastrsc.backbone.RealmPlayersPerIp`: the players logged in from each host across one realm's worlds in this
//! process, which each world's `max_players_per_ip` is checked against (the limit is the realm's, not each world's:
//! docs/backbone.md). Upstream's count is its server's (LoginRequest.java:248-252): here every world adds its own
//! changes, and its login check reads the sum, a deliberate deviation (design §2, D-per-ip-realm). The realm's worlds
//! share one limit, the first world's; a world booting with another is refused.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub struct RealmPlayersPerIp {
    realm: String,
    total: Arc<Mutex<HashMap<String, i32>>>,
    limit: Mutex<Option<i32>>,
}

fn merge(map: &mut HashMap<String, i32>, host: &str, delta: i32) {
    let n = map.get(host).copied().unwrap_or(0) + delta;
    if n == 0 {
        map.remove(host);
    } else {
        map.insert(host.to_string(), n);
    }
}

impl RealmPlayersPerIp {
    pub fn new(realm: &str) -> RealmPlayersPerIp {
        RealmPlayersPerIp { realm: realm.to_string(), total: Arc::default(), limit: Mutex::new(None) }
    }

    /// A world of the realm whose limit is `world_limit`; refused when the realm's worlds here count another.
    pub fn join(&self, world_limit: i32) -> Result<WorldPlayersPerIp, String> {
        let mut limit = self.limit.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(l) = *limit
            && l != world_limit
        {
            return Err(format!(
                "max_players_per_ip is the realm's: realm {}'s worlds in this JVM count {l}, and this one {world_limit}; set it in the realm's conf, not one world's overrides",
                self.realm
            ));
        }
        *limit = Some(world_limit);
        Ok(WorldPlayersPerIp { total: self.total.clone(), mine: HashMap::new() })
    }
}

/// One world's share of the realm's count (`WorldHost.PlayersPerIp`).
pub struct WorldPlayersPerIp {
    total: Arc<Mutex<HashMap<String, i32>>>,
    /// This world's own players by host. Its game thread, then whoever closes it after the game thread has stopped.
    mine: HashMap<String, i32>,
}

impl WorldPlayersPerIp {
    /// This world's players from `host` changed by `delta`. Its game thread.
    pub fn changed(&mut self, host: &str, delta: i32) {
        merge(&mut self.mine, host, delta);
        merge(&mut self.total.lock().unwrap_or_else(std::sync::PoisonError::into_inner), host, delta);
    }

    /// The players from `host` the limit counts. Its game thread.
    pub fn count(&self, host: &str) -> i32 {
        self.total.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(host).copied().unwrap_or(0)
    }

    /// The world has stopped: its players no longer count.
    pub fn close(&mut self) {
        let mut total = self.total.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for (host, n) in self.mine.drain() {
            merge(&mut total, &host, -n);
        }
    }
}

impl fastrsc_server::game_server::PlayersPerIp for WorldPlayersPerIp {
    fn changed(&mut self, host: &str, delta: i32) {
        WorldPlayersPerIp::changed(self, host, delta);
    }

    fn count(&self, host: &str) -> i32 {
        WorldPlayersPerIp::count(self, host)
    }

    fn close(&mut self) {
        WorldPlayersPerIp::close(self);
    }
}
