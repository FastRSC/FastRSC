//! `openrsc.nav.transports.spec.OperateItem`.

use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::item_rub;
use super::rows::{self, OptionKind, RowOption};
use super::transport_spec::{Spec, TransportSpec};
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::item_command_transport::ItemCommandTransport;

/// An item's own command that lands on a fixed tile, with no menu, such as a skillcape's teleport. The item is kept.
/// Gated on carrying it and on [`item_rub::jewellery_allowed`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperateItem {
    pub item_id: i32,
    pub to: Point,
    pub cost: i32,
    pub price: i32,
    pub gate: Prereq,
    pub note: Option<String>,
}

/// Operating `item_id` lands on `to`, at `price` a use ([`Transport::price`]).
pub fn operate(item_id: i32, to: Point, cost: i32, price: i32, options: &[RowOption]) -> Spec {
    rows::allow_only("an item command", options, &[OptionKind::When, OptionKind::CanKillAt, OptionKind::Note]);
    Arc::new(OperateItem { item_id, to, cost, price, gate: rows::gate_of(options), note: rows::note_of(options) })
}

impl TransportSpec for OperateItem {
    fn expand(&self, _env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let allowed = Prereq::fact(item_rub::jewellery_allowed());
        let carried = Prereq::fact(Fact::carried_at_least(self.item_id, 1));
        let all = if self.gate.is_always() {
            Prereq::all(&[allowed, carried])
        } else {
            Prereq::all(&[allowed, self.gate.clone(), carried])
        };
        vec![Box::new(
            ItemCommandTransport::teleport(self.item_id, self.to, self.cost, self.price, all, Vec::new(), &[])
                .with_note(self.note.clone())
                .with_placement(id),
        )]
    }
}
