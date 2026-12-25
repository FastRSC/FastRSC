//! `openrsc.nav.transports.NightshadePickupTransport`.

use std::sync::LazyLock;

use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::engage_spec::{BespokeScript, EngageSpec};

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::NIGHTSHADE_PICKUP));

pub const NIGHTSHADE: i32 = item_id::NIGHTSHADE;

/// The spawn in the cave the scenery 970 entrances lead to.
pub const NORTH_SPAWN: Point = Point::of(650, 3560);

/// The spawn in the cave the scenery 975 entrance leads to.
pub const SOUTH_SPAWN: Point = Point::of(650, 3592);

/// Where the guard lands whoever hands him a nightshade.
pub const ENCLAVE: Point = Point::of(647, 3644);

/// A spawn's 45-second respawn, in deci-ticks: what each taker ahead adds to the wait.
pub const RESPAWN_COST: i32 = 700;

/// Half a respawn, the wait at a spawn nobody else is taking from.
pub const WAIT_COST: i32 = RESPAWN_COST / 2;

const NORTH_ONWARD: i32 = 1520;
const SOUTH_ONWARD: i32 = 1540;

/// The wait, the walk from the north spawn out of its cave to the guard, and his crossing.
pub const NORTH_COST: i32 = WAIT_COST + NORTH_ONWARD;

/// The wait, the walk from the south spawn out of its cave to the guard, and his crossing.
pub const SOUTH_COST: i32 = WAIT_COST + SOUTH_ONWARD;

/// A way into the Ogre Enclave: take a nightshade off its spawn in a Skavid cave, played by a hand-written script,
/// and hand it to the guard. It needs room for the nightshade and spends none carried: the one it picks up is the
/// guard's. The transport never moves the player itself: once a nightshade is carried the guard's own crossing is
/// eligible, and the next plan walks out of the cave to him. Its destination is where the guard lands the player, one
/// transport per spawn.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/watchtower/WatchTowerMechanism.java#L308>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/conf/server/defs/locs/GroundItems.json>.
#[derive(Debug)]
pub struct NightshadePickupTransport {
    spawn: Point,
    cost: i32,
    placement_id: Option<String>,
    name: String,
}

impl NightshadePickupTransport {
    pub fn new(spawn: Point, cost: i32) -> NightshadePickupTransport {
        NightshadePickupTransport { spawn, cost, placement_id: None, name: String::new() }
    }

    /// The tile the nightshade respawns on.
    pub fn spawn(&self) -> Point {
        self.spawn
    }

    pub fn with_placement(mut self, id: &str) -> NightshadePickupTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for NightshadePickupTransport {
    fn prereq(&self) -> Prereq {
        Prereq::all(&[
            Prereq::fact(Fact::quest_complete(QuestId::WATCHTOWER.id())),
            Prereq::fact(Fact::room_for(NIGHTSHADE, 1)),
        ])
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.spawn.x == x && self.spawn.y == y
    }

    fn entries(&self) -> Vec<Point> {
        vec![self.spawn]
    }

    fn destination_from(&self, _from: Point) -> Point {
        ENCLAVE
    }

    fn cost(&self) -> i32 {
        self.cost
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
        Some("takes a nightshade off its spawn for the enclave guard".to_string())
    }
}
