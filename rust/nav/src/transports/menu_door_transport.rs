//! `openrsc.nav.transports.MenuDoorTransport`.

use fastrsc_game_data::geometry::Point;

use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, Boundary, EngageSpec, Target};

/// One menu: answered by the option that matches any of `keywords`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MenuStep {
    pub keywords: Vec<String>,
}

impl MenuStep {
    pub fn new(keywords: Vec<String>) -> MenuStep {
        MenuStep { keywords }
    }
}

/// One direction of a boundary door that moves the player across only after they answer the menus its click opens,
/// from one entry tile to a fixed landing.
#[derive(Clone, Debug)]
pub struct MenuDoorTransport {
    placement_id: Option<String>,

    name: String,
    boundary_id: i32,
    wall_x: i32,
    wall_y: i32,
    dir: i32,
    entry_x: i32,
    entry_y: i32,
    dest_x: i32,
    dest_y: i32,
    steps: Vec<MenuStep>,
    sequenced: bool,
    prereq: Prereq,

    cost: i32,
    note: Option<String>,
    fares: Vec<Fare>,
}

impl MenuDoorTransport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        boundary_id: i32,
        wall_x: i32,
        wall_y: i32,
        dir: i32,
        entry_x: i32,
        entry_y: i32,
        dest_x: i32,
        dest_y: i32,
        steps: Vec<MenuStep>,
        prereq: Prereq,
        cost: i32,
        note: Option<String>,
    ) -> MenuDoorTransport {
        MenuDoorTransport {
            placement_id: None,
            name: String::new(),
            boundary_id,
            wall_x,
            wall_y,
            dir,
            entry_x,
            entry_y,
            dest_x,
            dest_y,
            steps,
            sequenced: false,
            prereq,
            cost,
            note,
            fares: Vec::new(),
        }
    }

    pub fn consuming(&mut self, item_id: i32, count: i32) -> &mut MenuDoorTransport {
        self.fares = vec![Fare::always(Consumed::new(item_id, i64::from(count)))];
        self
    }

    /// Answers menu N with step N, for menus whose options repeat.
    pub fn sequenced(&mut self) -> &mut MenuDoorTransport {
        self.sequenced = true;
        self
    }

    pub fn with_placement(&mut self, id: &str) -> &mut MenuDoorTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for MenuDoorTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        x == self.entry_x && y == self.entry_y
    }

    fn entries(&self) -> Vec<Point> {
        vec![Point::of(self.entry_x, self.entry_y)]
    }

    fn boundary(&self) -> Option<Boundary> {
        Some(Boundary { boundary_id: self.boundary_id, x: self.wall_x, y: self.wall_y, dir: self.dir })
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

    fn cost_override_key(&self) -> String {
        match &self.placement_id {
            Some(id) => id.clone(),
            None => self.name.clone(),
        }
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

    fn fares(&self) -> Vec<Fare> {
        self.fares.clone()
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        let dialog: Vec<Vec<String>> = self.steps.iter().map(|step| step.keywords.clone()).collect();
        let target = Target::Boundary(self.boundary().expect("a menu door is a boundary"));
        Some(if self.sequenced {
            EngageSpec::sequence(Action::INTERACT_1, target, dialog)
        } else {
            EngageSpec::of_dialog(Action::INTERACT_1, target, dialog)
        })
    }
}
