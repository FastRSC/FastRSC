//! `openrsc.nav.transports.ObjectMenuTransport`.

use fastrsc_game_data::geometry::Point;

use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, EngageSpec, Scenery, Target};

/// Click a scenery object from one entry tile, answer the menus the click opens, and be moved to a fixed tile. The
/// object stands on `(scenery_x, scenery_y)`, which need not be walkable.
#[derive(Clone, Debug)]
pub struct ObjectMenuTransport {
    name: String,
    placement_id: Option<String>,

    object_id: i32,
    scenery_x: i32,
    scenery_y: i32,
    entry_x: i32,
    entry_y: i32,
    dest_x: i32,
    dest_y: i32,
    menu_answers: Vec<Vec<String>>,
    prereq: Prereq,

    cost: i32,
    note: Option<String>,
    fares: Vec<Fare>,
    command2: bool,
}

impl ObjectMenuTransport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        object_id: i32,
        scenery_x: i32,
        scenery_y: i32,
        entry_x: i32,
        entry_y: i32,
        dest_x: i32,
        dest_y: i32,
        menu_answers: Vec<Vec<String>>,
        prereq: Prereq,
        cost: i32,
        note: Option<String>,
    ) -> ObjectMenuTransport {
        ObjectMenuTransport {
            name: String::new(),
            placement_id: None,
            object_id,
            scenery_x,
            scenery_y,
            entry_x,
            entry_y,
            dest_x,
            dest_y,
            menu_answers,
            prereq,
            cost,
            note,
            fares: Vec::new(),
            command2: false,
        }
    }

    pub fn consuming(&mut self, item_id: i32, count: i32) -> &mut ObjectMenuTransport {
        self.fares = vec![Fare::always(Consumed::new(item_id, i64::from(count)))];
        self
    }

    /// Clicks the object's second command instead of its first. Returns `self`.
    pub fn use_command2(&mut self) -> &mut ObjectMenuTransport {
        self.command2 = true;
        self
    }

    pub fn with_placement(&mut self, id: &str) -> &mut ObjectMenuTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for ObjectMenuTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == self.entry_x && y == self.entry_y
    }

    fn entries(&self) -> Vec<Point> {
        vec![Point::of(self.entry_x, self.entry_y)]
    }

    fn scenery_anchor(&self) -> Option<Point> {
        Some(Point::of(self.scenery_x, self.scenery_y))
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

    fn name(&self) -> &str {
        &self.name
    }

    fn assign_name(&mut self, name: String) {
        self.name = name;
    }

    fn cost_override_key(&self) -> String {
        self.placement_id.clone().unwrap_or_else(|| self.name.clone())
    }

    fn note(&self) -> Option<String> {
        self.note.clone()
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        Some(EngageSpec::of_dialog(
            if self.command2 { Action::INTERACT_2 } else { Action::INTERACT_1 },
            Target::Scenery(Scenery::new(self.object_id, self.scenery_x, self.scenery_y)),
            self.menu_answers.clone(),
        ))
    }
}
