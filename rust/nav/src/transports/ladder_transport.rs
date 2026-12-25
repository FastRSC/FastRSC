//! `openrsc.nav.transports.LadderTransport`.

use fastrsc_game_data::geometry::Point;

use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::engage_spec::{Action, EngageSpec, Scenery, Target};

/// A one-tile ladder that keeps the player's column: from an entry `(x, y)` it lands on `(x, new_y(y, up))`, so each
/// entry has its own landing.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/defaults/Ladders.java#L287>.
#[derive(Clone, Debug)]
pub struct LadderTransport {
    name: String,
    placement_id: Option<String>,

    object_id: i32,
    ladder_x: i32,
    ladder_y: i32,
    up: bool,
    entries: Vec<Point>,
    prereq: Prereq,

    cost: i32,
}

impl LadderTransport {
    pub fn new(
        object_id: i32,
        ladder_x: i32,
        ladder_y: i32,
        up: bool,
        entries: Vec<Point>,
        prereq: Prereq,
        cost: i32,
    ) -> LadderTransport {
        LadderTransport {
            name: String::new(),
            placement_id: None,
            object_id,
            ladder_x,
            ladder_y,
            up,
            entries,
            prereq,
            cost,
        }
    }

    pub fn with_placement(&mut self, id: &str) -> &mut LadderTransport {
        self.placement_id = Some(id.to_string());
        self
    }

    pub fn object_id(&self) -> i32 {
        self.object_id
    }
}

impl Transport for LadderTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.iter().any(|e| e.x == x && e.y == y)
    }

    fn scenery_anchor(&self) -> Option<Point> {
        Some(Point::of(self.ladder_x, self.ladder_y))
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn destination_from(&self, from: Point) -> Point {
        let dy = new_y(from.y, self.up);
        Point::of(from.x, dy)
    }

    fn landing_depends_on_entry(&self) -> bool {
        true
    }

    fn prereq(&self) -> Prereq {
        self.prereq.clone()
    }

    fn cost(&self) -> i32 {
        self.cost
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

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(EngageSpec::of(
            Action::INTERACT_1,
            Target::Scenery(Scenery::new(self.object_id, self.ladder_x, self.ladder_y)),
        ))
    }
}

/// The y one floor `up` or down from `y`, floors being `y / 944` with 3 the basement; `y` itself where the server
/// refuses the climb (up from floor 2, down from the basement).
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/Formulae.java#L504>.
pub fn new_y(y: i32, up: bool) -> i32 {
    let floor = y / 944;
    let y_local = y % 944;
    let new_floor;
    if up {
        if floor == 3 {
            new_floor = 0;
        } else if floor >= 2 {
            return y;
        } else {
            new_floor = floor + 1;
        }
    } else if floor == 0 {
        new_floor = 3;
    } else if floor >= 3 {
        return y;
    } else {
        new_floor = floor - 1;
    }
    new_floor * 944 + y_local
}
