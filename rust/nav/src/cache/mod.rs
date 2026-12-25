//! `openrsc.nav.cache`: where a planner keeps what it computes. Of Java's implementations only [`NavCaches::none`]
//! (`NoNavCaches`) is nav's own; the others are its callers'.

/// `NavCache`: one store of a planner's.
pub trait NavCache<K, V>: Send + Sync {
    fn get_if_present(&self, key: &K) -> Option<V>;

    fn get(&self, key: K, loader: &mut dyn FnMut(&K) -> V) -> V;

    fn put(&self, key: K, value: V);

    fn invalidate(&self, key: &K);

    fn stats(&self) -> NavCacheStats;
}

/// `NavCacheStats`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavCacheStats {
    pub entries: i64,
    pub held_bytes: i64,
    pub hits: i64,
    pub misses: i64,
    pub loads: i64,
    pub load_nanos: i64,
    pub evicted_bytes: i64,
}

impl NavCacheStats {
    pub const NONE: NavCacheStats =
        NavCacheStats { entries: 0, held_bytes: 0, hits: 0, misses: 0, loads: 0, load_nanos: 0, evicted_bytes: 0 };

    pub fn hit_rate(&self) -> f64 {
        let asks = self.hits + self.misses;
        if asks == 0 { 1.0 } else { self.hits as f64 / asks as f64 }
    }

    pub fn miss_cost_ms(&self) -> f64 {
        if self.loads == 0 { 0.0 } else { self.load_nanos as f64 / self.loads as f64 / 1_000_000.0 }
    }
}

/// `NavStore`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavStore {
    METRICS,
    GOAL_LABELS,
    CLUSTER_LEGS,
}

/// `NavCaches`: how a planner keeps what it computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavCaches {
    _none: (),
}

impl NavCaches {
    /// `NavCaches.none()`: stores that keep nothing.
    pub fn none() -> NavCaches {
        NavCaches { _none: () }
    }

    pub fn weighed<K, V>(&self, _store: NavStore) -> Box<dyn NavCache<K, V>>
    where
        K: Send + Sync + 'static,
        V: Send + Sync + 'static,
    {
        Box::new(Nothing)
    }

    /// Whether these stores keep what they load, up to their budgets. An engine over stores that do holds what it
    /// loaded only weakly itself, so a store that claims to and keeps nothing has it rebuilt after every GC.
    pub fn retains(&self) -> bool {
        false
    }
}

struct Nothing;

impl<K, V> NavCache<K, V> for Nothing {
    fn get_if_present(&self, _key: &K) -> Option<V> {
        None
    }

    fn get(&self, key: K, loader: &mut dyn FnMut(&K) -> V) -> V {
        loader(&key)
    }

    fn put(&self, _key: K, _value: V) {}

    fn invalidate(&self, _key: &K) {}

    fn stats(&self) -> NavCacheStats {
        NavCacheStats::NONE
    }
}
