//! `bot.openShop(keepers)`: the shop of the nearest of the keepers the bot can get to opened, as a trip's end
//! (trip.rs): the keeper asked each tick until the shop is open, its menu answered for the shop, and another NPC's
//! conversation no hold.
//!
//! A keeper whose def has a `Trade` command opens its shop by it: the server gives the quick-trade keepers that
//! command where `right_click_trade` is on (EntityHandler.java:346-360), Kimchi's realm (rsccoleslaw.conf:282) and not
//! Radium's (uranium.conf:280), and the command shows the shop at once, the keeper within two tiles once walked up to
//! (AbstractShop.java:22-35, GeneralStore.java:94-102). Any other is talked to and its menu answered with the options
//! its shop plugin opens the shop by, on the realm (`NpcDef::shop`, gamedata/openers.json): only a keeper's menu, and
//! only those options. A keeper the realm's content opens no shop of by a talk, and gives no `Trade`, is warned of.

use super::*;

impl<S: Seat> Host<'_, '_, S> {
    pub(super) fn open_shop(&mut self, cx: &mut Cx<Packet>, a: &[V]) -> Made<Packet> {
        if matches!(self.seat.open(), Open::Shop(_)) {
            return Made::Done;
        }
        cx.charge(host_cost(Name::NearestNpc));
        let ask = self.ask_of(cx, K_NPC, &a[..a.len().min(1)]);
        if let Some(m) = self.trip_talk(cx, |d| d.shop.as_ref(), Some(&ask.ids[..]), &[]) {
            return m;
        }
        let first = ask.ids.first().copied();
        let npc = match self.nearest(cx, ask) {
            Value::Handle { kind: K_NPC, id, .. } => id as u16,
            _ => {
                let name = first.map_or("keeper", |id| self.realm.defs.name(NPC, id));
                return Made::Warn(cx.text(&format!("No {name} in reach")));
            }
        };
        let Some(at) = self.locate(K_NPC, npc as u64) else { return self.idle(cx, "the keeper is gone") };
        let defs = &self.realm.defs;
        let name = defs.name(NPC, at.id as i32).to_owned();
        let packet = match defs.commands(NPC, at.id as i32).iter().position(|c| c.eq_ignore_ascii_case("Trade")) {
            Some(slot) => Packet::NpcCommand { npc, op: if slot == 0 { 1 } else { 2 } },
            None if defs.npcs[at.id as usize].shop.is_some() => Packet::Talk { npc },
            None => return Made::Warn(cx.text(&format!("{name} opens no shop"))),
        };
        self.trip_made(cx, packet, |s| s.push_str(&name))
    }
}
