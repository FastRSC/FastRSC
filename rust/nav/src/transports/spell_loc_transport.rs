//! `openrsc.nav.transports.SpellLocTransport`.

use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::geometry::Point;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, EngageSpec, Scenery, Target};
use crate::transports::spell_transport::RuneCost;

/// Cast a spell on a scenery object from one entry tile and be moved to a fixed tile, spending the spell's runes.
/// Gated on the current Magic level, as the server checks it, and the runes carried.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/SpellHandler.java#L207>
/// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestDarkMetalGate.java#L90>.
#[derive(Clone, Debug)]
pub struct SpellLocTransport {
    placement_id: Option<String>,

    name: String,
    spell_id: i32,
    magic_level: i32,
    runes: RuneCost,
    object_id: i32,
    scenery_x: i32,
    scenery_y: i32,
    entry_x: i32,
    entry_y: i32,
    dest_x: i32,
    dest_y: i32,
    cost: i32,
}

impl SpellLocTransport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        spell_id: i32,
        magic_level: i32,
        runes: RuneCost,
        object_id: i32,
        scenery_x: i32,
        scenery_y: i32,
        entry_x: i32,
        entry_y: i32,
        dest_x: i32,
        dest_y: i32,
        cost: i32,
    ) -> SpellLocTransport {
        SpellLocTransport {
            placement_id: None,
            name: String::new(),
            spell_id,
            magic_level,
            runes,
            object_id,
            scenery_x,
            scenery_y,
            entry_x,
            entry_y,
            dest_x,
            dest_y,
            cost,
        }
    }

    pub fn with_placement(mut self, id: &str) -> SpellLocTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for SpellLocTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == self.entry_x && y == self.entry_y
    }

    fn entries(&self) -> Vec<Point> {
        vec![Point::of(self.entry_x, self.entry_y)]
    }

    fn scenery_anchor(&self) -> Option<Point> {
        Some(Point::of(self.scenery_x, self.scenery_y))
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(self.dest_x, self.dest_y)
    }

    fn prereq(&self) -> Prereq {
        let mut ps = Vec::with_capacity(self.runes.len() + 1);
        ps.push(Prereq::fact(Fact::skill_at_least(Skill::MAGIC, self.magic_level)));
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
        Some(EngageSpec::new(
            Action::Cast(self.spell_id),
            Target::Scenery(Scenery::new(self.object_id, self.scenery_x, self.scenery_y)),
            Vec::new(),
            true,
            None,
            false,
        ))
    }
}
