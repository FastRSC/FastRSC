//! `openrsc.nav.transports.spec.ItemUse`.

use std::sync::Arc;

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Transport};
use crate::transports::item_command_transport::ItemCommandTransport;

/// A use's cost, in the planner's units of 10 per walked tile.
pub const COST: i32 = 10;

/// Use an inventory item while standing in one of the `from` areas, and be moved to `to`: an item whose handler works
/// only in certain places. Fired from every tile of those areas that can be stood on, unless
/// `include_blocked_landings`. `when` is the gate beyond carrying it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemUse {
    pub item_id: i32,
    pub from: Vec<Rect>,
    pub to: Point,
    pub cost: i32,
    pub when: Prereq,
    pub consumed: bool,
    pub include_blocked_landings: bool,
}

/// Java's `use`, a Rust keyword.
pub fn use_(item_id: i32, from: Vec<Rect>, to: Point, when: Prereq) -> Spec {
    Arc::new(ItemUse { item_id, from, to, cost: COST, when, consumed: false, include_blocked_landings: false })
}

/// As [`use_`], spending the item, and fired from blocked tiles of `from` too: tiles the server teleports players onto
/// although nobody can walk there.
pub fn consume_from_landings(item_id: i32, from: Vec<Rect>, to: Point, when: Prereq) -> Spec {
    Arc::new(ItemUse { item_id, from, to, cost: COST, when, consumed: true, include_blocked_landings: true })
}

impl TransportSpec for ItemUse {
    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let map = env.collision_map();
        let mut entries = Vec::new();
        for r in &self.from {
            for x in r.min_x..=r.max_x {
                for z in r.min_y..=r.max_y {
                    if map.in_bounds(x, z) && (self.include_blocked_landings || !map.fully_blocked(x, z)) {
                        entries.push(Point::of(x, z));
                    }
                }
            }
        }
        if entries.is_empty() {
            return Vec::new();
        }
        let carried = Prereq::fact(Fact::carried_at_least(self.item_id, 1));
        let gate = if self.when.is_always() { carried } else { Prereq::all(&[self.when.clone(), carried]) };
        let consumes = if self.consumed { vec![Consumed::new(self.item_id, 1)] } else { Vec::new() };
        vec![Box::new(
            ItemCommandTransport::spending_at(self.item_id, entries, self.to, self.cost, gate, Vec::new(), &consumes)
                .with_placement(id),
        )]
    }
}
