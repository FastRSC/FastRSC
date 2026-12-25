//! `openrsc.nav.transports.JungleVineTransport`.

use fastrsc_game_data::geometry::Point;

use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::engage_spec::{Action, Boundary, EngageSpec, Target};

pub const VINE_ID: i32 = 204;

/// One direction across one jungle vine: click it until the chop succeeds. The chop removes the vine for 5.5 seconds
/// and moves the player onto the vine's tile; a crossing that lands beyond that tile is finished by walking on through
/// the gap. See [`crate::transports::spec::cut_boundary::CutBoundary`] for who may chop.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/skills/woodcutting/WoodcutJungle.java#L108>.
#[derive(Clone, Debug)]
pub struct JungleVineTransport {
    name: String,
    placement_id: String,

    vine_x: i32,
    vine_y: i32,
    vine_dir: i32,
    entry_x: i32,
    entry_y: i32,
    dest_x: i32,
    dest_y: i32,
    prereq: Prereq,

    cost: i32,
}

impl JungleVineTransport {
    /// `_step_through_vine_tile` is taken and not kept, as in Java.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        placement_id: &str,
        vine_x: i32,
        vine_y: i32,
        vine_dir: i32,
        entry_x: i32,
        entry_y: i32,
        dest_x: i32,
        dest_y: i32,
        _step_through_vine_tile: bool,
        prereq: Prereq,
        cost: i32,
    ) -> JungleVineTransport {
        JungleVineTransport {
            name: String::new(),
            placement_id: placement_id.to_string(),
            vine_x,
            vine_y,
            vine_dir,
            entry_x,
            entry_y,
            dest_x,
            dest_y,
            prereq,
            cost,
        }
    }

    fn vine(&self) -> Boundary {
        Boundary { boundary_id: VINE_ID, x: self.vine_x, y: self.vine_y, dir: self.vine_dir }
    }
}

impl Transport for JungleVineTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == self.entry_x && y == self.entry_y
    }

    fn boundary(&self) -> Option<Boundary> {
        Some(self.vine())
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
        self.placement_id.clone()
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(EngageSpec::of(Action::INTERACT_1, Target::Boundary(self.vine())))
    }
}
