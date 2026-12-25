//! `openrsc.nav.transports.UndergroundPassEastGrillTransport`.

use std::sync::LazyLock;

use fastrsc_game_data::data::{item_id, scenery_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Transport, entries_for, enumerate_entries};
use crate::transports::agility_obstacles::AgilityObstacles;
use crate::transports::engage_spec::{BespokeScript, EngageSpec};
use crate::transports::spec::rows;

pub static ENGAGE: LazyLock<EngageSpec> =
    LazyLock::new(|| EngageSpec::bespoke(BespokeScript::UNDERGROUND_PASS_EAST_GRILL));

pub const CACHE_KEY: &str = "rope_wall_grill";

pub const GRILL_ID: i32 = scenery_id::WALL_GRILL_UNDERGROUND_PASS_EAST_SIDE;

pub const GRILL: Point = Point::of(762, 3463);

/// The one tile the server refuses a tie from.
pub const REFUSED: Point = Point::of(763, 3463);

/// The other tile beside the grill on the near side.
pub const TIE_FROM: Point = Point::of(763, 3462);

pub const LANDING: Point = Point::of(762, 3472);

pub const ROPE_ID: i32 = item_id::ROPE;

static CROSSES: LazyLock<Prereq> =
    LazyLock::new(|| Prereq::any(&[rows::cache(CACHE_KEY), Prereq::fact(Fact::carried_at_least(ROPE_ID, 1))]));

/// The Underground Pass east wall grill, played by a hand-written script: a rope tied to the grill sets the player's
/// [`CACHE_KEY`], and with it set a click climbs across. Finishing the quest removes the key, but tying a rope sets it
/// again at any stage and keeps the rope, from any tile but [`REFUSED`]. So the crossing is open to a player with the
/// key or a rope.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap2.java#L35>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap2.java#L131>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassIban.java#L95>.
#[derive(Debug)]
pub struct UndergroundPassEastGrillTransport {
    name: String,
    placement_id: Option<String>,
    entries: Vec<Point>,
}

/// The crossing in `env`, or none when the world does not place the grill. It is fired from the tiles beside the
/// grill that walk to [`TIE_FROM`].
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let mut beside: Vec<Point> = Vec::new();
    for loc in env.scenery_locs() {
        if loc.id != GRILL_ID || loc.pos.x != GRILL.x || loc.pos.y != GRILL.y {
            continue;
        }
        let around = match env.object_defs().get(GRILL_ID) {
            None => enumerate_entries(env.collision_map(), GRILL.x, GRILL.y),
            Some(def) => entries_for(env.collision_map(), GRILL.x, GRILL.y, def.width, def.height, loc.direction),
        };
        for p in around {
            if !beside.contains(&p) {
                beside.push(p);
            }
        }
    }
    let near_side = env.collision_map().component_id(TIE_FROM.x, TIE_FROM.y);
    let entries: Vec<Point> =
        beside.into_iter().filter(|p| env.collision_map().component_id(p.x, p.y) == near_side).collect();
    if entries.is_empty() {
        return Vec::new();
    }
    vec![Box::new(UndergroundPassEastGrillTransport::new(entries).with_placement(id))]
}

impl UndergroundPassEastGrillTransport {
    pub(crate) fn new(entries: Vec<Point>) -> UndergroundPassEastGrillTransport {
        UndergroundPassEastGrillTransport { name: String::new(), placement_id: None, entries }
    }

    pub fn with_placement(mut self, id: &str) -> UndergroundPassEastGrillTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for UndergroundPassEastGrillTransport {
    fn prereq(&self) -> Prereq {
        CROSSES.clone()
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.contains(&Point::of(x, y))
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn scenery_anchor(&self) -> Option<Point> {
        Some(GRILL)
    }

    fn destination_from(&self, _from: Point) -> Point {
        LANDING
    }

    fn cost(&self) -> i32 {
        AgilityObstacles::COST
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
