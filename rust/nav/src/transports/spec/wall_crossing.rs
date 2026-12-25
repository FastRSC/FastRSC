//! `openrsc.nav.transports.spec.WallCrossing`.

use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::rows::{self, OptionKind, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::wall_object_transport::WallObjectTransport;

/// Operate one wall object from stated tiles and be moved to a fixed tile: a portal, a magic door, a railing squeezed
/// through. When every stated tile is blocked, as a diagonal wall's own tile is, the wall's walkable neighbours are
/// used instead.
#[derive(Clone, Debug)]
pub struct WallCrossing {
    pub boundary_id: i32,
    pub x: i32,
    pub z: i32,
    pub from: Vec<Point>,
    pub to: Point,
    pub gate: Prereq,
    pub cost: i32,
    pub note: Option<String>,
}

const ALLOWED: &[OptionKind] = &[OptionKind::When, OptionKind::CanKillAt, OptionKind::Note];

/// Fired from the one tile `from`.
pub fn wall(boundary_id: i32, x: i32, z: i32, from: Point, to: Point, cost: i32, options: &[RowOption]) -> Spec {
    wall_from_tiles(boundary_id, x, z, &[from], to, cost, options)
}

/// Java's `wall(boundaryId, x, z, List<Point> from, to, cost, options)`: fired from any of `from`.
#[allow(clippy::too_many_arguments)]
pub fn wall_from_tiles(
    boundary_id: i32,
    x: i32,
    z: i32,
    from: &[Point],
    to: Point,
    cost: i32,
    options: &[RowOption],
) -> Spec {
    rows::allow_only("a wall teleport", options, ALLOWED);
    Arc::new(WallCrossing {
        boundary_id,
        x,
        z,
        from: from.to_vec(),
        to,
        gate: rows::gate_of(options),
        cost,
        note: rows::note_of(options),
    })
}

/// An ungated wall fired from either flank: for `dir` 0 or 1 the tiles either side of the edge, for a diagonal its
/// own tile.
pub fn wall_teleport(boundary_id: i32, x: i32, z: i32, dir: i32, to: Point) -> Spec {
    Arc::new(WallCrossing {
        boundary_id,
        x,
        z,
        from: flanks(x, z, dir),
        to,
        gate: Prereq::always(),
        cost: TELEPORT_COST,
        note: None,
    })
}

pub(crate) const TELEPORT_COST: i32 = 10;

pub(crate) fn flanks(x: i32, z: i32, dir: i32) -> Vec<Point> {
    match dir {
        0 => vec![Point::of(x, z - 1), Point::of(x, z)],
        1 => vec![Point::of(x - 1, z), Point::of(x, z)],
        _ => vec![Point::of(x, z)],
    }
}

impl TransportSpec for WallCrossing {
    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        vec![Box::new(
            WallObjectTransport::new(
                self.boundary_id,
                self.x,
                self.z,
                self.from.clone(),
                self.to.x,
                self.to.y,
                self.gate.clone(),
                self.cost,
                self.note.clone(),
            )
            .with_placement(id)
            .with_walkable_entries(env.collision_map()),
        )]
    }
}
