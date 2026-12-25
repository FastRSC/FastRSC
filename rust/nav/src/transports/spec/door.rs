//! `openrsc.nav.transports.spec.Door`.

use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::every_placement::{self, EveryPlacement, Placed};
use super::rows::{self, OptionKind, Pays, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::eligibility_inputs::Kind;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Transport};
use crate::transports::door_transport::DoorTransport;
use crate::transports::engage_spec::{Action, Boundary, EngageSpec, Scenery, Target};
use crate::transports::special_door::SpecialDoor;

/// A door or gate opened and stepped through, from one flank to the other. Its two arms are named by coordinate:
/// `low_to_high` steps from the flank with the smaller coordinate to the larger, `high_to_low` back. An arm gated
/// [`Prereq::never`] is not declared.
///
/// A boundary's dir 0 runs between (x, z-1) and (x, z), dir 1 between (x-1, z) and (x, z); a diagonal boundary fills
/// its tile, and is crossed over it from (x, z-1) to (x, z+1) and back. A scenery gate's dir 0 runs between (x-1, z)
/// and (x, z), 2 between (x, z) and (x, z+1), 4 between (x, z) and (x+1, z), 6 between (x, z-1) and (x, z).
///
/// An arm whose gate asks for the `opened_with` key uses the key on the door; any other arm clicks. An arm spends the
/// `pays` items its own gate asks for, and no others.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1710>
/// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1819>.
#[derive(Clone, Debug)]
pub struct Door {
    pub boundary: bool,
    pub object_id: i32,
    pub x: i32,
    pub z: i32,
    pub dir: i32,
    pub low_to_high: Prereq,
    pub high_to_low: Prereq,
    pub symmetric: bool,
    pub key_item: i32,
    pub spends: Vec<Pays>,
    pub low_to_high_lands: Option<Point>,
    pub high_to_low_lands: Option<Point>,
    pub low_to_high_cost: i32,
    pub high_to_low_cost: i32,
    pub low_to_high_price: i32,
    pub high_to_low_price: i32,
    pub dialog: Vec<Vec<String>>,
    pub note: Option<String>,
}

/// A door's cost, in the planner's units of 10 per walked tile.
pub const COST: i32 = 30;

// Thieving's lock-picked doors: from the locked side the first command only says the door is locked, and the second
// picks the lock.
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/thieving/Thieving.java#L640
const PICKLOCK_BOUNDARIES: &[i32] = &[93, 94, 95, 96, 97, 99, 100, 162, 169];

/// A boundary door, `gate` both ways.
pub fn door(id: i32, x: i32, z: i32, dir: i32, gate: Prereq, options: &[RowOption]) -> Spec {
    Arc::new(make(true, id, x, z, dir, gate.clone(), gate, options))
}

/// Java's `door(id, x, z, dir, lowToHigh, highToLow, options)`: a boundary door gated per arm.
pub fn door_per_arm(
    id: i32,
    x: i32,
    z: i32,
    dir: i32,
    low_to_high: Prereq,
    high_to_low: Prereq,
    options: &[RowOption],
) -> Spec {
    Arc::new(make(true, id, x, z, dir, low_to_high, high_to_low, options))
}

/// A scenery gate, `gate` both ways.
pub fn scenery_door(id: i32, x: i32, z: i32, dir: i32, gate: Prereq, options: &[RowOption]) -> Spec {
    Arc::new(make(false, id, x, z, dir, gate.clone(), gate, options))
}

/// Java's `sceneryDoor(id, x, z, dir, lowToHigh, highToLow, options)`: a scenery gate gated per arm.
pub fn scenery_door_per_arm(
    id: i32,
    x: i32,
    z: i32,
    dir: i32,
    low_to_high: Prereq,
    high_to_low: Prereq,
    options: &[RowOption],
) -> Spec {
    Arc::new(make(false, id, x, z, dir, low_to_high, high_to_low, options))
}

/// Every placement of boundary door `id`, for a handler that opens it by id alone.
pub fn every_door(id: i32, gate: Prereq, options: &[RowOption]) -> EveryPlacement {
    let options = options.to_vec();
    every_placement::every_boundary(id, move |p: &Placed| vec![door(id, p.x, p.z, p.dir, gate.clone(), &options)])
}

