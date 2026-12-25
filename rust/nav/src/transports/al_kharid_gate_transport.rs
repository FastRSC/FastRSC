//! `openrsc.nav.transports.AlKharidGateTransport`.

use std::sync::LazyLock;

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::{item_id, npc_id};
use fastrsc_game_data::geometry::Point;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, EngageSpec, Npcs, Target};

pub const NPC_ID_LUMBRIDGE: i32 = npc_id::BORDER_GUARD_LUMBRIDGE;
pub const NPC_ID_ALKHARID: i32 = npc_id::BORDER_GUARD_ALKHARID;
const COINS_ITEM_ID: i32 = item_id::COINS;

static TOLL: LazyLock<Vec<Fare>> = LazyLock::new(|| {
    vec![Fare::new(
        Prereq::not_fact(Fact::quest_at_least(QuestId::PRINCE_ALI_RESCUE.id(), 3)),
        Consumed::new(COINS_ITEM_ID, 10),
    )]
});
pub const WEST_TILE_X: i32 = 91;
pub const EAST_TILE_X: i32 = 92;
pub const GATE_Y: i32 = 649;

/// One direction through the Al Kharid toll gate, by talking to the border guard on the entry side. Whoever is at
/// Prince Ali Rescue stage 3 or has completed it passes free and lands a tile further on; anyone else answers the toll
/// menu, pays 10 coins and is walked through. The server picks the flow by quest stage, not by which of the four
/// transports was planned, so a toll arm spends coins only for a player the server will charge.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/alkharid/BorderGuard.java#L20>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/alkharid/BorderGuard.java#L47>.
#[derive(Debug)]
pub struct AlKharidGateTransport {
    placement_id: Option<String>,
    free: bool,
    from_east: bool,
    spec: EngageSpec,
    name: String,
}

impl AlKharidGateTransport {
    fn new(free: bool, from_east: bool) -> AlKharidGateTransport {
        let spec = EngageSpec::of_dialog(
            Action::INTERACT_1,
            Target::Npcs(Npcs {
                server_indexes: Vec::new(),
                npc_ids: vec![if from_east { NPC_ID_LUMBRIDGE } else { NPC_ID_ALKHARID }],
            }),
            vec![vec!["yes".to_string()]],
        );
        AlKharidGateTransport { placement_id: None, free, from_east, spec, name: String::new() }
    }

    /// The 10-coin toll, from the east tile ([`EAST_TILE_X`]) to the west.
    pub fn toll_westward() -> AlKharidGateTransport {
        AlKharidGateTransport::new(false, true)
    }

    pub fn toll_eastward() -> AlKharidGateTransport {
        AlKharidGateTransport::new(false, false)
    }

    /// The free passage, from the east tile to the west.
    pub fn free_westward() -> AlKharidGateTransport {
        AlKharidGateTransport::new(true, true)
    }

    pub fn free_eastward() -> AlKharidGateTransport {
        AlKharidGateTransport::new(true, false)
    }

    pub fn with_placement(mut self, id: &str) -> AlKharidGateTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for AlKharidGateTransport {
    fn prereq(&self) -> Prereq {
        if self.free {
            Prereq::fact(Fact::quest_at_least(QuestId::PRINCE_ALI_RESCUE.id(), 3))
        } else {
            Prereq::fact(Fact::carried_at_least(COINS_ITEM_ID, 10))
        }
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == (if self.from_east { EAST_TILE_X } else { WEST_TILE_X }) && y == GATE_Y
    }

    fn scenery_anchor(&self) -> Option<Point> {
        Some(Point::of(EAST_TILE_X, GATE_Y))
    }

    fn entries(&self) -> Vec<Point> {
        vec![Point::of(if self.from_east { EAST_TILE_X } else { WEST_TILE_X }, GATE_Y)]
    }

    fn destination_from(&self, _from: Point) -> Point {
        if self.from_east {
            Point::of(if self.free { WEST_TILE_X - 1 } else { WEST_TILE_X }, GATE_Y)
        } else {
            Point::of(if self.free { EAST_TILE_X + 1 } else { EAST_TILE_X }, GATE_Y)
        }
    }

    // Free once Prince Ali Rescue reaches stage 3 or is complete.
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/alkharid/BorderGuard.java#L20
    fn fares(&self) -> Vec<Fare> {
        if self.free { Vec::new() } else { TOLL.clone() }
    }

    fn cost(&self) -> i32 {
        if self.free { 80 } else { 150 }
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn assign_name(&mut self, name: String) {
        self.name = name;
    }

    fn arm(&self) -> Option<String> {
        Some(format!("{}{}", if self.free { "free" } else { "toll" }, if self.from_east { "West" } else { "East" }))
    }

    fn cost_override_key(&self) -> String {
        self.placement_id.clone().unwrap_or_else(|| "Al Kharid border".to_string())
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(self.spec.clone())
    }
}
