//! `openrsc.nav.transports.ShantayPassTransport`.

use std::sync::LazyLock;

use fastrsc_game_data::data::{item_id, npc_id, scenery_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{BespokeScript, EngageSpec};
use crate::transports::spec::rows::{answers, click_at, from, pays, to};
use crate::transports::spec::scenery_crossing::scenery_menu;

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::SHANTAY_PASS));

pub const STONE_GATE_ID: i32 = scenery_id::STONE_GATE;
pub const SHANTAY_PASS_ITEM_ID: i32 = item_id::SHANTAY_DESERT_PASS;
pub const COINS_ITEM_ID: i32 = item_id::COINS;
pub const SHANTAY_NPC_ID: i32 = npc_id::SHANTAY;
pub const ASSISTANT_NPC_ID: i32 = npc_id::ASSISTANT;

/// The pass's price in coins with the shop at full stock: 120% of its base 5. The price rises as the stock runs down.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/alkharid/ShantayPassNpcs.java#L39>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/Shop.java#L220>.
pub const PASS_BUY_COST: i32 = 6;

static FARE: LazyLock<Vec<Fare>> =
    LazyLock::new(|| vec![Fare::always(Consumed::new(item_id::COINS, i64::from(PASS_BUY_COST)))]);

static PASS_FARE: LazyLock<Vec<Fare>> =
    LazyLock::new(|| vec![Fare::always(Consumed::new(item_id::SHANTAY_DESERT_PASS, 1))]);

pub const GATE_X: i32 = 62;

pub const GATE_Y: i32 = 733;

const ENTRY_X: [i32; 2] = [GATE_X, GATE_X + 1];

pub const ENTRY_Y: i32 = GATE_Y - 1;

pub const DEST_X: i32 = 62;

pub const DEST_Y: i32 = 735;

pub const BUY_COST: i32 = 540;

/// The gate alone: the poster's six lines three ticks apart (18 ticks), its menu, then the guard's line, the
/// player's and the disclaimer's two, about 33 ticks the first time (about 15 once the disclaimer is carried, the
/// poster's two lines instead).
pub const GATE_COST: i32 = 330;

/// The Shantay Pass stone gate into the desert, in two arms. `#buy`, paid in coins alone and played by a hand-written
/// script: buy one desert pass from Shantay or his assistant, then click the gate from the north and answer its
/// poster, after which the guard takes the pass and moves the player through; the pass is bought and spent inside the
/// crossing. `#pass`, declared as data for a walker to take: the gate alone, for one who carries a pass already, who
/// spends it. Southbound is
/// [`ShantayPassReturnTransport`](crate::transports::shantay_pass_return_transport::ShantayPassReturnTransport).
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/alkharid/ShantayPassNpcs.java#L533>.
#[derive(Debug)]
pub struct ShantayPassTransport {
    placement_id: Option<String>,
    gate: EngageSpec,
    /// The `#pass` arm: the gate alone, the pass carried.
    carried: bool,
    name: String,
}

/// The crossing as declared by constant `id`.
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let row = scenery_menu(
        STONE_GATE_ID,
        from(ENTRY_X[0], ENTRY_Y),
        to(DEST_X, DEST_Y),
        BUY_COST,
        &[pays(SHANTAY_PASS_ITEM_ID, 1), answers(&["yeah"]), click_at(GATE_X, GATE_Y)],
    )
    .expand(env, id)
    .swap_remove(0);
    let gate = row.engage_spec().expect("the gate's row is declarative");
    vec![
        Box::new(ShantayPassTransport::new(gate.clone(), false).with_placement(id)),
        Box::new(ShantayPassTransport::new(gate, true).with_placement(id)),
    ]
}

impl ShantayPassTransport {
    fn new(gate: EngageSpec, carried: bool) -> ShantayPassTransport {
        ShantayPassTransport { placement_id: None, gate, carried, name: String::new() }
    }

    /// The gate's part of the crossing, once the pass is carried: click the gate and answer the poster.
    pub fn gate(&self) -> &EngageSpec {
        &self.gate
    }

    pub fn with_placement(mut self, id: &str) -> ShantayPassTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for ShantayPassTransport {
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
        if self.carried {
            return Prereq::fact(Fact::carried_at_least(SHANTAY_PASS_ITEM_ID, 1));
        }
        // The shop refuses a buy the pack has no room for before it takes the coins:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/InterfaceShopHandler.java#L217
        Prereq::all(&[
            Prereq::fact(Fact::carried_at_least(COINS_ITEM_ID, PASS_BUY_COST)),
            Prereq::fact(Fact::room_for(SHANTAY_PASS_ITEM_ID, 1)),
        ])
    }

    fn fares(&self) -> Vec<Fare> {
        if self.carried { PASS_FARE.clone() } else { FARE.clone() }
    }

    fn cost(&self) -> i32 {
        if self.carried { GATE_COST } else { BUY_COST }
    }

    fn arm(&self) -> Option<String> {
        Some((if self.carried { "pass" } else { "buy" }).to_string())
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(if self.carried { self.gate.clone() } else { ENGAGE.clone() })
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
