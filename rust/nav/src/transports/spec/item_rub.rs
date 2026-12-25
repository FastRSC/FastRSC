//! `openrsc.nav.transports.spec.ItemRub`.

use std::sync::Arc;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::{Spec, TransportSpec};
use crate::charge::Charge;
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Transport};
use crate::transports::item_command_transport::ItemCommandTransport;
use crate::transports::spell_transport::SpellTransport;

/// What spending a charge weighs ([`Transport::price`]): fifty walked tiles.
pub const CHARGE_PRICE: i32 = 500;

/// Rub a charged item anywhere in [`fastrsc_game_data::geometry::TeleportRegion::ITEMS`] and answer its menu with
/// `keywords`, landing on `to`, for one of its `charge`. The gate is carrying the item, the jewellery opt-in, and the
/// refusals every teleport shares ([`SpellTransport`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemRub {
    pub charge: Charge,
    pub keywords: Vec<String>,
    pub to: Point,
    pub cost: i32,
}

/// Java's `JEWELLERY_ALLOWED`: the account's opt-in to item teleports, which every item teleport requires.
pub fn jewellery_allowed() -> Fact {
    Fact::teleport_jewellery_allowed()
}

fn rub_here() -> [Fact; 4] {
    [
        jewellery_allowed(),
        SpellTransport::not_holding_ana(),
        SpellTransport::not_carrying_plague_sample(),
        SpellTransport::not_carrying_karamja_rum(),
    ]
}

pub fn rub(charge: Charge, to: Point, cost: i32, keywords: &[&str]) -> Spec {
    Arc::new(ItemRub { charge, keywords: keywords.iter().map(|k| k.to_string()).collect(), to, cost })
}

impl TransportSpec for ItemRub {
    fn expand(&self, _env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let mut facts: Vec<Prereq> = rub_here().into_iter().map(Prereq::fact).collect();
        let item_id = self.charge.item();
        facts.push(Prereq::fact(Fact::carried_at_least(item_id, 1)));
        let gate = Prereq::all(&facts);
        vec![Box::new(
            ItemCommandTransport::teleport(
                item_id,
                self.to,
                self.cost,
                CHARGE_PRICE,
                gate,
                vec![self.keywords.clone()],
                &[Consumed::of_charge(self.charge, 1)],
            )
            .with_placement(id),
        )]
    }
}
