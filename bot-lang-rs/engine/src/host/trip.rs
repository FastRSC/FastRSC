//! A trip to something the bot opens (`bot.openBank`, `bot.ensureLoadout`'s trip, loadout.rs; `bot.openShop`,
//! shop.rs) or to a tile (`bot.walkTo`): the route followed a step a call (`route_to`, as `bot.route` steps it), and at
//! its end what opens it asked for, its menu answered.
//!
//! Each call derives what to send from what the bot sees, and sends it again each tick until what it opens is open:
//! no tick waits on an answer. Asked again while the server is still answering, the server drops the ask: a plugin
//! running keeps the player busy (ScriptContext.java:402, :418), and a busy player's walk, talk, NPC command or scenery
//! command does nothing (WalkRequest.java:24-28, NpcTalkTo.java:28-31, NpcCommand.java:24-26,
//! GameObjectAction.java:33-35). A player's packets are handled before its plugins run in its tick
//! (Player.java:2413-2423, PluginTask.java:43), so an ask made while the bot saw the plugin still running reaches the
//! server while it runs, and is dropped there, even on the tick the plugin opens the window and ends. Only an open menu
//! is cancelled by an ask: any packet but an answer, chat, a private message, the combat style or a setting cancels it
//! and the player's busy (PayloadProcessorManager.java:175-188, Player.java:2671-2676). So a menu shown is answered,
//! never asked over.

use super::*;
use bot_lang::api::LOADOUT_PACKET;
use bot_view::FLAG_MENU;

/// The packet of a click on a door, a crossing's scenery or its NPC.
fn door_packet(d: Door, op: u8) -> Packet {
    match d.kind {
        K_WALL => Packet::Wall { x: d.x, y: d.y, dir: d.dir, op },
        K_NPC => Packet::NpcCommand { npc: d.x, op },
        _ => Packet::Scenery { x: d.x, y: d.y, op },
    }
}

impl<S: Seat> Host<'_, '_, S> {
    /// `bot.walkTo(x, y)`: done standing on the tile out of a fight; else the route's next step toward it
    /// (`trip_step`), an idle where it waits, and a warning where no route goes there. In a fight the step is sent all
    /// the same, which the game breaks the fight off for once it lets it. Its inputs are those of `bot.x == x &&
    /// bot.y == y` and, on the tile, of the fight, so a step that leaves the answer as it was wakes no run.
    pub(super) fn walk_to(&mut self, cx: &mut Cx<Packet>, a: &[V]) -> Made<Packet> {
        let (x, y) = (a.first().map_or(f64::NAN, num), a.get(1).map_or(f64::NAN, num));
        let v = self.view;
        let on = |h: &mut Self, name: Name, at: f64, n: u16| {
            let holds = n as f64 == at;
            let a = Own { name, skill: None, lin: None };
            h.compared(Compared::Num { a, op: CompareOp::Eq, rhs: at.to_bits() }, holds);
            holds
        };
        if on(self, Name::X, x, v.x) && on(self, Name::Y, y, v.y) {
            self.note(bit(part::ME));
            if v.opponent == NONE16 && self.seat.player_opponent().is_none() {
                return Made::Done;
            }
        }
        let world = &self.realm.map;
        let what = format!("({x}, {y})");
        if !(x >= 0.0 && y >= 0.0 && (x as u32) < world.width && (y as u32) < world.height) {
            return Made::Warn(cx.text(&format!("No route to {what}")));
        }
        self.trip_step(cx, (x as u16, y as u16), &what).unwrap_or_else(|| self.idle(cx, "on the way"))
    }

    /// A packet of the trip's, charged as one (`LOADOUT_PACKET`).
    pub(super) fn trip_packet(&mut self, cx: &mut Cx<Packet>, out: &mut Vec<(Packet, V)>, packet: Packet, why: String) {
        cx.charge(LOADOUT_PACKET);
        let why = cx.text(&why);
        out.push((packet, why));
    }

