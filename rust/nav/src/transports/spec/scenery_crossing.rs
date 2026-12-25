//! `openrsc.nav.transports.spec.SceneryCrossing`.

use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::rows::{self, OptionKind, Pays, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::object_interact_transport::ObjectInteractTransport;
use crate::transports::object_menu_transport::ObjectMenuTransport;

/// Operate one object from a stated tile and be moved to a fixed tile: one arm of a gate, cart or ship whose handler
/// lands the player by the side they stand on. The object is taken to stand on `from` unless a `click_at` option
/// places it; `object` is none then. A crossing with no `to` (a rock side [`scenery_to`] was given none for) fails when
/// expanded, where Java's reads the null.
#[derive(Clone, Debug)]
pub struct SceneryCrossing {
    pub object_id: i32,
    pub from: Point,
    pub to: Option<Point>,
    pub object: Option<Point>,
    pub gate: Prereq,
    pub cost: i32,
    pub menu: bool,
    pub answers: Vec<Vec<String>>,
    pub second_command: bool,
    pub awaits_dialog: bool,
    pub fare: Option<Pays>,
    pub use_item_id: i32,
    pub note: Option<String>,
}

/// Click the object, or use an item on it, and be moved. A used item that is spent is debited like a fare, and
/// carrying one use of it is part of the gate.
pub fn scenery(object_id: i32, from: Point, to: Point, cost: i32, options: &[RowOption]) -> Spec {
    scenery_to(object_id, from, Some(to), cost, options)
}

/// [`scenery`] of a landing that may be none, as Java's `scenery` takes a null `to`.
pub fn scenery_to(object_id: i32, from: Point, to: Option<Point>, cost: i32, options: &[RowOption]) -> Spec {
    rows::allow_only(
        "a scenery click",
        options,
        &[
            OptionKind::ClickAt,
            OptionKind::When,
            OptionKind::Pays,
            OptionKind::AwaitsDialog,
            OptionKind::UsesItem,
            OptionKind::CanKillAt,
            OptionKind::Note,
        ],
    );
    let item = match rows::find(OptionKind::UsesItem, options) {
        Some(RowOption::UsesItem { item_id, spend }) => Some((*item_id, *spend)),
        _ => None,
    };
    let mut gate = rows::gate_of(options);
    let mut spend = rows::pays_of(options);
    if let Some((item_id, item_spend)) = item {
        let carried = rows::carrying(item_id, item_spend.max(1));
        gate = if gate.is_always() { carried } else { Prereq::all(&[carried, gate]) };
        spend = if item_spend > 0 { Some(Pays { item_id, count: item_spend }) } else { None };
    }
    Arc::new(SceneryCrossing {
        object_id,
        from,
        to,
        object: rows::click_at_of(options),
        gate,
        cost,
        menu: false,
        answers: Vec::new(),
        second_command: false,
        awaits_dialog: rows::has(OptionKind::AwaitsDialog, options),
        fare: spend,
        use_item_id: item.map_or(-1, |(item_id, _)| item_id),
        note: rows::note_of(options),
    })
}

/// Click the object, with its first or second command, and answer the menus it opens.
pub fn scenery_menu(object_id: i32, from: Point, to: Point, cost: i32, options: &[RowOption]) -> Spec {
    rows::allow_only(
        "a scenery menu",
        options,
        &[
            OptionKind::ClickAt,
            OptionKind::When,
            OptionKind::Pays,
            OptionKind::Answers,
            OptionKind::SecondCommand,
            OptionKind::CanKillAt,
            OptionKind::Note,
        ],
    );
    Arc::new(SceneryCrossing {
        object_id,
        from,
        to: Some(to),
        object: rows::click_at_of(options),
        gate: rows::gate_of(options),
        cost,
        menu: true,
        answers: rows::answers_of(options),
        second_command: rows::has(OptionKind::SecondCommand, options),
        awaits_dialog: false,
        fare: rows::pays_of(options),
        use_item_id: -1,
        note: rows::note_of(options),
    })
}

impl TransportSpec for SceneryCrossing {
    fn expand(&self, _env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let Some(to) = self.to else {
            panic!("scenery crossing {id} of object {} from {} has no landing", self.object_id, self.from);
        };
        if self.menu {
            let at = self.object.unwrap_or(self.from);
            let mut t = ObjectMenuTransport::new(
                self.object_id,
                at.x,
                at.y,
                self.from.x,
                self.from.y,
                to.x,
                to.y,
                self.answers.clone(),
                self.gate.clone(),
                self.cost,
                self.note.clone(),
            );
            t.with_placement(id);
            if self.second_command {
                t.use_command2();
            }
            if let Some(fare) = self.fare {
                t.consuming(fare.item_id, fare.count);
            }
            return vec![Box::new(t)];
        }
        let mut t = ObjectInteractTransport::new(
            self.object_id,
            self.from.x,
            self.from.y,
            to.x,
            to.y,
            self.gate.clone(),
            self.cost,
        );
        t.with_note(self.note.clone()).with_placement(id);
        if let Some(object) = self.object {
            t.at_scenery(object.x, object.y);
        }
        if self.awaits_dialog {
            t.awaits_dialog();
        }
        if self.use_item_id >= 0 {
            t.using_item(self.use_item_id);
        }
        if let Some(fare) = self.fare {
            t.consuming(fare.item_id, fare.count);
        }
        vec![Box::new(t)]
    }
}
