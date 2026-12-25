//! `openrsc.nav.transports.ItemCommandTransport`.

use std::collections::HashSet;

use fastrsc_game_data::geometry::{Point, TeleportRegion};

use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, EngageSpec, Target};

/// An inventory item's own command that moves the player to a fixed tile, optionally answering the menu it opens and
/// spending items. A regional one ([`ItemCommandTransport::teleport`]) fires from any tile of
/// [`TeleportRegion::ITEMS`] and lists no entries; a place-bound one fires only from its entries.
#[derive(Clone, Debug)]
pub struct ItemCommandTransport {
    name: String,
    placement_id: Option<String>,
    item_id: i32,
    entries: Vec<Point>,
    entry_set: HashSet<Point>,
    to: Point,
    cost: i32,
    price: i32,
    prereq: Prereq,
    menus: Vec<Vec<String>>,
    fares: Vec<Fare>,
    regional: bool,

    note: Option<String>,
}

impl ItemCommandTransport {
    /// Fired anywhere in [`TeleportRegion::ITEMS`], at `price` a use ([`Transport::price`]).
    pub fn teleport(
        item_id: i32,
        to: Point,
        cost: i32,
        price: i32,
        prereq: Prereq,
        menus: Vec<Vec<String>>,
        consumes: &[Consumed],
    ) -> ItemCommandTransport {
        ItemCommandTransport::new(item_id, true, Vec::new(), to, cost, price, prereq, menus, consumes)
    }

    /// Fired only from `entries`, spending `consumes` on each use; panics when `entries` are empty.
    pub fn spending_at(
        item_id: i32,
        entries: Vec<Point>,
        to: Point,
        cost: i32,
        prereq: Prereq,
        menus: Vec<Vec<String>>,
        consumes: &[Consumed],
    ) -> ItemCommandTransport {
        if entries.is_empty() {
            panic!("a place-bound item use needs at least one entry tile");
        }
        ItemCommandTransport::new(item_id, false, entries, to, cost, 0, prereq, menus, consumes)
    }

    #[allow(clippy::too_many_arguments)]
    fn new(
        item_id: i32,
        regional: bool,
        entries: Vec<Point>,
        to: Point,
        cost: i32,
        price: i32,
        prereq: Prereq,
        menus: Vec<Vec<String>>,
        consumes: &[Consumed],
    ) -> ItemCommandTransport {
        let entry_set = entries.iter().copied().collect();
        ItemCommandTransport {
            name: String::new(),
            placement_id: None,
            item_id,
            entries,
            entry_set,
            to,
            cost,
            price,
            prereq,
            menus,
            fares: Fare::always_each(consumes),
            regional,
            note: None,
        }
    }

    pub fn with_note(mut self, note: Option<String>) -> ItemCommandTransport {
        self.note = note;
        self
    }

    pub fn with_placement(mut self, id: &str) -> ItemCommandTransport {
        self.placement_id = Some(id.to_string());
        self
    }
}

impl Transport for ItemCommandTransport {
    fn fares(&self) -> Vec<Fare> {
        self.fares.clone()
    }

    fn prereq(&self) -> Prereq {
        self.prereq.clone()
    }

    fn is_entry(&self, x: i32, y: i32) -> bool {
        if self.regional { TeleportRegion::ITEMS.contains(x, y) } else { self.entry_set.contains(&Point::of(x, y)) }
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn region(&self) -> Option<TeleportRegion> {
        if self.regional { Some(TeleportRegion::ITEMS) } else { None }
    }

    fn destination_from(&self, _from: Point) -> Point {
        self.to
    }

    fn cost(&self) -> i32 {
        self.cost
    }

    fn price(&self) -> i32 {
        self.price
    }

    fn note(&self) -> Option<String> {
        self.note.clone()
    }

    fn cost_override_key(&self) -> String {
        self.placement_id.clone().unwrap_or_else(|| self.name.clone())
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn assign_name(&mut self, name: String) {
        self.name = name;
    }

    fn engage_spec(&self) -> Option<EngageSpec> {
        let command = Action::item_command(self.item_id);
        Some(if self.menus.is_empty() {
            EngageSpec::of(command, Target::SELF)
        } else {
            EngageSpec::of_dialog(command, Target::SELF, self.menus.clone())
        })
    }
}
