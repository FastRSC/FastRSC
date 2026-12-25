//! `openrsc.nav.transports.UndergroundPassOldBridgeTransport`.

use std::sync::LazyLock;

use fastrsc_account_data::container::Inventory;
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::{item_id, npc_id, scenery_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::kit;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{BespokeScript, EngageSpec};
use crate::transports::spec::rows::level;

pub static ENGAGE: LazyLock<EngageSpec> =
    LazyLock::new(|| EngageSpec::bespoke(BespokeScript::UNDERGROUND_PASS_OLD_BRIDGE));

/// The lit arrows one crossing makes: a shot and two retries.
pub const LIT_ARROWS: i32 = 3;

/// The free inventory slots the arrow chain needs at its peak, from none of it carried: the next cloth beside the
/// stack of lit arrows.
pub const PEAK_ROOM: i32 = 2;

pub const BRIDGE_ID: i32 = 726;
/// The lowered bridge, on the same tile for 10 seconds after a hit.
pub const BRIDGE_DOWN_ID: i32 = 727;

pub const BRIDGE: Point = Point::of(704, 3417);
/// The tile the script shoots from; the shot has effect only from `y == 3417` or `x >= 701`.
pub const LEDGE: Point = Point::of(703, 3417);

pub const LANDING: Point = Point::of(709, 3420);
const FLOOR: Point = Point::of(702, 3421);

pub const FIRE_ID: i32 = scenery_id::FIRE;
pub const FIRE: Point = Point::of(701, 3420);
pub const KOFTIK_ID: i32 = npc_id::KOFTIK_CAVE1;
/// The answer to Koftik's menu at quest stage 2; at later stages he gives the cloth without one.
pub const KOFTIK_ANSWER: &str = "not to worry";

const LIT: i32 = item_id::LIT_ARROW;
const WRAPPED: i32 = item_id::ARROW;
const CLOTH: i32 = item_id::DAMP_CLOTH;

static CROSSES: LazyLock<Prereq> = LazyLock::new(|| {
    let arrows: Vec<Prereq> =
        kit::ARROWS.iter().map(|&a| Prereq::fact(Fact::carried_at_least(a, LIT_ARROWS))).collect();
    Prereq::all(&[
        level(Skill::RANGED, 25),
        kit::BOW_GATE(),
        Prereq::fact(Fact::quest_at_least(QuestId::UNDERGROUND_PASS.id(), 2)),
        // The server wraps any item whose name contains "arrows", which every kind's does.
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L31
        Prereq::named("three arrows of one kind", Prereq::any(&arrows)),
        Prereq::fact(Fact::room_for(CLOTH, PEAK_ROOM)),
    ])
});

const COST: i32 = 560;

static FARES: LazyLock<Vec<Fare>> = LazyLock::new(clauses);

/// The Underground Pass old bridge, brought down with a lit arrow, as one crossing from Koftik's floor to the far
/// side, played by a hand-written script. Its fare is [`LIT_ARROWS`] plain arrows of one kind, the first of
/// [`kit::ARROWS`] carried that many of, else the first carried and owned that many of, else the first owned that many
/// of, each made into a lit arrow one at a time: Koftik gives a damp cloth only while none is carried, the cloth
/// wrapped round an arrow makes one wrapped arrow, and the fire lights it. The shot needs a bow, current Ranged 25 and
/// the [`LEDGE`] tile; it spends the lit arrow and misses one time in five, whatever the level. A hit lowers the
/// bridge for 10 seconds and moves the player across.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassKoftik.java#L155>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L42>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java#L67>.
#[derive(Debug, Default)]
pub struct UndergroundPassOldBridgeTransport {
    name: String,
    placement_id: Option<String>,
}

/// The crossing as declared by constant `id`, or none when the world has no old bridge.
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let placed = env.scenery_locs().iter().any(|l| l.id == BRIDGE_ID && l.pos.x == BRIDGE.x && l.pos.y == BRIDGE.y);
    if !placed {
        return Vec::new();
    }
    vec![Box::new(UndergroundPassOldBridgeTransport::default().with_placement(id))]
}