/// Every placement of scenery gate `id`, for a handler that opens it by id alone.
pub fn every_scenery_door(id: i32, gate: Prereq, options: &[RowOption]) -> EveryPlacement {
    let options = options.to_vec();
    every_placement::every_scenery(id, move |p: &Placed| {
        vec![scenery_door(id, p.x, p.z, p.dir, gate.clone(), &options)]
    })
}

/// A handler's test of where the player stands, at placement `p`, for a player on the flank `from`.
pub type Side = dyn Fn(&Placed, Point) -> bool + Send + Sync;

/// Every placement of boundary door `id`, each arm gated by `if_side` where `side` holds of the flank it steps from
/// and by `otherwise` where it does not.
pub fn every_door_by_side(
    id: i32,
    side: impl Fn(&Placed, Point) -> bool + Send + Sync + 'static,
    if_side: Prereq,
    otherwise: Prereq,
    options: &[RowOption],
) -> EveryPlacement {
    let options = options.to_vec();
    every_placement::every_boundary(id, move |p: &Placed| {
        by_side(true, p, &side, if_side.clone(), otherwise.clone(), &options)
    })
}

pub fn every_scenery_door_by_side(
    id: i32,
    side: impl Fn(&Placed, Point) -> bool + Send + Sync + 'static,
    if_side: Prereq,
    otherwise: Prereq,
    options: &[RowOption],
) -> EveryPlacement {
    let options = options.to_vec();
    every_placement::every_scenery(id, move |p: &Placed| {
        by_side(false, p, &side, if_side.clone(), otherwise.clone(), &options)
    })
}

/// The door [`every_door_by_side`] makes of placement `p`; empty for a facing with no flanks.
pub fn by_side(
    boundary: bool,
    p: &Placed,
    side: impl Fn(&Placed, Point) -> bool,
    if_side: Prereq,
    otherwise: Prereq,
    options: &[RowOption],
) -> Vec<Spec> {
    let (Some(low), Some(high)) = (low_flank(boundary, p.x, p.z, p.dir), high_flank(boundary, p.x, p.z, p.dir)) else {
        return Vec::new();
    };
    let up = if side(p, low) { if_side.clone() } else { otherwise.clone() };
    let down = if side(p, high) { if_side } else { otherwise };
    vec![Arc::new(make(boundary, p.object_id, p.x, p.z, p.dir, up, down, options))]
}

const ALLOWED: &[OptionKind] = &[
    OptionKind::OpenedWith,
    OptionKind::Pays,
    OptionKind::LandsAt,
    OptionKind::ArmCost,
    OptionKind::ArmPrice,
    OptionKind::Costs,
    OptionKind::Answers,
    OptionKind::Note,
];

#[allow(clippy::too_many_arguments)]
fn make(
    boundary: bool,
    id: i32,
    x: i32,
    z: i32,
    dir: i32,
    low_to_high: Prereq,
    high_to_low: Prereq,
    options: &[RowOption],
) -> Door {
    rows::allow_only("a door", options, ALLOWED);
    let key = match rows::find(OptionKind::OpenedWith, options) {
        Some(RowOption::OpenedWith(item_id)) => Some(*item_id),
        _ => None,
    };
    let mut up: Option<Point> = None;
    let mut down: Option<Point> = None;
    let both = match rows::find(OptionKind::Costs, options) {
        Some(RowOption::Costs(cost)) => Some(*cost),
        _ => None,
    };
    let mut up_cost = both.unwrap_or(COST);
    let mut down_cost = up_cost;
    let mut up_price = 0;
    let mut down_price = 0;
    for o in options {
        match *o {
            RowOption::LandsAt { low_to_high, tile } => {
                if low_to_high {
                    up = Some(tile);
                } else {
                    down = Some(tile);
                }
            }
            RowOption::ArmCost { low_to_high, cost } => {
                if low_to_high {
                    up_cost = cost;
                } else {
                    down_cost = cost;
                }
            }
            RowOption::ArmPrice { low_to_high, price } => {
                if low_to_high {
                    up_price = price;
                } else {
                    down_price = price;
                }
            }
            _ => {}
        }
    }
    let symmetric = low_to_high == high_to_low;
    Door {
        boundary,
        object_id: id,
        x,
        z,
        dir,
        low_to_high,
        high_to_low,
        symmetric,
        key_item: key.unwrap_or(-1),
        spends: rows::all_pays_of(options),
        low_to_high_lands: up,
        high_to_low_lands: down,
        low_to_high_cost: up_cost,
        high_to_low_cost: down_cost,
        low_to_high_price: up_price,
        high_to_low_price: down_price,
        dialog: rows::answers_of(options),
        note: rows::note_of(options),
    }
}

