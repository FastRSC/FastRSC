//! `openrsc.nav.transports.ScriptedLadderTransport`.

use fastrsc_game_data::geometry::Point;

use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, EngageSpec, Scenery, Target};
use crate::transports::ladder_transport;

/// Operate a scenery object, or use an item on it, and be moved to a fixed tile from whichever entry fires it: the
/// shape of every climb, obstacle and portal whose handler hard-codes the landing. Optionally answers the menus the
/// click opens, or lands in the player's column as a plain ladder does
/// ([`ScriptedLadderTransport::coord_preserving`]).
#[derive(Clone, Debug)]
pub struct ScriptedLadderTransport {
    name: String,
    placement_id: Option<String>,

    object_id: i32,
    object_x: i32,
    object_y: i32,
    dest_x: i32,
    dest_y: i32,
    entries: Vec<Point>,
    prereq: Prereq,

    cost: i32,
    note: Option<String>,
    menu_answers: Vec<Vec<String>>,
    coord_preserving: bool,

    coord_preserving_up: bool,
    use_item_id: i32,
    fares: Vec<Fare>,
    command2: bool,
}

impl ScriptedLadderTransport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        object_id: i32,
        object_x: i32,
        object_y: i32,
        dest_x: i32,
        dest_y: i32,
        prereq: Prereq,
        cost: i32,
        entries: Vec<Point>,
    ) -> ScriptedLadderTransport {
        ScriptedLadderTransport {
            name: String::new(),
            placement_id: None,
            object_id,
            object_x,
            object_y,
            dest_x,
            dest_y,
            entries,
            prereq,
            cost,
            note: None,
            menu_answers: Vec::new(),
            coord_preserving: false,
            coord_preserving_up: false,
            use_item_id: -1,
            fares: Vec::new(),
            command2: false,
        }
    }

    pub fn with_note(&mut self, note: Option<String>) -> &mut ScriptedLadderTransport {
        self.note = note;
        self
    }

    /// One keyword group per menu the click opens, each answered by the first group that matches.
    pub fn with_dialog(&mut self, menu_answers: Vec<Vec<String>>) -> &mut ScriptedLadderTransport {
        self.menu_answers = menu_answers;
        self
    }

    pub fn using_command2(&mut self) -> &mut ScriptedLadderTransport {
        self.command2 = true;
        self
    }

    /// Lands each entry `(x, y)` on `(x, ladder_transport::new_y(y, up))` instead of the fixed tile, for a scripted
    /// ladder that climbs as the default one does. Returns `self`.
    pub fn coord_preserving(&mut self, up: bool) -> &mut ScriptedLadderTransport {
        self.coord_preserving = true;
        self.coord_preserving_up = up;
        self
    }

    /// Fires by using `item_id` on the object instead of operating it. Returns `self`.
    pub fn using_item(&mut self, item_id: i32) -> &mut ScriptedLadderTransport {
        self.use_item_id = item_id;
        self
    }

    pub fn consuming(&mut self, item_id: i32, count: i32) -> &mut ScriptedLadderTransport {
        self.fares = vec![Fare::always(Consumed::new(item_id, i64::from(count)))];
        self
    }

    pub fn with_placement(&mut self, id: &str) -> &mut ScriptedLadderTransport {
        self.placement_id = Some(id.to_string());
        self
    }

    /// Whether a climb takes nothing from the pack, whoever climbs.
    pub fn consumes_nothing(&self) -> bool {
        self.fares.is_empty()
    }

    pub fn object_id(&self) -> i32 {
        self.object_id
    }

    pub fn object_x(&self) -> i32 {
        self.object_x
    }

    pub fn object_y(&self) -> i32 {
        self.object_y
    }
}

impl Transport for ScriptedLadderTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.iter().any(|e| e.x == x && e.y == y)
    }

    fn scenery_anchor(&self) -> Option<Point> {
        Some(Point::of(self.object_x, self.object_y))
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn destination_from(&self, from: Point) -> Point {
        if self.coord_preserving {
            return Point::of(from.x, ladder_transport::new_y(from.y, self.coord_preserving_up));
        }
        Point::of(self.dest_x, self.dest_y)
    }

    fn landing_depends_on_entry(&self) -> bool {
        self.coord_preserving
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

    fn fares(&self) -> Vec<Fare> {
        self.fares.clone()
    }

    fn note(&self) -> Option<String> {
        self.note.clone()
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        let action = if self.use_item_id >= 0 {
            Action::use_item(self.use_item_id)
        } else if self.command2 {
            Action::INTERACT_2
        } else {
            Action::INTERACT_1
        };
        Some(EngageSpec::new(
            action,
            Target::Scenery(Scenery::new(self.object_id, self.object_x, self.object_y)),
            self.menu_answers.clone(),
            !self.menu_answers.is_empty(),
            None,
            false,
        ))
    }
}
