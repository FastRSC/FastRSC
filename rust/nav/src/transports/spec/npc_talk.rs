//! `openrsc.nav.transports.spec.NpcTalk`.

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use super::transport_spec::TransportSpec;
use crate::eligibility::eligibility_inputs::Fact;
use crate::eligibility::prereq::Prereq;
use crate::transport::Transport;
use crate::transports::npc_talk_transport::NpcTalkTransport;

pub const NO_FARE: i32 = -1;

/// Talk to an NPC, answer its menus, and be moved to a fixed tile: ships, gliders, ferrymen. The NPC walks, so
/// `entries` are stated tiles it can be engaged from. `menu` is one keyword group per menu. `fare_item` is [`NO_FARE`]
/// or the item `fare` of which the crossing spends; `shown_item` is the item used on the NPC instead of talking, or
/// `-1`; `npc_command` is 0 to talk, else the NPC's command option 1 or 2; `price` is [`Transport::price`].
///
/// The factories return the record itself, as Java's do, so that [`NpcTalk::priced`] chains on them; a registry
/// wraps it in an `Arc` to use it as a spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpcTalk {
    pub npc_ids: Vec<i32>,
    pub entries: Vec<Point>,
    pub dest_x: i32,
    pub dest_z: i32,
    pub menu: Vec<Vec<String>>,
    pub gate: Prereq,
    pub cost: i32,
    pub fare_item: i32,
    pub fare: i32,
    pub shown_item: i32,
    pub npc_command: i32,
    pub note: Option<String>,
    pub price: i32,
}

impl NpcTalk {
    /// Java's constructor without `price`, which is 0.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        npc_ids: Vec<i32>,
        entries: Vec<Point>,
        dest_x: i32,
        dest_z: i32,
        menu: Vec<Vec<String>>,
        gate: Prereq,
        cost: i32,
        fare_item: i32,
        fare: i32,
        shown_item: i32,
        npc_command: i32,
        note: Option<String>,
    ) -> NpcTalk {
        NpcTalk {
            npc_ids,
            entries,
            dest_x,
            dest_z,
            menu,
            gate,
            cost,
            fare_item,
            fare,
            shown_item,
            npc_command,
            note,
            price: 0,
        }
    }

    /// This crossing, weighing `price` more in a route than its cost.
    pub fn priced(self, price: i32) -> NpcTalk {
        NpcTalk { price, ..self }
    }
}

fn menus(menu: &[&[&str]]) -> Vec<Vec<String>> {
    menu.iter().map(|group| group.iter().map(|k| k.to_string()).collect()).collect()
}

fn check_command(command: i32) {
    if command != 1 && command != 2 {
        panic!("command must be 1 or 2, got {command}");
    }
}

pub fn talk(
    npc_ids: Vec<i32>,
    entries: Vec<Point>,
    dest_x: i32,
    dest_z: i32,
    gate: Prereq,
    cost: i32,
    menu: &[&[&str]],
) -> NpcTalk {
    NpcTalk::new(npc_ids, entries, dest_x, dest_z, menus(menu), gate, cost, NO_FARE, 0, -1, 0, None)
}

/// The NPC's command option `command`, 1 or 2, instead of talking; panics on any other.
pub fn command(
    npc_ids: Vec<i32>,
    entries: Vec<Point>,
    dest_x: i32,
    dest_z: i32,
    gate: Prereq,
    cost: i32,
    command: i32,
) -> NpcTalk {
    check_command(command);
    NpcTalk::new(npc_ids, entries, dest_x, dest_z, Vec::new(), gate, cost, NO_FARE, 0, -1, command, None)
}

/// A paid crossing: carrying `fare` of `fare_item` is the gate, and the crossing spends it.
#[allow(clippy::too_many_arguments)]
pub fn ferry(
    npc_ids: Vec<i32>,
    entries: Vec<Point>,
    dest_x: i32,
    dest_z: i32,
    fare_item: i32,
    fare: i32,
    cost: i32,
    menu: &[&[&str]],
) -> NpcTalk {
    NpcTalk::new(
        npc_ids,
        entries,
        dest_x,
        dest_z,
        menus(menu),
        Prereq::fact(Fact::carried_at_least(fare_item, fare)),
        cost,
        fare_item,
        fare,
        -1,
        0,
        None,
    )
}

