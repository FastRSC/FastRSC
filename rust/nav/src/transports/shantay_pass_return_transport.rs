//! `openrsc.nav.transports.ShantayPassReturnTransport`.

use fastrsc_game_data::data::{item_id, scenery_id};
use fastrsc_game_data::geometry::Point;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::engage_spec::{Action, EngageSpec, Scenery, Target};

const STONE_GATE_ID: i32 = scenery_id::STONE_GATE;
const ANA_IN_A_BARREL_ITEM_ID: i32 = item_id::ANA_IN_A_BARREL;

pub const GATE_X: i32 = 62;

pub const GATE_Y: i32 = 733;

const ENTRY_X: [i32; 2] = [GATE_X, GATE_X + 1];

pub const ENTRY_Y: i32 = GATE_Y + 2;

pub const DEST_X: i32 = 62;

pub const DEST_Y: i32 = 732;

/// The Shantay Pass stone gate out of the desert: from south of it, a click moves the player to the north side, free.
/// Carrying Ana in a barrel, the click runs a Tourist Trap scene instead, so the crossing is gated on not carrying
/// her.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/touristtrap/TouristTrap.java#L2601>.
#[derive(Debug, Default)]
pub struct ShantayPassReturnTransport {
    placement_id: Option<String>,
    name: String,
}

impl ShantayPassReturnTransport {
    pub fn new() -> ShantayPassReturnTransport {
        ShantayPassReturnTransport::default()
    }

    pub fn with_placement(mut self, id: &str) -> ShantayPassReturnTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for ShantayPassReturnTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        if y != ENTRY_Y {
            return false;
        }
        ENTRY_X.contains(&x)
    }

    fn entries(&self) -> Vec<Point> {
        vec![Point::of(ENTRY_X[0], ENTRY_Y), Point::of(ENTRY_X[1], ENTRY_Y)]
    }

    fn scenery_anchor(&self) -> Option<Point> {
        Some(Point::of(GATE_X, GATE_Y))
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(DEST_X, DEST_Y)
    }

    fn prereq(&self) -> Prereq {
        Prereq::fact(Fact::not_carrying(ANA_IN_A_BARREL_ITEM_ID))
    }

    fn cost(&self) -> i32 {
        5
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
        Some(EngageSpec::of(Action::INTERACT_1, Target::Scenery(Scenery::new(STONE_GATE_ID, GATE_X, GATE_Y))))
    }
}
