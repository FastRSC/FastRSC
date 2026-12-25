//! `openrsc.nav.transports.GrewIslandRopeSwingTransport`.

use std::sync::LazyLock;

use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport, entries_for, enumerate_entries};
use crate::transports::agility_obstacles::AgilityObstacles;
use crate::transports::engage_spec::{BespokeScript, EngageSpec};

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::GREW_ISLAND_ROPE_SWING));

pub const ROPE_ATTACH_ID: i32 = 662;
pub const ROPE_TIED_ID: i32 = 663;

pub const ROPE_ITEM_ID: i32 = item_id::ROPE;

static FARE: LazyLock<Vec<Fare>> = LazyLock::new(|| vec![Fare::always(Consumed::new(ROPE_ITEM_ID, 1))]);
pub const MIN_AGILITY: i32 = 30;
const ISLAND_X: i32 = 664;

const ISLAND_Y: i32 = 755;

/// The rope swing onto Grew's island, played by a hand-written script: use a rope on the tree ([`ROPE_ATTACH_ID`]),
/// which spends the rope and turns the tree into the tied rope ([`ROPE_TIED_ID`]) for a minute, then click the tied
/// rope to swing across. The swing needs Agility 30. The way back is an ordinary [`AgilityObstacles`] row.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L802>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/agility/AgilityShortcuts.java#L416>.
#[derive(Debug)]
pub struct GrewIslandRopeSwingTransport {
    name: String,
    placement_id: Option<String>,
    attach_x: i32,
    attach_y: i32,
    dest_x: i32,
    dest_y: i32,
    entries: Vec<Point>,
    cost: i32,
}

/// The swing in `env`, or none when the world does not place the tree. It is fired from the tiles beside the tree
/// that are not on the island; from all of them when the walking components cannot tell the sides apart.
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let map = env.collision_map();
    let mut anchor: Option<Point> = None;
    let mut raw: Vec<Point> = Vec::new();
    for loc in env.scenery_locs() {
        if loc.id != ROPE_ATTACH_ID {
            continue;
        }
        if anchor.is_none() {
            anchor = Some(Point::of(loc.pos.x, loc.pos.y));
        }
        let around = match env.object_defs().get(ROPE_ATTACH_ID) {
            None => enumerate_entries(map, loc.pos.x, loc.pos.y),
            Some(def) => entries_for(map, loc.pos.x, loc.pos.y, def.width, def.height, loc.direction),
        };
        for p in around {
            if !raw.contains(&p) {
                raw.push(p);
            }
        }
    }
    let Some(anchor) = anchor else {
        return Vec::new();
    };
    let island = map.component_id(ISLAND_X, ISLAND_Y);
    let mut entries: Vec<Point> = Vec::new();
    for &e in &raw {
        let c = map.component_id(e.x, e.y);
        if c != 0 && c != island {
            entries.push(e);
        }
    }
    if entries.is_empty() {
        entries.extend_from_slice(&raw);
    }
    if entries.is_empty() {
        return Vec::new();
    }
    vec![Box::new(
        GrewIslandRopeSwingTransport::new(anchor.x, anchor.y, ISLAND_X, ISLAND_Y, entries, AgilityObstacles::COST)
            .with_placement(id),
    )]
}

impl GrewIslandRopeSwingTransport {
    pub(crate) fn new(
        attach_x: i32,
        attach_y: i32,
        dest_x: i32,
        dest_y: i32,
        entries: Vec<Point>,
        cost: i32,
    ) -> GrewIslandRopeSwingTransport {
        GrewIslandRopeSwingTransport {
            name: String::new(),
            placement_id: None,
            attach_x,
            attach_y,
            dest_x,
            dest_y,
            entries,
            cost,
        }
    }

    /// The tile the tree, and the tied rope after it, stands on.
    pub fn attach_x(&self) -> i32 {
        self.attach_x
    }

    pub fn attach_y(&self) -> i32 {
        self.attach_y
    }

    pub fn with_placement(mut self, id: &str) -> GrewIslandRopeSwingTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for GrewIslandRopeSwingTransport {
    fn prereq(&self) -> Prereq {
        Prereq::all(&[
            Prereq::fact(Fact::skill_at_least(Skill::AGILITY, MIN_AGILITY)),
            Prereq::fact(Fact::carried_at_least(ROPE_ITEM_ID, 1)),
        ])
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.iter().any(|e| e.x == x && e.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(self.dest_x, self.dest_y)
    }

    fn fares(&self) -> Vec<Fare> {
        FARE.clone()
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
