//! `RealmAddresses`: every realm's [`RealmAddress`], in the settings' order.

use crate::map::realm_address::RealmAddress;

#[derive(Clone)]
pub struct RealmAddresses {
    pub all: Vec<RealmAddress>,
}

impl RealmAddresses {
    pub fn new(all: Vec<RealmAddress>) -> RealmAddresses {
        RealmAddresses { all }
    }

    /// The realm `key`'s address. `NoSuchElementException` (`no realm <key>`) for a realm it has not, which fails the
    /// request asking.
    pub fn of(&self, key: &str) -> Result<&RealmAddress, String> {
        self.all.iter().find(|a| a.key == key).ok_or_else(|| format!("no realm {key}"))
    }
}
