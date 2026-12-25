//! `openrsc.nav.transports.SpellTransport`.

use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Point, TeleportRegion};

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, EngageSpec, Target};

/// The runes one cast spends, item id to count, in the order given. Java's `LinkedHashMap`: a key put again keeps its
/// first place and takes the new count.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct RuneCost {
    entries: Vec<(i32, i32)>,
}

impl RuneCost {
    /// From `item_id, count` pairs; a trailing odd value is ignored.
    pub fn new(pairs: &[i32]) -> RuneCost {
        let mut cost = RuneCost::default();
        let mut i = 0;
        while i + 1 < pairs.len() {
            cost.put(pairs[i], pairs[i + 1]);
            i += 2;
        }
        cost
    }

    fn put(&mut self, item_id: i32, count: i32) {
        match self.entries.iter_mut().find(|(id, _)| *id == item_id) {
            Some(e) => e.1 = count,
            None => self.entries.push((item_id, count)),
        }
    }

    /// The `(item_id, count)` entries, in insertion order.
    pub fn entries(&self) -> &[(i32, i32)] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Cast a teleport spell on oneself and land on its fixed tile. It lists no entries: it fires from any tile of
/// [`TeleportRegion::SPELLS`]. Gated on the current Magic level, as the server checks it, the runes carried, which it
/// spends, and the account's opt-in to teleport spells.
///
/// Java's `static final Fact` constants are associated functions of the same names in snake case.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/SpellHandler.java#L207>.
#[derive(Clone, Debug)]
pub struct SpellTransport {
    placement_id: Option<String>,

    name: String,
    spell_id: i32,
    magic_level: i32,
    runes: RuneCost,
    dest_x: i32,
    dest_y: i32,
    cost: i32,
    price: i32,
    requires_quest_complete: i32,
    scroll_key: Option<String>,
}

impl SpellTransport {
    /// Every teleport is refused while Ana in a barrel is carried.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/SpellHandler.java#L1832>
    /// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/DragonstoneAmulet.java#L59>.
    pub fn not_holding_ana() -> Fact {
        Fact::not_carrying(item_id::ANA_IN_A_BARREL)
    }

    /// Every teleport destroys a carried plague sample.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/SpellHandler.java#L1867>
    /// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/DragonstoneAmulet.java#L81>.
    pub fn not_carrying_plague_sample() -> Fact {
        Fact::not_carrying(item_id::PLAGUE_SAMPLE)
    }

    /// A teleport from Karamja (for a spell, also from Brimhaven) destroys every Karamja rum carried. Required
    /// everywhere, since a route does not say where a teleport is taken from.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/SpellHandler.java#L1859>
    /// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/DragonstoneAmulet.java#L74>.
    pub fn not_carrying_karamja_rum() -> Fact {
        Fact::not_carrying(item_id::KARAMJA_RUM)
    }

    /// The account's opt-in to spending runes on teleport spells; not a server rule.
    pub fn opted_in() -> Fact {
        Fact::teleport_spells_allowed()
    }

    /// A teleport the server allows only once the reward scroll of quest `requires_quest_complete` has been read,
    /// which stores cache key `scroll_key`; `-1` and none for none. The scroll is untradable and given only on
    /// completion, so the gate asks for both the finished quest and the key; an account that does not track the key is
    /// answered by the quest alone.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/SpellHandler.java#L1839>,
    /// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/itemactions/InvAction.java#L466>
    /// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/itemactions/InvAction.java#L486>.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        spell_id: i32,
        magic_level: i32,
        runes: RuneCost,
        dest_x: i32,
        dest_y: i32,
        cost: i32,
        price: i32,
        requires_quest_complete: i32,
        scroll_key: Option<String>,
    ) -> SpellTransport {
        SpellTransport {
            placement_id: None,
            name: String::new(),
            spell_id,
            magic_level,
            // Insertion order is kept: it orders the gate's facts and the spend.
            runes,
            dest_x,
            dest_y,
            cost,
            price,
            requires_quest_complete,
            scroll_key,
        }
    }

    pub fn with_placement(mut self, id: &str) -> SpellTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for SpellTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        TeleportRegion::SPELLS.contains(x, y)
    }

    fn region(&self) -> Option<TeleportRegion> {
        Some(TeleportRegion::SPELLS)
    }

    fn entries(&self) -> Vec<Point> {
        Vec::new()
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(self.dest_x, self.dest_y)
    }

    fn prereq(&self) -> Prereq {
        let mut ps = Vec::with_capacity(self.runes.len() + 6);
        ps.push(Prereq::fact(SpellTransport::opted_in()));
        ps.push(Prereq::fact(SpellTransport::not_holding_ana()));
        ps.push(Prereq::fact(SpellTransport::not_carrying_plague_sample()));
        ps.push(Prereq::fact(SpellTransport::not_carrying_karamja_rum()));
        ps.push(Prereq::fact(Fact::skill_at_least(Skill::MAGIC, self.magic_level)));
        if self.requires_quest_complete >= 0 {
            ps.push(Prereq::fact(Fact::quest_complete(self.requires_quest_complete)));
        }
        if let Some(key) = &self.scroll_key {
            ps.push(Prereq::fact(Fact::cache_bool(key, true)));
        }
        for &(item, count) in self.runes.entries() {
            ps.push(Prereq::fact(Fact::carried_at_least(item, count)));
        }
        Prereq::all(&ps)
    }

    fn fares(&self) -> Vec<Fare> {
        self.runes.entries().iter().map(|&(item, count)| Fare::always(Consumed::new(item, i64::from(count)))).collect()
    }

    fn cost(&self) -> i32 {
        self.cost
    }

    fn price(&self) -> i32 {
        self.price
    }

    fn cost_override_key(&self) -> String {
        self.placement_id.clone().unwrap_or_else(|| self.name.clone())
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn assign_name(&mut self, name: String) {
        self.name = name;
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(EngageSpec::of(Action::Cast(self.spell_id), Target::SELF))
    }
}
