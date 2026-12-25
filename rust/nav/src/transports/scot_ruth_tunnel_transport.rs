//! `openrsc.nav.transports.ScotRuthTunnelTransport`.

use std::sync::LazyLock;

use fastrsc_game_data::data::{item_id, npc_id};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport, entries_for, enumerate_entries};
use crate::transports::engage_spec::{BespokeScript, EngageSpec};
use crate::transports::spec::rows::carrying;

pub static ENGAGE: LazyLock<EngageSpec> = LazyLock::new(|| EngageSpec::bespoke(BespokeScript::SCOT_RUTH_TUNNEL));

pub const TUNNEL_ID: i32 = 1241;

pub const KEY: &str = "scotruth_to_chaos_altar";

pub const PRICE: i32 = 200_000;

static FARE: LazyLock<Vec<Fare>> =
    LazyLock::new(|| vec![Fare::always(Consumed::new(item_id::COINS, i64::from(PRICE)))]);

pub const SCOT_RUTH_NPC_ID: i32 = npc_id::SCOTRUTH;

pub const LAND_X: i32 = 331;

pub const LAND_Y: i32 = 213;

const COST: i32 = 350;

static GATE: LazyLock<Prereq> =
    LazyLock::new(|| Prereq::all(&[Prereq::not_fact(Fact::cache_bool(KEY, true)), carrying(item_id::COINS, PRICE)]));

/// Scot Ruth's tunnel to the chaos altar for a player who has not yet bought its use, played by a hand-written
/// script: pay Scot Ruth [`PRICE`] coins, then enter the tunnel. The tunnel lets through only a player whose cache
/// holds [`KEY`], which the purchase sets for good; a player who holds it takes the plain tunnel row of
/// [`SceneryCrossings`](crate::transports::scenery_crossings::SceneryCrossings) instead, so the two gates exclude each
/// other.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/custom/npcs/ScotRuth.java#L33>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/RandomObjects.java#L131>.
#[derive(Debug)]
pub struct ScotRuthTunnelTransport {
    name: String,
    placement_id: Option<String>,
    tunnel_x: i32,
    tunnel_y: i32,
    entries: Vec<Point>,
    cost: i32,
}

/// The crossing in `env`, fired from the tunnel's reach tiles; none when it is not placed.
pub fn for_world(env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
    let def = env.object_defs().get(TUNNEL_ID);
    if let Some(loc) = env.scenery_locs().iter().find(|loc| loc.id == TUNNEL_ID) {
        let entries = match def {
            None => enumerate_entries(env.collision_map(), loc.pos.x, loc.pos.y),
            Some(def) => entries_for(env.collision_map(), loc.pos.x, loc.pos.y, def.width, def.height, loc.direction),
        };
        if entries.is_empty() {
            return Vec::new();
        }
        return vec![Box::new(ScotRuthTunnelTransport::new(loc.pos.x, loc.pos.y, entries, COST).with_placement(id))];
    }
    Vec::new()
}

impl ScotRuthTunnelTransport {
    pub(crate) fn new(tunnel_x: i32, tunnel_y: i32, entries: Vec<Point>, cost: i32) -> ScotRuthTunnelTransport {
        ScotRuthTunnelTransport { name: String::new(), placement_id: None, tunnel_x, tunnel_y, entries, cost }
    }

    /// The tunnel's anchor tile.
    pub fn tunnel_x(&self) -> i32 {
        self.tunnel_x
    }

    pub fn tunnel_y(&self) -> i32 {
        self.tunnel_y
    }

    pub fn with_placement(mut self, id: &str) -> ScotRuthTunnelTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for ScotRuthTunnelTransport {
    fn prereq(&self) -> Prereq {
        GATE.clone()
    }

    fn fares(&self) -> Vec<Fare> {
        FARE.clone()
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.iter().any(|e| e.x == x && e.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(LAND_X, LAND_Y)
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
