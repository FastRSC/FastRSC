//! [`ProcessLive`]: the game process as the routes read it, from the worlds it serves map links for: each world's rows
//! from its map hub, the memory asks and the website's token by its realm's map links, its link from [`WorldLinks`].

use std::sync::Arc;

use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::Node;
use fastrsc_map::map_token::Audience;
use fastrsc_server::net::map_links::MapLinks;

use crate::live::Live;
use crate::world_links::WorldLinks;

/// The worlds a process serves map links for, as they are now: `f` run on each one's realm, number and map links, in
/// the process's order.
pub trait Worlds: Send + Sync {
    fn each(&self, f: &mut dyn FnMut(&str, i32, &Arc<MapLinks>));
}

/// The process's worlds as the routes read them.
pub struct ProcessLive {
    worlds: Box<dyn Worlds>,
    links: Option<WorldLinks>,
}

impl ProcessLive {
    /// `links` none: no world has a link.
    pub fn new(worlds: Box<dyn Worlds>, links: Option<WorldLinks>) -> ProcessLive {
        ProcessLive { worlds, links }
    }

    /// The map links of world `number` of `realm` where this process serves it, else of another world of the realm
    /// here.
    fn maps(&self, realm: &str, number: i32) -> Option<Arc<MapLinks>> {
        let mut to: Option<Arc<MapLinks>> = None;
        self.worlds.each(&mut |r, n, m| {
            if r == realm && (to.is_none() || n == number) {
                to = Some(m.clone());
            }
        });
        to
    }
}

impl Live for ProcessLive {
    fn world(&self, number: i32, f: &mut dyn FnMut(&FeedWorld)) -> bool {
        let mut found = None;
        self.worlds.each(&mut |_, n, m| {
            if found.is_none() && n == number {
                found = Some(m.hub().with_world(number, |fw| f(fw)).is_some());
            }
        });
        found.unwrap_or(false)
    }

    fn link(&self, number: i32) -> Option<String> {
        self.links.as_ref().and_then(|l| l.url(number))
    }

    fn memory(&self, realm: &str, msg: &Node, answer: Box<dyn FnOnce(String) + Send>) -> bool {
        let Some(maps) = self.maps(realm, msg.path("world").as_int_or(0)) else { return false };
        maps.memory_now().ask(msg, answer);
        true
    }

    fn website(&self, realm: &str, token: &str) -> bool {
        self.maps(realm, 0).is_some_and(|m| m.verify(token).is_ok_and(|t| t.audience == Audience::Site))
    }
}
