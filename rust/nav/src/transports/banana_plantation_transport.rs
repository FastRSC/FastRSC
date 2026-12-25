//! `openrsc.nav.transports.BananaPlantationTransport`.

use std::sync::LazyLock;

use fastrsc_game_data::data::{item_id, npc_id};
use fastrsc_game_data::geometry::Point;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::engage_spec::{BespokeScript, EngageSpec};

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::BANANA_PLANTATION));

pub const COINS: i32 = item_id::COINS;
pub const BANANA: i32 = item_id::BANANA;
pub const LUTHAS: i32 = npc_id::LUTHAS;
pub const BANANA_TREE: i32 = 183;
pub const CRATE_ID: i32 = 182;
pub const CRATE_X: i32 = 337;
pub const CRATE_Y: i32 = 711;

pub const FARE: i32 = 30;

// A last resort beside any real route, yet far below the engine's unreachable weight, so that a route through it
// still sums to a finite cost.
const COST: i32 = 1_000_000;

pub const CRATE_CAPACITY: i32 = 10;

const ENTRY: [Point; 4] = [Point::of(339, 706), Point::of(338, 706), Point::of(340, 707), Point::of(339, 708)];

/// A way off Karamja for a player too poor for the ships' [`FARE`]-coin fare: earn it on Luthas's banana plantation,
/// played by a hand-written script. Luthas pays [`FARE`] coins for a crate filled with [`CRATE_CAPACITY`] bananas, as
/// often as asked. The transport never moves the player itself: once the fare is carried, the ships are eligible and
/// far cheaper, and the next plan takes one. Its destination is where that ship would land, one transport per ship.
/// It has no fare: it earns the coins the ship then takes, so nothing needs funding beforehand.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/PiratesTreasure.java#L79>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/PiratesTreasure.java#L275>.
#[derive(Debug)]
pub struct BananaPlantationTransport {
    placement_id: Option<String>,
    name: String,
    dest_x: i32,
    dest_y: i32,
}

impl BananaPlantationTransport {
    /// The way off the island that ends where a ship lands on `(dest_x, dest_y)`.
    pub fn new(dest_x: i32, dest_y: i32) -> BananaPlantationTransport {
        BananaPlantationTransport { placement_id: None, name: String::new(), dest_x, dest_y }
    }

    pub fn with_placement(mut self, id: &str) -> BananaPlantationTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for BananaPlantationTransport {
    fn prereq(&self) -> Prereq {
        // Only while the fare is not carried: for a player who has it, the ships are the way.
        Prereq::fact(Fact::not_carrying_at_most(item_id::COINS, FARE - 1))
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        ENTRY.iter().any(|e| e.x == x && e.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        ENTRY.to_vec()
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(self.dest_x, self.dest_y)
    }

    fn cost(&self) -> i32 {
        COST
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(ENGAGE.clone())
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

    fn note(&self) -> Option<String> {
        Some(format!("earns the {FARE}-coin fare picking bananas for Luthas"))
    }
}