/// The free slots the chain still needs from `pack` part-way through it: 0 once three arrows are lit, or once some
/// are lit and a cloth or wrapped arrow is carried; else 1 once any link of the chain is carried; else [`PEAK_ROOM`].
pub fn room_wanted(pack: &dyn Inventory) -> i32 {
    let lit = pack.count(LIT);
    let link = pack.count(WRAPPED) > 0 || pack.count(CLOTH) > 0;
    if lit >= i64::from(LIT_ARROWS) || (lit > 0 && link) {
        return 0;
    }
    if lit > 0 || link { 1 } else { PEAK_ROOM }
}

// Three of the first kind at the first tier any kind reaches: carried, then carried and owned (a stop draws the
// rest), then owned. Each tier holds wherever the one before it does, so a clause need only rule out the tier before
// for every kind, and its own for the kinds ahead.
fn clauses() -> Vec<Fare> {
    let mut out = Vec::with_capacity(3 * kit::ARROWS.len());
    for tier in 0..3 {
        let mut when: Vec<Prereq> = Vec::new();
        if tier > 0 {
            for &arrows in kit::ARROWS {
                when.push(not_at(tier - 1, arrows));
            }
        }
        for &arrows in kit::ARROWS {
            let mut clause = when.clone();
            clause.push(at(tier, arrows));
            out.push(Fare::new(Prereq::all(&clause), Consumed::new(arrows, i64::from(LIT_ARROWS))));
            when.push(not_at(tier, arrows));
        }
    }
    out
}

fn at(tier: i32, arrows: i32) -> Prereq {
    match tier {
        0 => Prereq::fact(Fact::carried_at_least(arrows, LIT_ARROWS)),
        1 => Prereq::all(&[
            Prereq::fact(Fact::carried_at_least(arrows, 1)),
            Prereq::fact(Fact::owned_at_least(arrows, LIT_ARROWS)),
        ]),
        _ => Prereq::fact(Fact::owned_at_least(arrows, LIT_ARROWS)),
    }
}

fn not_at(tier: i32, arrows: i32) -> Prereq {
    match tier {
        0 => Prereq::not_fact(Fact::carried_at_least(arrows, LIT_ARROWS)),
        1 => Prereq::any(&[
            Prereq::not_fact(Fact::carried_at_least(arrows, 1)),
            Prereq::not_fact(Fact::owned_at_least(arrows, LIT_ARROWS)),
        ]),
        _ => Prereq::not_fact(Fact::owned_at_least(arrows, LIT_ARROWS)),
    }
}

/// Whether `account` holds a crossing's fare: a chain already under way, or [`LIT_ARROWS`] arrows of one kind,
/// carried or banked.
pub fn fare_owned(account: &dyn AccountFacts) -> bool {
    let pack = account.inventory();
    if pack.count(LIT) > 0 || pack.count(WRAPPED) > 0 || pack.count(CLOTH) > 0 {
        return true;
    }
    for &a in kit::ARROWS {
        if pack.count(a) + account.bank().count(a) >= i64::from(LIT_ARROWS) {
            return true;
        }
    }
    false
}

impl UndergroundPassOldBridgeTransport {
    pub fn with_placement(mut self, id: &str) -> UndergroundPassOldBridgeTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for UndergroundPassOldBridgeTransport {
    fn prereq(&self) -> Prereq {
        CROSSES.clone()
    }

    fn fares(&self) -> Vec<Fare> {
        FARES.clone()
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == FLOOR.x && y == FLOOR.y
    }

    fn entries(&self) -> Vec<Point> {
        vec![FLOOR]
    }

    fn destination_from(&self, _from: Point) -> Point {
        LANDING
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