/// A [`ferry`] the NPC offers only where `gate` also holds.
#[allow(clippy::too_many_arguments)]
pub fn gated_ferry(
    npc_ids: Vec<i32>,
    entries: Vec<Point>,
    dest_x: i32,
    dest_z: i32,
    fare_item: i32,
    fare: i32,
    gate: Prereq,
    cost: i32,
    menu: &[&[&str]],
) -> NpcTalk {
    NpcTalk::new(
        npc_ids,
        entries,
        dest_x,
        dest_z,
        menus(menu),
        Prereq::all(&[Prereq::fact(Fact::carried_at_least(fare_item, fare)), gate]),
        cost,
        fare_item,
        fare,
        -1,
        0,
        None,
    )
}

/// A [`gated_ferry`] by the NPC's command option `command`, 1 or 2; panics on any other.
#[allow(clippy::too_many_arguments)]
pub fn command_ferry(
    npc_ids: Vec<i32>,
    entries: Vec<Point>,
    dest_x: i32,
    dest_z: i32,
    fare_item: i32,
    fare: i32,
    gate: Prereq,
    cost: i32,
    command: i32,
    menu: &[&[&str]],
) -> NpcTalk {
    check_command(command);
    NpcTalk::new(
        npc_ids,
        entries,
        dest_x,
        dest_z,
        menus(menu),
        Prereq::all(&[Prereq::fact(Fact::carried_at_least(fare_item, fare)), gate]),
        cost,
        fare_item,
        fare,
        -1,
        command,
        None,
    )
}

/// Use `item_id` on the NPC and be moved; the item is spent.
pub fn spend_item(
    npc_ids: Vec<i32>,
    entries: Vec<Point>,
    dest_x: i32,
    dest_z: i32,
    item_id: i32,
    gate: Prereq,
    cost: i32,
) -> NpcTalk {
    NpcTalk::new(
        npc_ids,
        entries,
        dest_x,
        dest_z,
        Vec::new(),
        Prereq::all(&[Prereq::fact(Fact::carried_at_least(item_id, 1)), gate]),
        cost,
        item_id,
        1,
        item_id,
        0,
        None,
    )
}

/// A [`ferry`] whose NPC searches the player before boarding and keeps them ashore while they carry `contraband`, so
/// it is offered only without it.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/karamja/BoatFromKaramja.java#L39>.
#[allow(clippy::too_many_arguments)]
pub fn searched_ferry(
    npc_ids: Vec<i32>,
    entries: Vec<Point>,
    dest_x: i32,
    dest_z: i32,
    fare_item: i32,
    fare: i32,
    contraband: i32,
    cost: i32,
    menu: &[&[&str]],
) -> NpcTalk {
    NpcTalk::new(
        npc_ids,
        entries,
        dest_x,
        dest_z,
        menus(menu),
        Prereq::all(&[
            Prereq::fact(Fact::carried_at_least(fare_item, fare)),
            Prereq::fact(Fact::not_carrying(contraband)),
        ]),
        cost,
        fare_item,
        fare,
        -1,
        0,
        None,
    )
}

/// Use `item_id` on the NPC and be moved; the item is kept.
pub fn show_item(
    npc_ids: Vec<i32>,
    entries: Vec<Point>,
    dest_x: i32,
    dest_z: i32,
    item_id: i32,
    gate: Prereq,
    cost: i32,
) -> NpcTalk {
    NpcTalk::new(
        npc_ids,
        entries,
        dest_x,
        dest_z,
        Vec::new(),
        Prereq::all(&[Prereq::fact(Fact::carried_at_least(item_id, 1)), gate]),
        cost,
        NO_FARE,
        0,
        item_id,
        0,
        None,
    )
}

pub fn npcs(ids: &[i32]) -> Vec<i32> {
    ids.to_vec()
}

pub fn at(x: i32, z: i32) -> Vec<Point> {
    vec![Point::of(x, z)]
}

impl TransportSpec for NpcTalk {
    fn expand(&self, _env: &ServerData, id: &str) -> Vec<Box<dyn Transport>> {
        let mut t = NpcTalkTransport::new(
            self.npc_ids.clone(),
            self.entries.clone(),
            self.dest_x,
            self.dest_z,
            self.menu.clone(),
            self.gate.clone(),
            self.cost,
            self.note.clone(),
        )
        .with_placement(id);
        if self.fare_item != NO_FARE {
            t = t.consuming(self.fare_item, self.fare);
        }
        if self.shown_item >= 0 {
            t = t.using_item(self.shown_item);
        }
        if self.npc_command != 0 {
            t = t.using_command(self.npc_command);
        }
        t = t.priced(self.price);
        vec![Box::new(t)]
    }
}
