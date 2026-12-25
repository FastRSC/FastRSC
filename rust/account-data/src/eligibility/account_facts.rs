//! `AccountFacts.java`: the trait, its constants and static helpers, and `AccountFacts.Snapshot` as [`Snapshot`].

use fastrsc_game_data::geometry::{Point, wilderness};
use fastrsc_game_data::server_data::ServerData;

use super::{AccountView, Held};
use crate::cache::CacheValues;
use crate::container::{Bank, Holdings, Inventory};
use crate::quest::Quests;
use crate::stats::{Skill, Stats};

/// The group of an account tagged with none.
pub const DEFAULT_GROUP: &str = "default";

/// The group tag of an account that fights only in the defensive style.
pub const DEFENSIVE_ONLY_GROUP: &str = "thieving";

/// The prefix of a magic pure's group tag; such an account also fights only defensively.
pub const MAGIC_PURE_GROUP_PREFIX: &str = "magicpure-";

/// The account state that routing and eligibility checks read.
///
/// An implementation must be an immutable picture of one moment: every read of one instance describes the same
/// account at the same time, so it may be read from any thread while the account itself moves on.
///
/// The projections (`with_inventory`, `at`, `with_quests`, `with_stats`) are trait methods on a sized account and
/// inherent methods on `dyn AccountFacts`.
pub trait AccountFacts: Send + Sync {
    fn server_data(&self) -> &ServerData;

    /// Where the account stands; [`Point::UNKNOWN`] when that is not known.
    fn pos(&self) -> Point;

    fn inventory(&self) -> &dyn Inventory;

    fn bank(&self) -> &dyn Bank;

    /// [`AccountFacts::inventory`] and [`AccountFacts::bank`] as one pair.
    fn owned(&self) -> Holdings<'_>;

    fn stats(&self) -> &Stats;

    fn quests(&self) -> &Quests;

    fn username(&self) -> Option<&str>;

    /// The account's group tags; `[`[`DEFAULT_GROUP`]`]` when it has none.
    fn groups(&self) -> &[String];

    /// Whether the account is logged in; an instance kept past a logout still answers as it did.
    fn online(&self) -> bool;

    /// The player-cache values published for this account.
    fn cache_values(&self) -> &CacheValues;

    /// This account carrying `inventory` instead; [`AccountFacts::owned`] follows it.
    fn with_inventory<'s>(&'s self, inventory: impl Into<Held<'s, dyn Inventory + 's>>) -> AccountView<'s>
    where
        Self: Sized,
    {
        AccountView::new(self, Some(inventory.into()), None, None, None)
    }

    /// This account standing on tile `(x, z)` instead.
    fn at(&self, x: i32, z: i32) -> AccountView<'_>
    where
        Self: Sized,
    {
        AccountView::new(self, None, Some(Point::of(x, z)), None, None)
    }

    fn with_quests<'s>(&'s self, quests: impl Into<Held<'s, Quests>>) -> AccountView<'s>
    where
        Self: Sized,
    {
        AccountView::new(self, None, None, Some(quests.into()), None)
    }

    fn with_stats<'s>(&'s self, stats: impl Into<Held<'s, Stats>>) -> AccountView<'s>
    where
        Self: Sized,
    {
        AccountView::new(self, None, None, None, Some(stats.into()))
    }
}

impl<'b> dyn AccountFacts + 'b {
    /// This account carrying `inventory` instead; [`AccountFacts::owned`] follows it.
    pub fn with_inventory<'s>(&'s self, inventory: impl Into<Held<'s, dyn Inventory + 's>>) -> AccountView<'s>
    where
        'b: 's,
    {
        AccountView::new(self, Some(inventory.into()), None, None, None)
    }

    /// This account standing on tile `(x, z)` instead.
    pub fn at<'s>(&'s self, x: i32, z: i32) -> AccountView<'s>
    where
        'b: 's,
    {
        AccountView::new(self, None, Some(Point::of(x, z)), None, None)
    }

    pub fn with_quests<'s>(&'s self, quests: impl Into<Held<'s, Quests>>) -> AccountView<'s>
    where
        'b: 's,
    {
        AccountView::new(self, None, None, Some(quests.into()), None)
    }

    pub fn with_stats<'s>(&'s self, stats: impl Into<Held<'s, Stats>>) -> AccountView<'s>
    where
        'b: 's,
    {
        AccountView::new(self, None, None, None, Some(stats.into()))
    }
}

