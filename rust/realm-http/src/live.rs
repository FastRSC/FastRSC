//! What the routes read of the game process ([`Live`]): its worlds' rows as their map feeds leave them, their link
//! URLs, and its hosted engines' memory, and what they are told of it once ([`Realms`]): the realms, their worlds in
//! the world list's order, what each one's 3D card is drawn from, and how many players fill a world of each.

use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::Node;
use std::path::PathBuf;

use crate::card3d::card_render::Inputs;
use crate::world_capacity::WorldCapacity;

/// The game process as the routes read it. Thread-safe.
pub trait Live: Send + Sync {
    /// `f` run on world `number`'s rows as the process holds them now, under their lock; false for a world the
    /// process does not run, whose feed is not read.
    fn world(&self, number: i32, f: &mut dyn FnMut(&FeedWorld)) -> bool;

    /// World `number`'s link URL; none while no endpoint serves it.
    fn link(&self, number: i32) -> Option<String>;

    /// The website's memory ask `msg` of realm `realm`'s hosted engines (docs/hosted-engine.md §10.1), whose `id` its
    /// answer carries: `answer` takes the `memory` event's data, once, on any thread. False where the realm has no
    /// engine here, `answer` not run.
    fn memory(&self, realm: &str, msg: &Node, answer: Box<dyn FnOnce(String) + Send>) -> bool;

    /// Whether `token` is the website's own map token (`site`) of realm `realm`, valid now.
    fn website(&self, realm: &str, token: &str) -> bool;
}

/// A realm the routes serve: its key, its worlds in the world list's order, what its 3D card is drawn from (none for
/// no card) and the map's bake of it, whose public ground floor tells its card's shot land from sea (none for the
/// realm's fixed spot when no one is about).
#[derive(Clone)]
pub struct Realm {
    pub key: String,
    pub worlds: Vec<i32>,
    pub inputs: Option<Inputs>,
    pub bake_dir: Option<PathBuf>,
}

/// What the routes are told of the process once.
#[derive(Clone)]
pub struct Realms {
    /// In the world list's order.
    pub realms: Vec<Realm>,
    pub capacity: WorldCapacity,
    /// Whether the browser client may play a world with a link (the website's `map.play`).
    pub browser: bool,
    /// How much lower than the worlds' the cards' threads' priority is (nice).
    pub card_nice: i32,
}

impl Realms {
    pub fn realm(&self, key: &str) -> Option<&Realm> {
        self.realms.iter().find(|r| r.key == key)
    }
}

/// The inputs of a realm's card: its data root and conf, and the client's cache; none where one is missing.
pub fn inputs(data_root: &std::path::Path, conf: &str, client_cache: Option<&PathBuf>) -> Option<Inputs> {
    Inputs::of(Some(data_root), Some(std::path::Path::new(conf)), client_cache.map(PathBuf::as_path))
}
