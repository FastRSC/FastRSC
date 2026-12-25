//! `openrsc.nav.transports.KeepLeFayeShipTransport`.

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::scenery_id;
use fastrsc_game_data::geometry::Point;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::engage_spec::{BespokeScript, EngageSpec};

pub const DOCK_X: i32 = 439;
pub const DOCK_Z: i32 = 504;
pub const LANDING_X: i32 = 456;
pub const LANDING_Z: i32 = 520;
const SHIP_X: i32 = 436;
const SHIP_Z: i32 = 504;

// High, for the wait on a second player that no gate shows.
const COST: i32 = 900;

/// The ship scenery the script clicks to stow away.
pub const STERN_ID: i32 = scenery_id::SHIP_BACK_MERCHANT;

/// Stowing away on the Catherby merchant ship into Keep Le Faye, played by a hand-written script from the dock tile.
/// The server refuses before Merlin's Crystal stage 2, and while Arhein stands within 9 tiles and is not busy; the
/// crossing therefore waits on another player keeping him busy, which no gate can state. Once aboard the player lands
/// inside the keep.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/MerlinsCrystal.java#L81>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L616>.
#[derive(Debug, Default)]
pub struct KeepLeFayeShipTransport {
    placement_id: Option<String>,
    name: String,
}

impl KeepLeFayeShipTransport {
    pub fn new() -> KeepLeFayeShipTransport {
        KeepLeFayeShipTransport::default()
    }

    pub fn with_placement(mut self, id: &str) -> KeepLeFayeShipTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for KeepLeFayeShipTransport {
    fn prereq(&self) -> Prereq {
        Prereq::fact(Fact::quest_at_least(QuestId::MERLINS_CRYSTAL.id(), 2))
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == DOCK_X && y == DOCK_Z
    }

    fn entries(&self) -> Vec<Point> {
        vec![Point::of(DOCK_X, DOCK_Z)]
    }

    fn scenery_anchor(&self) -> Option<Point> {
        Some(Point::of(SHIP_X, SHIP_Z))
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(LANDING_X, LANDING_Z)
    }

    fn cost(&self) -> i32 {
        COST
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
        Some("needs a second bot holding Arhein's menu".to_string())
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(EngageSpec::bespoke(BespokeScript::KEEP_LE_FAYE_SHIP))
    }
}
