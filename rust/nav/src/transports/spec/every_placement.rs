//! `openrsc.nav.transports.spec.EveryPlacement`.

use std::fmt;
use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::{Spec, TransportSpec};
use crate::transport::Transport;
use crate::transports::engage_spec::Target;

/// One placement: the object, its tile and its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Placed {
    pub object_id: i32,
    pub x: i32,
    pub z: i32,
    pub dir: i32,
}

impl Placed {
    pub fn at(&self) -> Point {
        Point::of(self.x, self.z)
    }

    pub fn plus(&self, dx: i32, dz: i32) -> Point {
        Point::of(self.x + dx, self.z + dz)
    }

    /// Where the server's gate handler puts a player on `from` who opens this scenery gate. Panics for a facing it
    /// moves nobody through.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1819>.
    pub fn do_gate_landing(&self, from: Point) -> Point {
        match self.dir {
            0 => {
                if from.x >= self.x {
                    Point::of(self.x - 1, self.z)
                } else {
                    self.at()
                }
            }
            2 => {
                if from.y <= self.z {
                    Point::of(self.x, self.z + 1)
                } else {
                    self.at()
                }
            }
            4 => {
                if from.x > self.x {
                    self.at()
                } else {
                    Point::of(self.x + 1, self.z)
                }
            }
            6 => {
                if from.y >= self.z {
                    Point::of(self.x, self.z - 1)
                } else {
                    self.at()
                }
            }
            _ => panic!("doGate moves nobody through {} @{} facing {}", self.object_id, self.at(), self.dir),
        }
    }
}

/// The crossings of one placement; any number, each engaging that placement.
pub type Row = Arc<dyn Fn(&Placed) -> Vec<Spec> + Send + Sync>;

/// The crossings a handler that matches an object by its id alone makes of every placement of that id the world
/// loads: `row` gives them as a function of the placement, with any landing the handler computes from the object or
/// the player written against it. Its transports are named by placement, and each must engage the placement it was
/// made for, or expansion panics.
///
/// [`EveryPlacement::facing`] and [`EveryPlacement::written_for`] state the facings or placements a row was written
/// for; any other placement then panics, rather than becoming a crossing nobody checked.
///
/// Java's sets are lists here, in the order they were given, without duplicates.
#[derive(Clone)]
pub struct EveryPlacement {
    pub boundary: bool,
    pub object_id: i32,
    pub row: Row,
    pub excepted: Vec<Point>,
    pub facings: Vec<i32>,
    pub written_for: Vec<Point>,
}

impl fmt::Debug for EveryPlacement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EveryPlacement")
            .field("boundary", &self.boundary)
            .field("object_id", &self.object_id)
            .field("excepted", &self.excepted)
            .field("facings", &self.facings)
            .field("written_for", &self.written_for)
            .finish_non_exhaustive()
    }
}

impl From<EveryPlacement> for Spec {
    fn from(every: EveryPlacement) -> Spec {
        Arc::new(every)
    }
}

pub fn every_scenery(object_id: i32, row: impl Fn(&Placed) -> Vec<Spec> + Send + Sync + 'static) -> EveryPlacement {
    EveryPlacement {
        boundary: false,
        object_id,
        row: Arc::new(row),
        excepted: Vec::new(),
        facings: Vec::new(),
        written_for: Vec::new(),
    }
}

pub fn every_boundary(boundary_id: i32, row: impl Fn(&Placed) -> Vec<Spec> + Send + Sync + 'static) -> EveryPlacement {
    EveryPlacement {
        boundary: true,
        object_id: boundary_id,
        row: Arc::new(row),
        excepted: Vec::new(),
        facings: Vec::new(),
        written_for: Vec::new(),
    }
}

fn distinct<T: Copy + PartialEq>(items: &[T]) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(items.len());
    for &i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// Java's `Set.toString()`: `[a, b]`.
fn java_list<T: fmt::Display>(items: &[T]) -> String {
    let parts: Vec<String> = items.iter().map(T::to_string).collect();
    format!("[{}]", parts.join(", "))
}