    /// The trip's next move along its route to `goal` (`route_to`): its step's packets, or a warning where no route
    /// goes to `what`; `None` where the route waits, at the goal or on the way.
    pub(super) fn trip_step(&mut self, cx: &mut Cx<Packet>, goal: (u16, u16), what: &str) -> Option<Made<Packet>> {
        cx.charge(host_cost(Name::Route));
        let step = match self.route_to(cx, goal) {
            Value::Handle { kind: ROUTE, id, .. } => self.routes.get(id as usize).copied(),
            _ => None,
        };
        let Some(step) = step else { return Some(Made::Warn(cx.text(&format!("No route to {what}")))) };
        let mut out = Vec::new();
        let crossing = || "the way's crossing".to_owned();
        match step {
            RouteStep::Walk(x, y, door) => {
                self.trip_packet(cx, &mut out, Packet::Walk { x, y }, format!("to ({x}, {y})"));
                if let Some(d) = door {
                    self.trip_packet(cx, &mut out, door_packet(d, 1), format!("the door at ({}, {})", d.x, d.y));
                }
            }
            RouteStep::NpcBlocking { npc, .. } => {
                self.trip_packet(cx, &mut out, Packet::Attack { npc }, "what is in the way".to_owned())
            }
            RouteStep::Wait => return None,
            RouteStep::Interact { kind, x, y, dir, command } => {
                self.trip_packet(cx, &mut out, door_packet(Door { kind, x, y, dir }, command), crossing())
            }
            RouteStep::Talk(npc) => self.trip_packet(cx, &mut out, Packet::Talk { npc }, crossing()),
            RouteStep::Answer(option) => self.trip_packet(cx, &mut out, Packet::Answer { option }, crossing()),
            RouteStep::Equip(slot) => self.trip_packet(cx, &mut out, Packet::Equip { slot }, crossing()),
            RouteStep::Unequip((kind, slot)) => {
                self.trip_packet(cx, &mut out, Packet::Unequip { slot, worn: kind == WORN }, crossing())
            }
            RouteStep::Use { item, on } => {
                let on = match on.kind {
                    K_WALL => On::Wall { x: on.x, y: on.y, dir: on.dir },
                    K_NPC => On::Npc(on.x),
                    _ => On::Scenery { x: on.x, y: on.y },
                };
                self.trip_packet(cx, &mut out, Packet::Use { slot: item.1, worn: item.0 == WORN, on }, crossing())
            }
            RouteStep::Cast { spell, on } => {
                self.trip_packet(cx, &mut out, Packet::Cast { spell, on: on.map(|d| (d.x, d.y)) }, crossing())
            }
            RouteStep::ItemCommand((kind, slot)) => {
                let p = Packet::ItemCommand { slot, worn: kind == WORN, command: 0 };
                self.trip_packet(cx, &mut out, p, crossing())
            }
            RouteStep::UseOnItem { item, on } => {
                let p = Packet::Use { slot: item.1, worn: item.0 == WORN, on: On::Slot(on.1) };
                self.trip_packet(cx, &mut out, p, crossing())
            }
            RouteStep::Buy { item, amount } => {
                let p = Packet::Buy { item, amount: amount as u32 };
                self.trip_packet(cx, &mut out, p, crossing())
            }
        }
        Some(Made::Packets(out))
    }

    pub(super) fn idle(&mut self, cx: &mut Cx<Packet>, why: &str) -> Made<Packet> {
        let why = cx.text(why);
        Made::Packet { packet: Packet::Idle, why, idle: true }
    }

    /// The trip's conversation: a menu shown of an NPC of `ids` (every NPC where none are given), answered with its
    /// option that is one of the answers `opens` gives of that NPC's def, which open what the trip opens; for a menu of
    /// no NPC known, one any of `ids`' is, or with no `ids` one of `any`, every NPC's answers each once. `None`
    /// otherwise: another NPC's menu is the trip's next packet's to cancel.
    pub(super) fn trip_talk(
        &mut self,
        cx: &mut Cx<Packet>,
        opens: fn(&data::NpcDef) -> Option<&Vec<String>>,
        ids: Option<&[i32]>,
        any: &[String],
    ) -> Option<Made<Packet>> {
        let v = self.view;
        if v.flags & FLAG_MENU == 0 {
            return None;
        }
        let npcs = &self.realm.defs.npcs;
        let asked = |id: usize| ids.is_none_or(|ids| ids.contains(&(id as i32)));
        let answers = |id: usize| npcs.get(id).filter(|_| asked(id)).and_then(opens);
        let theirs: Vec<&[String]> = if v.menu_npc == NONE16 {
            match ids {
                Some(ids) => ids.iter().filter_map(|&id| answers(id as usize)).map(|a| &a[..]).collect(),
                None => vec![any],
            }
        } else {
            let id = v.npcs.iter().find(|n| n.index == v.menu_npc)?.id;
            answers(id as usize).into_iter().map(|a| &a[..]).collect()
        };
        let (o, text) = v.menu().enumerate().find(|(_, o)| theirs.iter().any(|a| a.iter().any(|w| w == o)))?;
        let text = text.to_owned();
        Some(self.trip_made(cx, Packet::Answer { option: o as u8 }, |s| s.push_str(&text)))
    }

    /// A packet the trip asks with at its end (a talk, a command, an answer): the script runs again next tick, and the
    /// trip derives its command anew from what the bot sees then.
    pub(super) fn trip_made(
        &mut self,
        cx: &mut Cx<Packet>,
        packet: Packet,
        why: impl FnOnce(&mut String),
    ) -> Made<Packet> {
        self.note(bit(part::NOW));
        self.made(cx, packet, why)
    }
}
