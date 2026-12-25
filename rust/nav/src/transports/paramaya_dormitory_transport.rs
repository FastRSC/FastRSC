//! `openrsc.nav.transports.ParamayaDormitoryTransport`.

use std::sync::LazyLock;

use fastrsc_game_data::data::{item_id, npc_id, scenery_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{BespokeScript, EngageSpec};
use crate::transports::spec::rows::to;
use crate::transports::spec::scripted_climb;
use crate::transports::spec::transport_spec::TransportSpec;

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::PARAMAYA_DORMITORY));

pub const LADDER_ID: i32 = scenery_id::LADDER_PARAMAYA_DORMITORY_UP;

pub const TICKET_ITEM_ID: i32 = item_id::PARAMAYA_REST_TICKET;

pub const KALEB_NPC_ID: i32 = npc_id::KALEB;

/// One night's ticket, in coins.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/shilo/Kaleb.java#L54>.
pub const TICKET_PRICE: i32 = 35;

static FARE: LazyLock<Vec<Fare>> =
    LazyLock::new(|| vec![Fare::always(Consumed::new(item_id::COINS, i64::from(TICKET_PRICE)))]);

const TALK_COST: i32 = 150;

// Kaleb takes the coins before handing the ticket over, and a ticket with no slot for it falls to the floor:
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Inventory.java#L155
static GATE: LazyLock<Prereq> = LazyLock::new(|| {
    Prereq::all(&[
        Prereq::fact(Fact::carried_at_least(item_id::COINS, TICKET_PRICE)),
        Prereq::fact(Fact::room_for(TICKET_ITEM_ID, 1)),
    ])
});

/// The Paramaya hostel's ladder up to the dormitory, paid in coins alone and played by a hand-written script: buy one
/// rest ticket from Kaleb, the barman beside the ladder, then climb, and the barman takes the ticket. The ticket is
/// bought and spent inside the crossing.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L159>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/shilo/Kaleb.java#L52>.
pub struct ParamayaDormitoryTransport {
    ladder: Box<dyn Transport>,
    name: String,
    placement_id: Option<String>,
}

/// The crossing at every placement of the ladder in `env`, declared by constant `id`.
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let mut out: Vec<Box<dyn Transport>> = Vec::new();
    for climb in scripted_climb::anywhere(LADDER_ID, to(395, 2713), &[]).expand(env, id) {
        out.push(Box::new(ParamayaDormitoryTransport::new(climb).with_placement(id)));
    }
    out
}

impl ParamayaDormitoryTransport {
    fn new(ladder: Box<dyn Transport>) -> ParamayaDormitoryTransport {
        ParamayaDormitoryTransport { ladder, name: String::new(), placement_id: None }
    }

    /// The ladder's part of the crossing, once the ticket is carried.
    pub fn climb(&self) -> EngageSpec {
        self.ladder.engage_spec().expect("the ladder is declarative")
    }

    pub fn with_placement(mut self, id: &str) -> ParamayaDormitoryTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for ParamayaDormitoryTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.ladder.is_entry(x, y)
    }

    fn entries(&self) -> Vec<Point> {
        self.ladder.entries()
    }

    fn scenery_anchor(&self) -> Option<Point> {
        self.ladder.scenery_anchor()
    }

    fn destination_from(&self, from: Point) -> Point {
        self.ladder.destination_from(from)
    }

    fn prereq(&self) -> Prereq {
        GATE.clone()
    }

    fn fares(&self) -> Vec<Fare> {
        FARE.clone()
    }

    fn cost(&self) -> i32 {
        TALK_COST + self.ladder.cost()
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
}
