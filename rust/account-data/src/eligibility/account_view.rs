use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::{AccountFacts, Held};
use crate::cache::CacheValues;
use crate::container::{Bank, Holdings, Inventory};
use crate::quest::Quests;
use crate::stats::Stats;

/// An [`AccountFacts`] with some reads replaced: each projection that is given replaces the base's, and every other
/// read is the base's own.
pub struct AccountView<'a> {
    base: &'a (dyn AccountFacts + 'a),
    inventory: Option<Held<'a, dyn Inventory + 'a>>,
    pos: Option<Point>,
    quests: Option<Held<'a, Quests>>,
    stats: Option<Held<'a, Stats>>,
}

impl<'a> AccountView<'a> {
    /// `base` with the given reads replaced. The projections on `dyn AccountFacts` share their names with the
    /// trait's own, which makes them ambiguous to call: a caller holding only a `&dyn AccountFacts` builds its view
    /// here.
    pub fn new(
        base: &'a (dyn AccountFacts + 'a),
        inventory: Option<Held<'a, dyn Inventory + 'a>>,
        pos: Option<Point>,
        quests: Option<Held<'a, Quests>>,
        stats: Option<Held<'a, Stats>>,
    ) -> AccountView<'a> {
        AccountView { base, inventory, pos, quests, stats }
    }
}

impl AccountFacts for AccountView<'_> {
    fn inventory(&self) -> &dyn Inventory {
        match &self.inventory {
            Some(inventory) => &**inventory,
            None => self.base.inventory(),
        }
    }

    fn pos(&self) -> Point {
        self.pos.unwrap_or_else(|| self.base.pos())
    }

    fn owned(&self) -> Holdings<'_> {
        match &self.inventory {
            Some(inventory) => Holdings::new(&**inventory, self.base.bank()),
            None => self.base.owned(),
        }
    }

    fn server_data(&self) -> &ServerData {
        self.base.server_data()
    }

    fn bank(&self) -> &dyn Bank {
        self.base.bank()
    }

    fn stats(&self) -> &Stats {
        match &self.stats {
            Some(stats) => stats,
            None => self.base.stats(),
        }
    }

    fn quests(&self) -> &Quests {
        match &self.quests {
            Some(quests) => quests,
            None => self.base.quests(),
        }
    }

    fn username(&self) -> Option<&str> {
        self.base.username()
    }

    fn groups(&self) -> &[String] {
        self.base.groups()
    }

    fn online(&self) -> bool {
        self.base.online()
    }

    fn cache_values(&self) -> &CacheValues {
        self.base.cache_values()
    }
}
