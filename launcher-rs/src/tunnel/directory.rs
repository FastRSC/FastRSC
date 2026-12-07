//! What the website said last (the launcher's `Directory`, docs/launcher-tunnel.md §2): the realms, their worlds with
//! each one's population and link, and the user's characters.

use crate::jstr::eq_ignore_case;
use crate::site::{Me, Realm, World as SiteWorld};

#[derive(Clone, Debug, Default)]
pub struct Directory {
    pub realms: Vec<Realm>,
    pub worlds: Vec<SiteWorld>,
    pub me: Option<Me>,
}

/// A world the launcher can carry a login to: its number, realm, population, whether full, and its JVM's link.
#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub world: i32,
    pub realm: String,
    pub live: bool,
    pub players: i32,
    pub full: bool,
    pub link: String,
}

impl Directory {
    /// The worlds of `realm` that have a link, the busiest first.
    pub fn worlds(&self, realm: &str) -> Vec<World> {
        let mut out = Vec::new();
        let Some(me) = &self.me else { return out };
        for w in &self.worlds {
            if !eq_ignore_case(&w.realm, realm) {
                continue;
            }
            if let Some(link) = me.link(w.world) {
                out.push(World {
                    world: w.world,
                    realm: w.realm.clone(),
                    live: w.live,
                    players: w.players,
                    full: w.full,
                    link,
                });
            }
        }
        out.sort_by(|a, b| {
            (!a.live).cmp(&!b.live).then((-(a.players as i64)).cmp(&-(b.players as i64))).then(a.world.cmp(&b.world))
        });
        out
    }

    /// The tick of the worlds whose JVM's link is `link`: their realm's.
    pub fn tick(&self, link: &str) -> Option<std::time::Duration> {
        let me = self.me.as_ref()?;
        let realm = &me.worlds.iter().find(|w| w.link == link)?.realm;
        let ms = self.realms.iter().find(|r| eq_ignore_case(&r.key, realm))?.tick_ms?;
        Some(std::time::Duration::from_millis(ms as u64))
    }

    pub fn world(&self, realm: &str, number: i32) -> Option<World> {
        self.worlds(realm).into_iter().find(|w| w.world == number)
    }

    /// The world `default` names now in `realm`: the busiest live world that is not full, else the busiest live one.
    pub fn default_world(&self, realm: &str) -> Option<World> {
        let mut live = None;
        for w in self.worlds(realm) {
            if w.live && !w.full {
                return Some(w);
            }
            if w.live && live.is_none() {
                live = Some(w);
            }
        }
        live
    }

    /// The user's character named `name`, its case ignored, as the website names it.
    pub fn character(&self, name: &str) -> Option<String> {
        let me = self.me.as_ref()?;
        me.characters.iter().find(|c| eq_ignore_case(&c.account, name)).map(|c| c.account.clone())
    }

    /// The user's character named `name` in `realm`, its case ignored, as the website names it.
    pub fn character_in(&self, name: &str, realm: &str) -> Option<String> {
        let me = self.me.as_ref()?;
        me.characters
            .iter()
            .find(|c| eq_ignore_case(&c.account, name) && eq_ignore_case(&c.realm, realm))
            .map(|c| c.account.clone())
    }

    /// The user's characters' names in `realm` (every realm's for None), each once.
    pub fn character_names(&self, realm: Option<&str>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(me) = &self.me {
            for c in &me.characters {
                if realm.map(|r| eq_ignore_case(&c.realm, r)).unwrap_or(true)
                    && !out.iter().any(|n| eq_ignore_case(n, &c.account))
                {
                    out.push(c.account.clone());
                }
            }
        }
        out
    }

    /// Where `name`'s character in `realm` is online now.
    pub fn online(&self, name: &str, realm: &str) -> Option<i32> {
        let me = self.me.as_ref()?;
        me.characters
            .iter()
            .find(|c| eq_ignore_case(&c.account, name) && eq_ignore_case(&c.realm, realm) && c.online.is_some())
            .and_then(|c| c.online)
    }

    pub fn realm_keys(&self) -> Vec<String> {
        self.realms.iter().map(|r| r.key.clone()).collect()
    }
}
