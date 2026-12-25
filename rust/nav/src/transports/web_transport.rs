//! `openrsc.nav.transports.WebTransport`.

use fastrsc_game_data::geometry::Point;

use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::engage_spec::{Action, Boundary, EngageSpec, ItemSelector, Target};

pub const WEB_ID: i32 = 24;

/// One direction across one web: cut it, then walk through. A cut does not move the player; it replaces the web with
/// an open boundary for 30 seconds, and succeeds 2 times in 5. When `clicked`, the world cuts webs by a click on them,
/// which the server answers with the worn weapon, a carried one or a knife; otherwise the best carried cutter is used
/// on the web. See [`crate::transports::spec::cut_boundary::CutBoundary`] for who may cut.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/CutWeb.java#L41>,
/// <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/misc/CutWeb.java#L88>
/// and <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/util/rsc/Formulae.java#L311>.
#[derive(Clone, Debug)]
pub struct WebTransport {
    name: String,
    placement_id: String,

    web_x: i32,
    web_y: i32,
    web_dir: i32,
    entry_x: i32,
    entry_y: i32,
    dest_x: i32,
    dest_y: i32,
    prereq: Prereq,

    cost: i32,

    clicked: bool,
}

impl WebTransport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        placement_id: &str,
        web_x: i32,
        web_y: i32,
        web_dir: i32,
        entry_x: i32,
        entry_y: i32,
        dest_x: i32,
        dest_y: i32,
        prereq: Prereq,
        cost: i32,
        clicked: bool,
    ) -> WebTransport {
        WebTransport {
            name: String::new(),
            placement_id: placement_id.to_string(),
            web_x,
            web_y,
            web_dir,
            entry_x,
            entry_y,
            dest_x,
            dest_y,
            prereq,
            cost,
            clicked,
        }
    }

    fn web(&self) -> Boundary {
        Boundary { boundary_id: WEB_ID, x: self.web_x, y: self.web_y, dir: self.web_dir }
    }
}

impl Transport for WebTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == self.entry_x && y == self.entry_y
    }

    fn boundary(&self) -> Option<Boundary> {
        Some(self.web())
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
        if self.clicked {
            return Some(EngageSpec::of(Action::INTERACT_1, Target::Boundary(self.web())));
        }
        Some(EngageSpec::of(Action::UseItem(ItemSelector::BestCutter), Target::Boundary(self.web())))
    }
}
