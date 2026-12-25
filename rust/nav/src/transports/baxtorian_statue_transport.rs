//! `openrsc.nav.transports.BaxtorianStatueTransport`.

use std::sync::LazyLock;

use fastrsc_account_data::cache::CacheValues;
use fastrsc_game_data::data::{item_id, scenery_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{BespokeScript, EngageSpec};
use crate::transports::spec::rows::{to, uses_item};
use crate::transports::spec::scenery_obstacle::obstacle_anywhere;

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::BAXTORIAN_STATUE));

pub const STATUE_ID: i32 = scenery_id::STATUE_OF_GLARIAL;

pub const STANDS: &[i32] = &[
    scenery_id::STONE_STAND_WATERFALL,
    scenery_id::STONE_STAND_WATERFALL2,
    scenery_id::STONE_STAND_WATERFALL3,
    scenery_id::STONE_STAND_WATERFALL4,
    scenery_id::STONE_STAND_WATERFALL5,
    scenery_id::STONE_STAND_WATERFALL6,
];

pub const RUNES: &[i32] = &[item_id::AIR_RUNE, item_id::WATER_RUNE, item_id::EARTH_RUNE];

pub const AMULET: i32 = item_id::GLARIALS_AMULET;

static FARES: LazyLock<Vec<Fare>> = LazyLock::new(clauses);

const LANDING: Point = Point::of(647, 3267);

const COST: i32 = 100;

/// Glarial's amulet used on her statue in the Baxtorian cave, played by a hand-written script that first lays an air,
/// a water and an earth rune on each of the six stands ([`STANDS`]). A rune used on a stand is spent and stored under
/// [`cache_key`]; one used on a stand that already holds its kind is kept. Jagex's server, and fastrsc, open the
/// statue only once all 18 are placed, and fastrsc's quest reward clears them. Upstream's own test never runs, so
/// there the amulet alone opens it, and placing the runes costs nothing more.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L781-L796>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/plugins/com/openrsc/server/plugins/authentic/quests/members/Waterfall_Quest.java#L797-L819>.
#[derive(Debug)]
pub struct BaxtorianStatueTransport {
    name: String,
    placement_id: Option<String>,
    statue: Option<Point>,
    entries: Vec<Point>,
}

/// One crossing per placement of the statue with a tile that reaches the landing only through it.
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let mut out: Vec<Box<dyn Transport>> = Vec::new();
    for arm in obstacle_anywhere(STATUE_ID, to(LANDING.x, LANDING.y), COST, &[uses_item(AMULET, 0)]).expand(env, id) {
        out.push(Box::new(BaxtorianStatueTransport::new(arm.scenery_anchor(), arm.entries()).with_placement(id)));
    }
    out
}

/// The server's cache key for a rune of `rune`'s kind on `stand`.
pub fn cache_key(stand: i32, rune: i32) -> String {
    format!("waterfall_{stand}_{rune}")
}

pub fn placed(values: &CacheValues, stand: i32, rune: i32) -> bool {
    values.bool(&cache_key(stand, rune), false)
}

fn clauses() -> Vec<Fare> {
    let mut out = Vec::with_capacity(RUNES.len() * STANDS.len());
    for &rune in RUNES {
        for &stand in STANDS {
            out.push(Fare::new(Prereq::fact(Fact::cache_bool(&cache_key(stand, rune), false)), Consumed::new(rune, 1)));
        }
    }
    out
}

/// How many stands still want a rune of `rune`'s kind: 0 to 6.
pub fn missing(values: &CacheValues, rune: i32) -> i32 {
    let mut n = 0;
    for &stand in STANDS {
        if !placed(values, stand, rune) {
            n += 1;
        }
    }
    n
}

impl BaxtorianStatueTransport {
    pub(crate) fn new(statue: Option<Point>, entries: Vec<Point>) -> BaxtorianStatueTransport {
        BaxtorianStatueTransport { name: String::new(), placement_id: None, statue, entries }
    }

    pub fn with_placement(mut self, id: &str) -> BaxtorianStatueTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for BaxtorianStatueTransport {
    // The amulet and a full set of runes: the most one crossing spends, whatever the stands already hold.
    fn prereq(&self) -> Prereq {
        let mut carried = Vec::with_capacity(RUNES.len() + 1);
        carried.push(Prereq::fact(Fact::carried_at_least(AMULET, 1)));
        for &rune in RUNES {
            carried.push(Prereq::fact(Fact::carried_at_least(rune, STANDS.len() as i32)));
        }
        Prereq::all(&carried)
    }

    // A rune for each stand that still lacks one of its kind: what the server has placed stays.
    fn fares(&self) -> Vec<Fare> {
        FARES.clone()
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.iter().any(|e| e.x == x && e.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn destination_from(&self, _from: Point) -> Point {
        LANDING
    }

    fn scenery_anchor(&self) -> Option<Point> {
        self.statue
    }

    fn cost(&self) -> i32 {
        COST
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