impl EveryPlacement {
    /// These placements left out: one the handler special-cases by its coordinates, declared by a constant of its own,
    /// or one the server deletes at runtime by spawning another object onto its tile. Expansion panics when an
    /// excepted tile places no such object in a world that places it elsewhere.
    ///
    /// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/world/World.java#L494>.
    pub fn except(&self, tiles: &[Point]) -> EveryPlacement {
        let mut out = self.excepted.clone();
        out.extend_from_slice(tiles);
        EveryPlacement { excepted: distinct(&out), ..self.clone() }
    }

    /// Only placements facing one of `dirs`; any other panics at expansion.
    pub fn facing(&self, dirs: &[i32]) -> EveryPlacement {
        EveryPlacement { facings: distinct(dirs), ..self.clone() }
    }

    /// Only the placements on `tiles`; any other panics at expansion.
    pub fn written_for(&self, tiles: &[Point]) -> EveryPlacement {
        EveryPlacement { written_for: distinct(tiles), ..self.clone() }
    }

    fn expand_at(&self, env: &ServerData, id: &str, p: &Placed, out: &mut Vec<Box<dyn Transport>>) {
        if self.excepted.contains(&p.at()) {
            return;
        }
        if !self.facings.is_empty() && !self.facings.contains(&p.dir) {
            panic!(
                "{id}: {} @{} faces {}; its row was written for {}",
                self.object_id,
                p.at(),
                p.dir,
                java_list(&self.facings)
            );
        }
        if !self.written_for.is_empty() && !self.written_for.contains(&p.at()) {
            panic!("{id}: {} @{} is a placement its row was not written for", self.object_id, p.at());
        }
        for spec in (self.row)(p) {
            for t in spec.expand(env, id) {
                let engaged = engaged(t.as_ref());
                if engaged != Some(p.at()) {
                    panic!(
                        "{id}: the row for {} @{} engages {}",
                        self.object_id,
                        p.at(),
                        engaged.map_or("null".to_string(), |e| e.to_string())
                    );
                }
                let engaged_id = engaged_id(t.as_ref());
                if engaged_id >= 0 && engaged_id != self.object_id {
                    panic!("{id}: the row for {} @{} engages object {engaged_id}", self.object_id, p.at());
                }
                out.push(t);
            }
        }
    }
}

impl TransportSpec for EveryPlacement {
    fn named_by_placement(&self) -> bool {
        true
    }

    fn expand(&self, env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let mut placed: Vec<Placed> = Vec::new();
        if self.boundary {
            for loc in env.boundary_locs() {
                if loc.id == self.object_id {
                    placed.push(Placed { object_id: self.object_id, x: loc.pos.x, z: loc.pos.y, dir: loc.direction });
                }
            }
        } else {
            for loc in env.scenery_locs() {
                if loc.id == self.object_id {
                    placed.push(Placed { object_id: self.object_id, x: loc.pos.x, z: loc.pos.y, dir: loc.direction });
                }
            }
        }
        if !placed.is_empty() {
            let tiles: Vec<Point> = placed.iter().map(Placed::at).collect();
            for e in &self.excepted {
                if !tiles.contains(e) {
                    panic!("{id}: excepts {e}, which places no {}", self.object_id);
                }
            }
        }
        let mut out = Vec::new();
        for p in &placed {
            self.expand_at(env, id, p, &mut out);
        }
        out
    }
}

fn engaged(t: &dyn Transport) -> Option<Point> {
    match t.boundary() {
        Some(wall) => Some(Point::of(wall.x, wall.y)),
        None => t.scenery_anchor(),
    }
}

fn engaged_id(t: &dyn Transport) -> i32 {
    if let Some(wall) = t.boundary() {
        return wall.boundary_id;
    }
    if let Some(spec) = t.engage_spec()
        && let Target::Scenery(s) = spec.target
    {
        return s.object_id;
    }
    -1
}
