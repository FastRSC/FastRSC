//! `openrsc.bot.api.cache`.

use std::collections::HashMap;
use std::sync::LazyLock;

/// Player-cache values published for an account, as booleans and ints keyed by the server's own cache key names. A
/// key that is absent is one nobody tracks for this account; each reader picks the default that suits its question,
/// so none is built in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheValues {
    bools: HashMap<String, bool>,
    ints: HashMap<String, i32>,
}

static EMPTY: LazyLock<CacheValues> = LazyLock::new(CacheValues::default);

impl CacheValues {
    pub fn new(bools: HashMap<String, bool>, ints: HashMap<String, i32>) -> CacheValues {
        CacheValues { bools, ints }
    }

    /// `CacheValues.EMPTY`.
    pub fn empty() -> &'static CacheValues {
        &EMPTY
    }

    pub fn bools(&self) -> &HashMap<String, bool> {
        &self.bools
    }

    pub fn ints(&self) -> &HashMap<String, i32> {
        &self.ints
    }

    /// The boolean under `key`, or `dflt` when it is not tracked.
    pub fn bool(&self, key: &str, dflt: bool) -> bool {
        self.bools.get(key).copied().unwrap_or(dflt)
    }

    /// The int under `key`, or `dflt` when it is not tracked.
    pub fn int_value(&self, key: &str, dflt: i32) -> i32 {
        self.ints.get(key).copied().unwrap_or(dflt)
    }

    /// Whether `key` is tracked, as a boolean or an int.
    pub fn tracks(&self, key: &str) -> bool {
        self.bools.contains_key(key) || self.ints.contains_key(key)
    }
}
