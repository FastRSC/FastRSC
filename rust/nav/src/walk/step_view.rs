//! `StepView`: the ground a walk is searched over: which steps are legal, which tiles a body stands on, and what
//! entering a tile costs beyond the step. [`of_map`] is the bare static map; a host with a live view of the tick (open
//! doors, the NPCs in view) supplies its own.

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::world::collision_map::CollisionMap;

use crate::planner_types::{DangerCharge, Exposure};
use crate::route::Step;
use crate::walk::berth::Berth;
use crate::walk::route_follower;

pub trait StepView {
    /// Whether one step from `(fx, fy)` to the adjacent `(tx, ty)` is legal: the static walls as
    /// [`CollisionMap::can_step`] reads them, plus whatever the view knows that the static map does not.
    fn can_step(&self, fx: i32, fy: i32, tx: i32, ty: i32) -> bool;

    /// Whether a body stands on `(x, y)` this tick.
    fn occupied(&self, x: i32, y: i32) -> bool;

    /// What entering `(x, y)` costs on top of the step itself, in deci-ticks; 0 for nothing.
    fn extra(&self, x: i32, y: i32) -> i32;

    /// Whether stepping onto `(x, y)` puts the walker where an aggressor would pick it (`Planner.exposure`). Never a
    /// cost.
    fn exposed(&self, _x: i32, _y: i32) -> bool {
        false
    }

    /// Whether any tile of `b` is [`StepView::exposed`]; false only where none is.
    fn exposes_any(&self, _b: Rect) -> bool {
        false
    }

    /// Whether `hop`'s obstacle is already gone in this view, so the crossing is plain ground and walked like any
    /// other. The static map never has one open. `hop` is a [`Step::Hop`].
    fn crossing_open(&self, _hop: &Step<'_>) -> bool {
        false
    }

    /// Whether `place`, a hop or a bank stop, is handed to its own driver from `pos` rather than walked to. By default
    /// once `pos` stands on the place's tile.
    fn drives(&self, place: &Step<'_>, pos: Point) -> bool {
        route_follower::step_target(place).is_some_and(|at| at.contains(pos.x, pos.y))
    }
}

/// `view` with `exposure`'s tiles [`StepView::exposed`] (`StepView.exposedTo`); Java hands back `view` itself for
/// none, which [`ExposedTo`] answers alike.
pub fn exposed_to<'v>(view: &'v dyn StepView, exposure: &'v dyn Exposure) -> ExposedTo<'v> {
    ExposedTo { view, exposure: if exposure.is_none() { None } else { Some(exposure) } }
}

pub struct ExposedTo<'v> {
    view: &'v dyn StepView,
    exposure: Option<&'v dyn Exposure>,
}

impl StepView for ExposedTo<'_> {
    fn can_step(&self, fx: i32, fy: i32, tx: i32, ty: i32) -> bool {
        self.view.can_step(fx, fy, tx, ty)
    }

    fn occupied(&self, x: i32, y: i32) -> bool {
        self.view.occupied(x, y)
    }

    fn extra(&self, x: i32, y: i32) -> i32 {
        self.view.extra(x, y)
    }

    fn exposed(&self, x: i32, y: i32) -> bool {
        match self.exposure {
            None => self.view.exposed(x, y),
            Some(e) => e.at(x, y),
        }
    }

    fn exposes_any(&self, b: Rect) -> bool {
        match self.exposure {
            None => self.view.exposes_any(b),
            Some(e) => e.any_in(b),
        }
    }

    fn crossing_open(&self, hop: &Step<'_>) -> bool {
        self.view.crossing_open(hop)
    }

    fn drives(&self, place: &Step<'_>, pos: Point) -> bool {
        self.view.drives(place, pos)
    }
}

/// `charge` with nothing charged within `radius` of `at` (Pythagorean): inside it a walker sees the NPCs standing
/// there and berths them, beyond it the field is all it has. `radius` is the server's NPC view radius.
///
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/GameStateUpdater.java#L182>
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/Mob.java#L369>
pub fn beyond(charge: DangerCharge, at: Point, radius: i32) -> DangerCharge {
    DangerCharge::of(move |x, y| if Point::pythagoras(at.x, at.y, x, y) <= radius { 0 } else { charge.at(x, y) })
}

/// The static map with `berth`'s blocking NPCs as bodies, and its rings charged when `berth_on`, on top of `field`.
pub fn among_npcs<'m>(map: &'m CollisionMap, field: DangerCharge, berth: &'m Berth, berth_on: bool) -> AmongNpcs<'m> {
    AmongNpcs { map, field, berth, berth_on }
}

pub struct AmongNpcs<'m> {
    map: &'m CollisionMap,
    field: DangerCharge,
    berth: &'m Berth,
    berth_on: bool,
}

impl StepView for AmongNpcs<'_> {
    fn can_step(&self, fx: i32, fy: i32, tx: i32, ty: i32) -> bool {
        self.map.can_step(fx, fy, tx, ty)
    }

    fn occupied(&self, x: i32, y: i32) -> bool {
        self.berth.blocks(x, y)
    }

    fn extra(&self, x: i32, y: i32) -> i32 {
        (if self.berth_on { self.berth.cost(x, y) } else { 0 }) + self.field.at(x, y)
    }
}

/// The static map, with no bodies, charged `danger`.
pub fn of_map(map: &CollisionMap, danger: DangerCharge) -> OfMap<'_> {
    OfMap { map, danger }
}

pub struct OfMap<'m> {
    map: &'m CollisionMap,
    danger: DangerCharge,
}

impl StepView for OfMap<'_> {
    fn can_step(&self, fx: i32, fy: i32, tx: i32, ty: i32) -> bool {
        self.map.can_step(fx, fy, tx, ty)
    }

    fn occupied(&self, _x: i32, _y: i32) -> bool {
        false
    }

    fn extra(&self, x: i32, y: i32) -> i32 {
        self.danger.at(x, y)
    }
}