/// Whether an account in `groups` fights only in the defensive style: one tagged [`DEFENSIVE_ONLY_GROUP`] or with a
/// [`MAGIC_PURE_GROUP_PREFIX`] tag.
pub fn defensive_only(groups: &[String]) -> bool {
    groups.iter().any(|g| g == DEFENSIVE_ONLY_GROUP || g.starts_with(MAGIC_PURE_GROUP_PREFIX))
}

/// Whether an account in `groups` must gain no Prayer experience, which would raise its combat level. The same
/// accounts as [`defensive_only`].
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/Formulae.java#L424">Formulae.getCombatLevel</a>
pub fn avoids_prayer_xp(groups: &[String]) -> bool {
    defensive_only(groups)
}

/// The combat level of `stats`' base levels.
pub fn combat_level(stats: &Stats) -> i32 {
    combat_level_of(
        stats.base_level(Skill::ATTACK),
        stats.base_level(Skill::DEFENSE),
        stats.base_level(Skill::STRENGTH),
        stats.base_level(Skill::HITS),
        stats.base_level(Skill::RANGED),
        stats.base_level(Skill::PRAYER),
        stats.base_level(Skill::MAGIC),
    )
}

/// The server's combat level formula, with Ranged, Prayer and Magic all counting, as they do by default. 0 when
/// Attack, Defense, Strength and Hits are all 0, as for stats not yet known.
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/Formulae.java#L424">Formulae.getCombatLevel</a>
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/ServerConfiguration.java#L486">ServerConfiguration.initConfig</a>
pub fn combat_level_of(att: i32, def: i32, str: i32, hits: i32, range: i32, pray: i32, magic: i32) -> i32 {
    if att.wrapping_add(def).wrapping_add(str).wrapping_add(hits) == 0 {
        return 0;
    }
    let attack = f64::from(att.wrapping_add(str));
    let defense = f64::from(def.wrapping_add(hits));
    let mage = f64::from(pray.wrapping_add(magic)) / 8.0;
    let level = if attack < f64::from(range) * 1.5 {
        (2.0 * defense + f64::from(3i32.wrapping_mul(range))) / 8.0 + mage
    } else {
        (attack + defense) / 4.0 + mage
    };
    level.floor() as i32
}

/// The wilderness level of tile `(x, z)` on any floor, as the server computes it; 0 outside the wilderness.
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Point.java#L372">Point.wildernessLevel</a>
pub fn wilderness_level(x: i32, z: i32) -> i32 {
    wilderness::level(x, z)
}

/// `AccountFacts.Snapshot`: an account as plain data, not logged in. Absent cache values read as
/// [`CacheValues::empty`] and absent groups as [`DEFAULT_GROUP`].
pub struct Snapshot<'a> {
    server_data: &'a ServerData,
    pos: Point,
    inventory: Held<'a, dyn Inventory + 'a>,
    bank: Held<'a, dyn Bank + 'a>,
    stats: Held<'a, Stats>,
    quests: Held<'a, Quests>,
    cache_values: Held<'a, CacheValues>,
    username: Option<String>,
    groups: Vec<String>,
}