impl TransportSpec for Door {
    fn expand(&self, _env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let (Some(low), Some(high)) = (self.low_flank(), self.high_flank()) else {
            return Vec::new();
        };
        let mut out: Vec<Box<dyn Transport>> = Vec::with_capacity(2);
        self.arm(
            &mut out,
            id,
            true,
            low,
            self.low_to_high_lands.unwrap_or(high),
            &self.low_to_high,
            self.low_to_high_cost,
            self.low_to_high_price,
        );
        self.arm(
            &mut out,
            id,
            false,
            high,
            self.high_to_low_lands.unwrap_or(low),
            &self.high_to_low,
            self.high_to_low_cost,
            self.high_to_low_price,
        );
        out
    }
}

impl Door {
    #[allow(clippy::too_many_arguments)]
    fn arm(
        &self,
        out: &mut Vec<Box<dyn Transport>>,
        id: &str,
        low_to_high: bool,
        from: Point,
        to: Point,
        gate: &Prereq,
        cost: i32,
        price: i32,
    ) {
        if *gate == Prereq::never() {
            return;
        }
        let key_use = self.key_item >= 0 && requires_carrying(gate, self.key_item);
        let action = if key_use {
            Action::use_item(self.key_item)
        } else if self.boundary && PICKLOCK_BOUNDARIES.contains(&self.object_id) && !gate.is_always() {
            Action::INTERACT_2
        } else {
            Action::INTERACT_1
        };
        let target = if self.boundary {
            Target::Boundary(Boundary { boundary_id: self.object_id, x: self.x, y: self.z, dir: self.dir })
        } else {
            Target::Scenery(Scenery::new(self.object_id, self.x, self.z))
        };
        let mut spent: Vec<Consumed> = Vec::new();
        for p in &self.spends {
            if requires_carrying(gate, p.item_id) {
                spent.push(Consumed::new(p.item_id, i64::from(p.count)));
            }
        }
        out.push(Box::new(DoorTransport::new(
            id,
            SpecialDoor::arm_key(id, low_to_high),
            if self.dialog.is_empty() {
                EngageSpec::of(action, target)
            } else {
                EngageSpec::of_dialog(action, target, self.dialog.clone())
            },
            if self.boundary { None } else { Some(Point::of(self.x, self.z)) },
            from,
            to,
            gate.clone(),
            self.note.clone(),
            cost,
            price,
            &spent,
        )));
    }

    fn low_flank(&self) -> Option<Point> {
        low_flank(self.boundary, self.x, self.z, self.dir)
    }

    fn high_flank(&self) -> Option<Point> {
        high_flank(self.boundary, self.x, self.z, self.dir)
    }
}

fn requires_carrying(gate: &Prereq, item_id: i32) -> bool {
    gate.facts().iter().any(|f| f.kind == Kind::CARRIED_AT_LEAST && f.item_id == item_id)
}

/// The flank a `low_to_high` arm steps from, of a boundary when `boundary` and else of a scenery gate; none for a
/// facing no door crosses.
pub fn low_flank(boundary: bool, x: i32, z: i32, dir: i32) -> Option<Point> {
    if boundary {
        return match dir {
            0 | 2 | 3 => Some(Point::of(x, z - 1)),
            1 => Some(Point::of(x - 1, z)),
            _ => None,
        };
    }
    match dir {
        0 => Some(Point::of(x - 1, z)),
        2 | 4 => Some(Point::of(x, z)),
        6 => Some(Point::of(x, z - 1)),
        _ => None,
    }
}

/// The flank a `high_to_low` arm steps from; see [`low_flank`].
pub fn high_flank(boundary: bool, x: i32, z: i32, dir: i32) -> Option<Point> {
    if boundary {
        return match dir {
            0 | 1 => Some(Point::of(x, z)),
            2 | 3 => Some(Point::of(x, z + 1)),
            _ => None,
        };
    }
    match dir {
        0 | 6 => Some(Point::of(x, z)),
        2 => Some(Point::of(x, z + 1)),
        4 => Some(Point::of(x + 1, z)),
        _ => None,
    }
}
