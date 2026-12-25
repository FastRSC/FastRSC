//! `openrsc.nav.transports.spec.ScriptedClimb`.

use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::every_placement::{self, EveryPlacement, Placed};
use super::rows::{self, OptionKind, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::prereq::Prereq;
use crate::transport::{self, Transport};
use crate::transports::ladder_transport;
use crate::transports::scripted_ladder_transport::ScriptedLadderTransport;

/// A climb's cost, in the planner's units of 10 per walked tile.
pub const COST: i32 = 30;

/// A ladder, staircase or portal on one tile whose handler scripts it apart from the default climb: a fixed landing,
/// a gate, or a conversation first. Fired from the tiles its footprint is reached from; a world that does not place
/// the object there gets nothing.
#[derive(Clone, Debug)]
pub struct ScriptedClimb {
    pub object_id: i32,
    pub x: i32,
    pub z: i32,
    pub to: Point,
    pub column: bool,
    pub up: bool,
    pub gate: Prereq,
    pub answers: Vec<Vec<String>>,
    pub note: Option<String>,
    pub cost: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Placement {
    pub object_id: i32,
    pub x: i32,
    pub z: i32,
}

const ALLOWED: &[OptionKind] =
    &[OptionKind::When, OptionKind::CanKillAt, OptionKind::Answers, OptionKind::Note, OptionKind::Costs];

impl ScriptedClimb {
    pub fn placement(&self) -> Placement {
        Placement { object_id: self.object_id, x: self.x, z: self.z }
    }
}

pub fn ladder(object_id: i32, x: i32, z: i32, to: Point, options: &[RowOption]) -> Spec {
    rows::allow_only("a scripted climb", options, ALLOWED);
    Arc::new(ScriptedClimb {
        object_id,
        x,
        z,
        to,
        column: false,
        up: false,
        gate: rows::gate_of(options),
        answers: rows::answers_of(options),
        note: rows::note_of(options),
        cost: cost_of(options),
    })
}

/// [`ladder`] at every placement of `object_id`, for a handler that matches the id alone.
pub fn anywhere(object_id: i32, to: Point, options: &[RowOption]) -> EveryPlacement {
    let options = options.to_vec();
    every_placement::every_scenery(object_id, move |p: &Placed| vec![ladder(object_id, p.x, p.z, to, &options)])
}

/// A scripted climb that lands as the default climb does, in the player's own column one floor `up` or down, once
/// its gate or conversation is passed.
pub fn column_ladder(object_id: i32, x: i32, z: i32, up: bool, options: &[RowOption]) -> Spec {
    rows::allow_only("a scripted climb", options, ALLOWED);
    Arc::new(ScriptedClimb {
        object_id,
        x,
        z,
        to: Point::of(x, ladder_transport::new_y(z, up)),
        column: true,
        up,
        gate: rows::gate_of(options),
        answers: rows::answers_of(options),
        note: rows::note_of(options),
        cost: cost_of(options),
    })
}

fn cost_of(options: &[RowOption]) -> i32 {
    match rows::find(OptionKind::Costs, options) {
        Some(RowOption::Costs(c)) => *c,
        _ => COST,
    }
}

impl TransportSpec for ScriptedClimb {
    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let Some(placed) = env
            .scenery_locs()
            .iter()
            .find(|loc| loc.id == self.object_id && loc.pos.x == self.x && loc.pos.y == self.z)
        else {
            return Vec::new();
        };
        let def = env.object_defs().get(self.object_id);
        let w = def.map_or(1, |d| d.width);
        let h = def.map_or(1, |d| d.height);
        let entries = transport::entries_for(env.collision_map(), self.x, self.z, w, h, placed.direction);
        if entries.is_empty() {
            return Vec::new();
        }
        let mut t = ScriptedLadderTransport::new(
            self.object_id,
            self.x,
            self.z,
            self.to.x,
            self.to.y,
            self.gate.clone(),
            self.cost,
            entries,
        );
        t.with_note(self.note.clone());
        t.with_placement(id);
        if self.column {
            t.coord_preserving(self.up);
        }
        if !self.answers.is_empty() {
            t.with_dialog(self.answers.clone());
        }
        vec![Box::new(t)]
    }
}