impl<'a> Snapshot<'a> {
    /// The record's canonical constructor, of `owned`'s inventory and bank.
    #[allow(clippy::too_many_arguments)]
    pub fn of_holdings(
        server_data: &'a ServerData,
        pos: Point,
        owned: Holdings<'a>,
        stats: impl Into<Held<'a, Stats>>,
        quests: impl Into<Held<'a, Quests>>,
        cache_values: Option<Held<'a, CacheValues>>,
        username: Option<String>,
        groups: Vec<String>,
    ) -> Snapshot<'a> {
        Snapshot::full(server_data, owned.inventory(), owned.bank(), stats, quests, pos, cache_values, username, groups)
    }

    /// A copy of what `facts` reads, now not logged in.
    pub fn from(facts: &'a (dyn AccountFacts + 'a)) -> Snapshot<'a> {
        Snapshot::of_holdings(
            facts.server_data(),
            facts.pos(),
            facts.owned(),
            facts.stats(),
            facts.quests(),
            Some(Held::Borrowed(facts.cache_values())),
            facts.username().map(str::to_string),
            facts.groups().to_vec(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn full(
        server_data: &'a ServerData,
        inventory: impl Into<Held<'a, dyn Inventory + 'a>>,
        bank: impl Into<Held<'a, dyn Bank + 'a>>,
        stats: impl Into<Held<'a, Stats>>,
        quests: impl Into<Held<'a, Quests>>,
        pos: Point,
        cache_values: Option<Held<'a, CacheValues>>,
        username: Option<String>,
        groups: Vec<String>,
    ) -> Snapshot<'a> {
        Snapshot {
            server_data,
            pos,
            inventory: inventory.into(),
            bank: bank.into(),
            stats: stats.into(),
            quests: quests.into(),
            cache_values: cache_values.unwrap_or(Held::Borrowed(CacheValues::empty())),
            username,
            groups: if groups.is_empty() { vec![DEFAULT_GROUP.to_string()] } else { groups },
        }
    }

    pub fn with_cache_values(
        server_data: &'a ServerData,
        inventory: impl Into<Held<'a, dyn Inventory + 'a>>,
        bank: impl Into<Held<'a, dyn Bank + 'a>>,
        stats: impl Into<Held<'a, Stats>>,
        quests: impl Into<Held<'a, Quests>>,
        pos: Point,
        cache_values: impl Into<Held<'a, CacheValues>>,
    ) -> Snapshot<'a> {
        Snapshot::full(
            server_data,
            inventory,
            bank,
            stats,
            quests,
            pos,
            Some(cache_values.into()),
            None,
            vec![DEFAULT_GROUP.to_string()],
        )
    }

    /// ```no_run
    /// # use fastrsc_account_data::container::{MutableBank, MutableInventory};
    /// # use fastrsc_account_data::eligibility::{AccountFacts, Snapshot};
    /// # use fastrsc_account_data::quest::MutableQuests;
    /// # use fastrsc_account_data::stats::MutableStats;
    /// # use fastrsc_game_data::geometry::Point;
    /// # fn bake(data: &fastrsc_game_data::server_data::ServerData, entry: Point) {
    /// let fresh = Snapshot::new(
    ///     data,
    ///     MutableInventory::new().snapshot(),
    ///     MutableBank::new().snapshot(),
    ///     MutableStats::new().snapshot(),
    ///     MutableQuests::new().snapshot(),
    ///     entry,
    /// );
    /// let moved = fresh.at(entry.x + 1, entry.y);
    /// let copy = Snapshot::from(&moved);
    /// # let _ = copy.pos();
    /// # }
    /// ```
    pub fn new(
        server_data: &'a ServerData,
        inventory: impl Into<Held<'a, dyn Inventory + 'a>>,
        bank: impl Into<Held<'a, dyn Bank + 'a>>,
        stats: impl Into<Held<'a, Stats>>,
        quests: impl Into<Held<'a, Quests>>,
        pos: Point,
    ) -> Snapshot<'a> {
        Snapshot::with_cache_values(server_data, inventory, bank, stats, quests, pos, CacheValues::empty())
    }
}

impl AccountFacts for Snapshot<'_> {
    fn server_data(&self) -> &ServerData {
        self.server_data
    }

    fn pos(&self) -> Point {
        self.pos
    }

    fn inventory(&self) -> &dyn Inventory {
        &*self.inventory
    }

    fn bank(&self) -> &dyn Bank {
        &*self.bank
    }

    fn owned(&self) -> Holdings<'_> {
        Holdings::new(&*self.inventory, &*self.bank)
    }

    fn stats(&self) -> &Stats {
        &self.stats
    }

    fn quests(&self) -> &Quests {
        &self.quests
    }

    fn username(&self) -> Option<&str> {
        self.username.as_deref()
    }

    fn groups(&self) -> &[String] {
        &self.groups
    }

    fn online(&self) -> bool {
        false
    }

    fn cache_values(&self) -> &CacheValues {
        &self.cache_values
    }
}
