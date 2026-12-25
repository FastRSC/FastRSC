//! `openrsc.nav.transports.DoorTransport`.

use fastrsc_game_data::geometry::Point;

use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Boundary, EngageSpec, Target};

/// One direction of a declared door or gate: from one flank to the other, by the click its [`EngageSpec`] names.
/// Built by [`crate::transports::spec::door`], one per arm.
#[derive(Clone, Debug)]
pub struct DoorTransport {
    placement: String,
    arm: String,
    fares: Vec<Fare>,
    scenery: Option<Point>,

    entry_x: i32,
    entry_y: i32,
    dest_x: i32,
    dest_y: i32,
    prereq: Prereq,

    name: String,
    note: Option<String>,
    cost: i32,
    price: i32,
    spec: EngageSpec,
}

impl DoorTransport {
    /// `placement` is the declaring constant, which both arms of a door answer to in a cost override; `arm` is this
    /// arm's key, `CONSTANT#arm`. `scenery` is a scenery gate's tile, none for a boundary door.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        placement: &str,
        arm: String,
        spec: EngageSpec,
        scenery: Option<Point>,
        from: Point,
        to: Point,
        prereq: Prereq,
        note: Option<String>,
        cost: i32,
        price: i32,
        consumes: &[Consumed],
    ) -> DoorTransport {
        DoorTransport {
            placement: placement.to_string(),
            arm,
            scenery,
            entry_x: from.x,
            entry_y: from.y,
            dest_x: to.x,
            dest_y: to.y,
            prereq,
            name: String::new(),
            note,
            cost,
            price,
            spec,
            fares: Fare::always_each(consumes),
        }
    }
}

impl Transport for DoorTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == self.entry_x && y == self.entry_y
    }

    fn boundary(&self) -> Option<Boundary> {
        match self.spec.target {
            Target::Boundary(b) => Some(b),
            _ => None,
        }
    }

    fn landing_depends_on_entry(&self) -> bool {
        // A diagonal boundary is clicked from anywhere in the 3x3 around it, but moves the player only from the four
        // tiles beside it:
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/GameObject.java#L98
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1724
        self.boundary().is_some_and(|b| b.dir == 2 || b.dir == 3)
    }

    fn scenery_anchor(&self) -> Option<Point> {
        self.scenery
    }

    fn entries(&self) -> Vec<Point> {
        vec![Point::of(self.entry_x, self.entry_y)]
    }

    fn destination_from(&self, _from: Point) -> Point {
        Point::of(self.dest_x, self.dest_y)
    }

    fn prereq(&self) -> Prereq {
        self.prereq.clone()
    }

    fn fares(&self) -> Vec<Fare> {
        self.fares.clone()
    }

    fn cost(&self) -> i32 {
        self.cost
    }

    fn price(&self) -> i32 {
        self.price
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn assign_name(&mut self, name: String) {
        self.name = name;
    }

    fn note(&self) -> Option<String> {
        self.note.clone()
    }

    fn cost_override_key(&self) -> String {
        self.placement.clone()
    }

    fn arm(&self) -> Option<String> {
        Some(match self.arm.find('#') {
            Some(i) => self.arm[i + 1..].to_string(),
            None => self.arm.clone(),
        })
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(self.spec.clone())
    }
}
