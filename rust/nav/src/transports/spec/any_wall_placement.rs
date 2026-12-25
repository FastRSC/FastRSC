//! `openrsc.nav.transports.spec.AnyWallPlacement`.

use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::rows::{self, OptionKind, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use super::wall_crossing;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::wall_crossings;
use crate::transports::wall_object_transport::WallObjectTransport;

/// Every placement of a wall object, fired from its flanks as [`wall_crossing::wall_teleport`] fires one, landing on
/// one fixed tile: a handler that matches the wall by its id alone. A placement a
/// [`wall_crossing::WallCrossing`] row of [`wall_crossings`] states is left to that row.
#[derive(Clone, Debug)]
pub struct AnyWallPlacement {
    pub boundary_id: i32,
    pub to: Point,
    pub gate: Prereq,
    pub cost: i32,
    pub note: Option<String>,
}

pub fn any_wall(boundary_id: i32, to: Point, cost: i32, options: &[RowOption]) -> Spec {
    rows::allow_only("an any-placement wall", options, &[OptionKind::When, OptionKind::CanKillAt, OptionKind::Note]);
    Arc::new(AnyWallPlacement { boundary_id, to, gate: rows::gate_of(options), cost, note: rows::note_of(options) })
}

impl TransportSpec for AnyWallPlacement {
    fn named_by_placement(&self) -> bool {
        true
    }

    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let mut out: Vec<Box<dyn Transport>> = Vec::new();
        for loc in env.boundary_locs() {
            let x = loc.pos.x;
            let z = loc.pos.y;
            if loc.id != self.boundary_id || wall_crossings::states_wall(self.boundary_id, x, z) {
                continue;
            }
            out.push(Box::new(
                WallObjectTransport::new(
                    self.boundary_id,
                    x,
                    z,
                    wall_crossing::flanks(x, z, loc.direction),
                    self.to.x,
                    self.to.y,
                    self.gate.clone(),
                    self.cost,
                    self.note.clone(),
                )
                .with_placement(id)
                .with_walkable_entries(env.collision_map()),
            ));
        }
        out
    }
}
