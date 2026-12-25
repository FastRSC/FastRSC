//! `openrsc.nav.transports.ObjectInteractTransport`.

use fastrsc_game_data::geometry::Point;

use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, EngageSpec, Scenery, Target};

/// Click a scenery object from one entry tile, or use an item on it, and be moved to a fixed tile. The object is
/// anchored on the entry tile until [`ObjectInteractTransport::at_scenery`] places it.
#[derive(Clone, Debug)]
pub struct ObjectInteractTransport {
    name: String,
    placement_id: Option<String>,

    object_id: i32,
    entry_x: i32,
    entry_y: i32,
    scenery_x: i32,
    scenery_y: i32,
    dest_x: i32,
    dest_y: i32,
    prereq: Prereq,

    cost: i32,
    note: Option<String>,
    awaits_dialog: bool,
    use_item_id: i32,
    fares: Vec<Fare>,
    anchor_pinned: bool,
    also_ids: Vec<i32>,
}

impl ObjectInteractTransport {
    pub fn new(
        object_id: i32,
        entry_x: i32,
        entry_y: i32,
        dest_x: i32,
        dest_y: i32,
        prereq: Prereq,
        cost: i32,
    ) -> ObjectInteractTransport {
        ObjectInteractTransport {
            name: String::new(),
            placement_id: None,
            object_id,
            entry_x,
            entry_y,
            scenery_x: entry_x,
            scenery_y: entry_y,
            dest_x,
            dest_y,
            prereq,
            cost,
            note: None,
            awaits_dialog: false,
            use_item_id: -1,
            fares: Vec::new(),
            anchor_pinned: false,
            also_ids: Vec::new(),
        }
    }

    /// Places the object on `(x, y)` and marks the anchor [`ObjectInteractTransport::anchor_pinned`].
    pub fn at_scenery(&mut self, x: i32, y: i32) -> &mut ObjectInteractTransport {
        self.scenery_x = x;
        self.scenery_y = y;
        self.anchor_pinned = true;
        self
    }

    /// Other objects the anchor may hold that the same click crosses; see [`Scenery`].
    pub fn or_scenery(&mut self, ids: &[i32]) -> &mut ObjectInteractTransport {
        self.also_ids = ids.to_vec();
        self
    }

    /// Marks a click that starts a conversation before the move; see [`EngageSpec::awaits_dialog`].
    pub fn awaits_dialog(&mut self) -> &mut ObjectInteractTransport {
        self.awaits_dialog = true;
        self
    }

    pub fn using_item(&mut self, item_id: i32) -> &mut ObjectInteractTransport {
        self.use_item_id = item_id;
        self
    }

    pub fn consuming(&mut self, item_id: i32, count: i32) -> &mut ObjectInteractTransport {
        self.fares = vec![Fare::always(Consumed::new(item_id, i64::from(count)))];
        self
    }

    pub fn with_note(&mut self, note: Option<String>) -> &mut ObjectInteractTransport {
        self.note = note;
        self
    }

    pub fn with_placement(&mut self, id: &str) -> &mut ObjectInteractTransport {
        self.placement_id = Some(id.to_string());
        self
    }

    pub fn anchor_pinned(&self) -> bool {
        self.anchor_pinned
    }

    pub fn object_id(&self) -> i32 {
        self.object_id
    }

    pub fn scenery_anchor_x(&self) -> i32 {
        self.scenery_x
    }

    pub fn scenery_anchor_y(&self) -> i32 {
        self.scenery_y
    }

    pub fn entry_x(&self) -> i32 {
        self.entry_x
    }

    pub fn entry_y(&self) -> i32 {
        self.entry_y
    }
}

impl Transport for ObjectInteractTransport {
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

    fn fares(&self) -> Vec<Fare> {
        self.fares.clone()
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        let action = if self.use_item_id >= 0 { Action::use_item(self.use_item_id) } else { Action::INTERACT_1 };
        Some(EngageSpec::new(
            action,
            Target::Scenery(Scenery {
                object_id: self.object_id,
                x: self.scenery_x,
                y: self.scenery_y,
                also_ids: self.also_ids.clone(),
            }),
            Vec::new(),
            self.awaits_dialog,
            None,
            false,
        ))
    }
}
