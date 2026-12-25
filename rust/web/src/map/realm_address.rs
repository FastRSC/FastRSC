//! `RealmAddress`: where a realm's map is served, content-addressed: `/c/<key>/<hash>/`, `hash` its bake's
//! ([`BakedTree`]), a hash of every file it serves. What a root serves never changes, so it may be cached for good; a
//! new bake is a new root, which the service takes up when it starts.

use std::sync::Arc;

use fastrsc_map_bake::baked_tree::BakedTree;

#[derive(Clone)]
pub struct RealmAddress {
    pub key: String,
    pub tree: Arc<BakedTree>,
}

impl RealmAddress {
    pub fn new(key: &str, tree: Arc<BakedTree>) -> RealmAddress {
        RealmAddress { key: key.to_string(), tree }
    }

    /// The path the realm's assets are served under, `/c/<key>/<hash>`.
    pub fn root(&self) -> String {
        format!("{}{}", self.prefix(), self.tree.hash())
    }

    pub fn prefix(&self) -> String {
        format!("/c/{}/", self.key)
    }

    /// Whether its bake holds the 3D world.
    pub fn has3d(&self) -> bool {
        self.tree.info().has3d
    }

    /// Whether `hash` is the root this service serves the realm under.
    pub fn serves(&self, hash: &str) -> bool {
        self.tree.hash() == hash
    }
}
