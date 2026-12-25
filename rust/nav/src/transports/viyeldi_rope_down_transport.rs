//! `openrsc.nav.transports.ViyeldiRopeDownTransport`.

use std::sync::LazyLock;

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport, enumerate_entries};
use crate::transports::engage_spec::{BespokeScript, EngageSpec};
use crate::transports::spec::rows::{cache, carrying, not_quest_at_least, quest_complete, survives};

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::VIYELDI_ROPE_DOWN));

pub const BEAM_ID: i32 = 1156;
pub const ROPED_BEAM_ID: i32 = 1157;

pub const LAND_X: i32 = 426;
pub const LAND_Y: i32 = 3707;

pub const BEAM_KEY: &str = "legends_wooden_beam";

pub const ROPE_ITEM_ID: i32 = item_id::ROPE;

static ROPE_UNTIL_BEAM: LazyLock<Vec<Fare>> =
    LazyLock::new(|| vec![Fare::new(Prereq::fact(Fact::cache_bool(BEAM_KEY, false)), Consumed::new(ROPE_ITEM_ID, 1))]);

const FALL_DAMAGE: i32 = 15;

const ROPE_DOWN_COST: i32 = 180;

/// Down the rope from the Legends' Quest beam into the Viyeldi caves, played by a hand-written script: searching the
/// wooden beam ([`BEAM_ID`]) shows the tied rope ([`ROPED_BEAM_ID`]) for 8 ticks once [`BEAM_KEY`] is set, and the
/// roped beam's menu goes down. During the quest the descent needs Gujuo's potion and is refused from stage 9. After
/// it, on a world that keeps post-quest regions open, a rope used on the beam ties it, spending the rope, and sets the
/// key. One descent in five falls for 10 to 15 damage and still lands.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java#L259>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java#L211>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java#L243>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGameObjects.java#L781>.
#[derive(Debug)]
pub struct ViyeldiRopeDownTransport {
    name: String,
    placement_id: Option<String>,
    beam_x: i32,
    beam_y: i32,
    entries: Vec<Point>,
    cost: i32,
    ties_rope: bool,
}

/// The quest's own descent, or none when the world does not place the beam.
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    beam(env, id, false)
}

/// The descent after the quest, which ties a rope round the beam when none is tied, or none when the world does not
/// place the beam. Whether the world allows it is the declaring row's gate.
pub fn after_quest(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    beam(env, id, true)
}

fn beam(env: &ServerData, id: &str, ties_rope: bool) -> Vec<Box<dyn Transport>> {
    if let Some(loc) = env.scenery_locs().iter().find(|loc| loc.id == BEAM_ID) {
        let entries = enumerate_entries(env.collision_map(), loc.pos.x, loc.pos.y);
        if entries.is_empty() {
            return Vec::new();
        }
        return vec![Box::new(
            ViyeldiRopeDownTransport::new(loc.pos.x, loc.pos.y, entries, ROPE_DOWN_COST, ties_rope).with_placement(id),
        )];
    }
    Vec::new()
}

impl ViyeldiRopeDownTransport {
    pub(crate) fn new(
        beam_x: i32,
        beam_y: i32,
        entries: Vec<Point>,
        cost: i32,
        ties_rope: bool,
    ) -> ViyeldiRopeDownTransport {
        ViyeldiRopeDownTransport { name: String::new(), placement_id: None, beam_x, beam_y, entries, cost, ties_rope }
    }

    pub fn ties_rope(&self) -> bool {
        self.ties_rope
    }

    /// The tile the beam, and the roped beam, stand on.
    pub fn beam_x(&self) -> i32 {
        self.beam_x
    }

    pub fn beam_y(&self) -> i32 {
        self.beam_y
    }

    pub fn with_placement(mut self, id: &str) -> ViyeldiRopeDownTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for ViyeldiRopeDownTransport {
    fn prereq(&self) -> Prereq {
        if self.ties_rope {
            return Prereq::all(&[
                quest_complete(QuestId::LEGENDS_QUEST),
                Prereq::any(&[cache(BEAM_KEY), carrying(ROPE_ITEM_ID, 1)]),
                survives(FALL_DAMAGE),
            ]);
        }
        Prereq::all(&[cache(BEAM_KEY), cache("gujuo_potion"), not_quest_at_least(QuestId::LEGENDS_QUEST, 9)])
    }

    // Until the beam is in place: then the rope tied to it stays.
    fn fares(&self) -> Vec<Fare> {
        if self.ties_rope { ROPE_UNTIL_BEAM.clone() } else { Vec::new() }
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.iter().any(|e| e.x == x && e.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(LAND_X, LAND_Y)
    }

    fn cost(&self) -> i32 {
        self.cost
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(ENGAGE.clone())
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn assign_name(&mut self, name: String) {
        self.name = name;
    }

    fn cost_override_key(&self) -> String {
        self.placement_id.clone().unwrap_or_else(|| self.name.clone())
    }
}
