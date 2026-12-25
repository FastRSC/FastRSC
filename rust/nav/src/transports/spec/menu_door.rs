//! `openrsc.nav.transports.spec.MenuDoor`.

use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::rows::{self, OptionKind, Pays, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::menu_door_transport::{MenuDoorTransport, MenuStep};

/// Open a door or window from `from`, answer the dialogue it starts, and be moved to `to`: one direction of it.
/// `answers` is one keyword group per menu, matched by position when `sequenced`. `fare` is what the crossing spends,
/// or none.
#[derive(Clone, Debug)]
pub struct MenuDoor {
    pub boundary_id: i32,
    pub x: i32,
    pub z: i32,
    pub dir: i32,
    pub from: Point,
    pub to: Point,
    pub answers: Vec<Vec<String>>,
    pub sequenced: bool,
    pub gate: Prereq,
    pub cost: i32,
    pub fare: Option<Pays>,
    pub note: Option<String>,
}

const ALLOWED: &[OptionKind] = &[
    OptionKind::Answers,
    OptionKind::Sequenced,
    OptionKind::When,
    OptionKind::Pays,
    OptionKind::CanKillAt,
    OptionKind::Note,
];

#[allow(clippy::too_many_arguments)]
pub fn menu_door(
    boundary_id: i32,
    x: i32,
    z: i32,
    dir: i32,
    from: Point,
    to: Point,
    cost: i32,
    options: &[RowOption],
) -> Spec {
    rows::allow_only("a menu door", options, ALLOWED);
    Arc::new(MenuDoor {
        boundary_id,
        x,
        z,
        dir,
        from,
        to,
        answers: rows::answers_of(options),
        sequenced: rows::has(OptionKind::Sequenced, options),
        gate: rows::gate_of(options),
        cost,
        fare: rows::pays_of(options),
        note: rows::note_of(options),
    })
}

impl TransportSpec for MenuDoor {
    fn expand(&self, _env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let steps: Vec<MenuStep> = self.answers.iter().map(|a| MenuStep::new(a.clone())).collect();
        let mut t = MenuDoorTransport::new(
            self.boundary_id,
            self.x,
            self.z,
            self.dir,
            self.from.x,
            self.from.y,
            self.to.x,
            self.to.y,
            steps,
            self.gate.clone(),
            self.cost,
            self.note.clone(),
        );
        t.with_placement(id);
        if self.sequenced {
            t.sequenced();
        }
        if let Some(fare) = self.fare {
            t.consuming(fare.item_id, fare.count);
        }
        vec![Box::new(t)]
    }
}
