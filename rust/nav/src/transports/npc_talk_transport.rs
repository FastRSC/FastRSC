//! `openrsc.nav.transports.NpcTalkTransport`.

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;

use crate::eligibility::prereq::Prereq;
use crate::transport::{Consumed, Fare, Transport};
use crate::transports::engage_spec::{Action, EngageSpec, Npcs, Target};

/// Talk to one of a set of NPCs from a stated tile, or use an item or a command on one, answer the menus, and be
/// moved to a fixed tile. `menu_answers` holds one keyword group per menu; each menu is answered by the first group
/// that matches one of its options.
#[derive(Clone, Debug)]
pub struct NpcTalkTransport {
    name: String,
    placement_id: Option<String>,

    npc_ids: Vec<i32>,
    server_indexes: Vec<i32>,

    entry_tiles: Vec<Point>,
    dest_x: i32,
    dest_y: i32,
    menu_answers: Vec<Vec<String>>,
    prereq: Prereq,

    cost: i32,
    price: i32,
    note: Option<String>,
    fares: Vec<Fare>,
    use_item_id: i32,
    npc_command: Option<Action>,
}

impl NpcTalkTransport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        npc_ids: Vec<i32>,
        entry_tiles: Vec<Point>,
        dest_x: i32,
        dest_y: i32,
        menu_answers: Vec<Vec<String>>,
        prereq: Prereq,
        cost: i32,
        note: Option<String>,
    ) -> NpcTalkTransport {
        NpcTalkTransport {
            name: String::new(),
            placement_id: None,
            npc_ids,
            server_indexes: Vec::new(),
            entry_tiles,
            dest_x,
            dest_y,
            menu_answers,
            prereq,
            cost,
            price: 0,
            note,
            fares: Vec::new(),
            use_item_id: -1,
            npc_command: None,
        }
    }

    pub fn priced(mut self, price: i32) -> NpcTalkTransport {
        self.price = price;
        self
    }

    pub fn consuming(mut self, item_id: i32, count: i32) -> NpcTalkTransport {
        self.fares = vec![Fare::always(Consumed::new(item_id, i64::from(count)))];
        self
    }

    /// Engages the spawns of this transport's NPC ids whose roam box, widened by `pad` tiles, covers an entry. Does
    /// nothing once spawns are set, and leaves none set when no spawn qualifies.
    pub fn derive_spawns(&mut self, sd: &ServerData, pad: i32) {
        if !self.server_indexes.is_empty() {
            return;
        }
        let mut found = Vec::new();
        for sp in sd.npc_spawns() {
            if !self.npc_ids.contains(&sp.id) {
                continue;
            }
            if self.entry_tiles.iter().any(|e| sp.within(e.x, e.y, pad)) {
                found.push(sp.server_index);
            }
        }
        if !found.is_empty() {
            self.server_indexes = found;
        }
    }

    /// Engages by using `item_id` on the NPC rather than talking to it. Returns `self`.
    pub fn using_item(mut self, item_id: i32) -> NpcTalkTransport {
        self.use_item_id = item_id;
        self
    }

    /// Engages by the NPC's command 1 or 2 rather than talking to it; panics on any other.
    pub fn using_command(mut self, command: i32) -> NpcTalkTransport {
        self.npc_command = Some(Action::npc_command(command));
        self
    }

    pub fn with_placement(mut self, id: &str) -> NpcTalkTransport {
        self.placement_id = Some(id.to_string());
        self
    }

    fn target(&self) -> Target {
        Target::Npcs(Npcs { server_indexes: self.server_indexes.clone(), npc_ids: self.npc_ids.clone() })
    }
}

impl Transport for NpcTalkTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entry_tiles.iter().any(|t| t.x == x && t.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        self.entry_tiles.clone()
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

    fn price(&self) -> i32 {
        self.price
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
        if let Some(command) = &self.npc_command {
            return Some(if self.menu_answers.is_empty() {
                EngageSpec::of(command.clone(), self.target())
            } else {
                EngageSpec::of_dialog(command.clone(), self.target(), self.menu_answers.clone())
            });
        }
        Some(EngageSpec::of_dialog(
            if self.use_item_id >= 0 { Action::use_item(self.use_item_id) } else { Action::INTERACT_1 },
            self.target(),
            self.menu_answers.clone(),
        ))
    }
}
