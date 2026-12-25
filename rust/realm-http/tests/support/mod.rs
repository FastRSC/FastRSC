//! The game process as the tests give it: worlds' rows fed by hand, the links named, no memory.

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::Node;
use fastrsc_realm_http::live::Live;

#[derive(Default)]
pub struct FedLive {
    pub worlds: HashMap<i32, Mutex<FeedWorld>>,
    pub links: HashMap<i32, String>,
}

impl FedLive {
    pub fn with(mut self, w: FeedWorld) -> FedLive {
        self.worlds.insert(w.number(), Mutex::new(w));
        self
    }
}

impl Live for FedLive {
    fn world(&self, number: i32, f: &mut dyn FnMut(&FeedWorld)) -> bool {
        let Some(w) = self.worlds.get(&number) else { return false };
        f(&w.lock().unwrap_or_else(PoisonError::into_inner));
        true
    }

    fn link(&self, number: i32) -> Option<String> {
        self.links.get(&number).cloned()
    }

    fn memory(&self, _: &str, _: &Node, _: Box<dyn FnOnce(String) + Send>) -> bool {
        false
    }

    fn website(&self, _: &str, _: &str) -> bool {
        false
    }
}
