//! `openrsc.nav.transports.spec.AnyPlacement`.

use std::collections::HashSet;
use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::rows::{self, OptionKind, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::prereq::Prereq;
use crate::transport::{self, Transport};
use crate::transports::scripted_ladder_transport::ScriptedLadderTransport;

/// Every placement of a scenery object, landing on one fixed tile: a handler that matches the object by its id
/// alone. Each entry tile is its own transport, engaging the placement it was derived from; a tile beside two
/// placements serves the first.
///
/// `excepted` keeps the order the tiles were first given in.
#[derive(Clone, Debug)]
pub struct AnyPlacement {
    pub object_id: i32,
    pub to: Point,
    pub gate: Prereq,
    pub cost: i32,
    pub note: Option<String>,
    pub excepted: Vec<Point>,
}

pub fn any_placement(object_id: i32, to: Point, cost: i32, options: &[RowOption]) -> AnyPlacement {
    rows::allow_only(
        "an any-placement crossing",
        options,
        &[OptionKind::When, OptionKind::CanKillAt, OptionKind::Note],
    );
    AnyPlacement {
        object_id,
        to,
        gate: rows::gate_of(options),
        cost,
        note: rows::note_of(options),
        excepted: Vec::new(),
    }
}

impl AnyPlacement {
    /// As `EveryPlacement::except`: these placements left out, each one the world must place.
    pub fn except(&self, tiles: &[Point]) -> AnyPlacement {
        let mut out = self.excepted.clone();
        for &t in tiles {
            if !out.contains(&t) {
                out.push(t);
            }
        }
        AnyPlacement { excepted: out, ..self.clone() }
    }
}

impl From<AnyPlacement> for Spec {
    fn from(spec: AnyPlacement) -> Spec {
        Arc::new(spec)
    }
}

/// Java's `Set.toString()`.
fn java_set(ps: &[Point]) -> String {
    let parts: Vec<String> = ps.iter().map(Point::to_string).collect();
    format!("[{}]", parts.join(", "))
}

impl TransportSpec for AnyPlacement {
    fn named_by_placement(&self) -> bool {
        true
    }

    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let mut seen: HashSet<Point> = HashSet::new();
        let mut placed: HashSet<Point> = HashSet::new();
        let mut out: Vec<Box<dyn Transport>> = Vec::new();
        for loc in env.scenery_locs() {
            if loc.id != self.object_id {
                continue;
            }
            let at = Point::of(loc.pos.x, loc.pos.y);
            placed.insert(at);
            if self.excepted.contains(&at) {
                continue;
            }
            let entries = match env.object_defs().get(self.object_id) {
                None => transport::enumerate_entries(env.collision_map(), loc.pos.x, loc.pos.y),
                Some(def) => transport::entries_for(
                    env.collision_map(),
                    loc.pos.x,
                    loc.pos.y,
                    def.width,
                    def.height,
                    loc.direction,
                ),
            };
            for e in entries {
                if !seen.insert(e) {
                    continue;
                }
                let mut t = ScriptedLadderTransport::new(
                    self.object_id,
                    loc.pos.x,
                    loc.pos.y,
                    self.to.x,
                    self.to.y,
                    self.gate.clone(),
                    self.cost,
                    vec![e],
                );
                t.with_note(self.note.clone());
                t.with_placement(id);
                out.push(Box::new(t));
            }
        }
        if !placed.is_empty() && !self.excepted.iter().all(|e| placed.contains(e)) {
            panic!("{id}: excepts a tile that places no {}: {}", self.object_id, java_set(&self.excepted));
        }
        out
    }
}
