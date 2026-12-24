//! The 69 family's generator (`fastrsc.server.protocol.rev69.Generator`) under 69's map. An `OpcodeOut` the map
//! lacks is not sent at all (ActionSender.java:93-111).
//!
//! - Every inventory is sent after SEND_INVENTORY_SIZE of 35 (ActionSender.java:970-974). The inventory itself is the
//!   player's items, each id in 10 bits, whether it is worn in a bit after a wieldable one and its amount in 16 bits
//!   after a stackable one, by the world's item definitions, bits written with no bit access begun, a
//!   deliberate deviation (design §2, U48).
//! - The stats are sixteen skills' levels and maxima, no experience, then the quest points; the game settings the PK
//!   mode, the camera, the PK changes left and the mouse; the privacy settings the hidden status first and a 0 for
//!   the duel; a trade's amounts are shorts; a friend's status 2 on this world, 1 on another, else 0 (:392-409).
//! - The logout confirmation is the server message "@sys@k" (ActionSender.java:1130-1152).
//! - A private message is the name's hash and the text; the global chat "Global" with the sender coloured in the
//!   text (ActionSender.java:1311-1313).

use super::revision;
use crate::fault::{Fault, Kind};
use crate::not_built::unreachable;
use crate::protocol::client_profile::Family;
use crate::protocol::generator::send_default;
use crate::protocol::names::username_to_hash;
use crate::protocol::outbound::{self, Outbound};
use crate::protocol::outbox::Outbox;
use fastrsc_java::string as jstr;
use fastrsc_world::WorldImage;
use std::sync::Arc;

/// `MessageType.QUEST`'s id.
const QUEST: i32 = 3;
/// The inventory spaces a 69 client is told it has: Yoptin's 35 (ActionSender.java:971-973).
const INVENTORY_SIZE: i32 = 35;
const SEND_INVENTORY_SIZE: i32 = 223;

/// Whether an item of an id is of a kind; an error where the definitions have no such item.
pub type ItemTest = Box<dyn Fn(i32) -> Result<bool, Fault>>;

pub struct Generator {
    wieldable: ItemTest,
    stackable: ItemTest,
}

/// `a[i]`, an error where it throws.
pub(crate) fn at(a: &[i32], i: usize) -> Result<i32, Fault> {
    a.get(i)
        .copied()
        .ok_or_else(|| Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", a.len())))
}

impl Generator {
    /// `wieldable`: whether item `id`'s definition is wieldable; `stackable`: whether it is stackable.
    pub fn new(wieldable: ItemTest, stackable: ItemTest) -> Generator {
        Generator { wieldable, stackable }
    }

    /// A generator for one of a world's 69 clients, its inventory from the world's item definitions.
    pub fn of(image: Arc<WorldImage>) -> Generator {
        let missing = || Fault::new(Kind::Runtime, "java.lang.NullPointerException", None);
        let wearable = image.clone();
        Generator::new(
            Box::new(move |id| wearable.definitions.item(id).map(|d| d.is_wearable).ok_or_else(missing)),
            Box::new(move |id| image.definitions.item(id).map(|d| d.is_stackable).ok_or_else(missing)),
        )
    }

    fn inventory(&self, items: &[outbound::Shown]) -> Result<Vec<u8>, Fault> {
        let mut b = Bits::new();
        for item in items {
            b.write(item.id, 10);
            if (self.wieldable)(item.id)? {
                b.write(if item.wielded { 1 } else { 0 }, 1);
            }
            if (self.stackable)(item.id)? {
                b.write(item.amount, 16);
            }
        }
        Ok(b.bytes())
    }

    /// [`Generator::write`](crate::protocol::generator::Generator::write) of every packet but the inventory, the one
    /// that reads item definitions: what 38's generator shares, writing its own inventory.
    pub fn write_shared(p: &Outbound, o: &mut Outbox) -> Result<bool, Fault> {
        match p {
            Outbound::Built(b) => {
                o.write(&b.payload);
            }
            Outbound::TickEnd(_) => {}
            Outbound::Yoptin(_) => {}
            Outbound::LogoutConfirm(_) => text(o, "@sys@k"),
            Outbound::TradeClose(_) => {}
            Outbound::InventoryAfterWithdraw(_) => {
                return Ok(false);
            }
            Outbound::Inventory(_) => {
                return Err(Fault::illegal_argument(
                    "a 69 inventory reads the item definitions: write, not writeShared",
                ));
            }
            Outbound::WorldInfo(w) => {
                o.write_short(w.server_index)
                    .write_short(w.plane_width)
                    .write_short(w.plane_height)
                    .write_short(w.plane_floor)
                    .write_short(w.distance_between_floors);
            }
            // Whether each blocks anything (getPrivacySettingValue, ActionSender.java:119-126).
            Outbound::PrivacySettings(s) => {
                o.write_byte(if s.hide_status != 0 { 1 } else { 0 })
                    .write_byte(if s.block_chat != 0 { 1 } else { 0 })
                    .write_byte(if s.block_private != 0 { 1 } else { 0 })
                    .write_byte(if s.block_trade != 0 { 1 } else { 0 })
                    .write_byte(0);
            }
            Outbound::GameSettings(g) => {
                o.write_byte(g.pk_mode).write_byte(g.camera).write_byte(g.pk_changes).write_byte(g.mouse);
            }
            Outbound::IgnoreList(l) => {
                o.write_byte(l.names.len() as i32);
                for name in &l.names {
                    o.write_long(username_to_hash(name));
                }
            }
            Outbound::ServerMessage(m) => message(o, m.r#type, &m.message),
            Outbound::ServerMessageFrom(m) => message(o, m.r#type, &m.message),
            Outbound::ServerMessageColoured(m) => message(o, m.r#type, &m.message),
            // An INVENTORY message, before the TRADE type (PlayerTradeHandler.java:175-176).
            Outbound::TradeRequest(t) => text(o, &format!("{}: wishes to trade with you", t.sender)),
            Outbound::TradeWindow(t) => {
                o.write_short(t.server_index);
            }
            Outbound::TradeAccept(a) => {
                o.write_byte(if a.accepted { 1 } else { 0 });
            }
            Outbound::TradeItems(t) => {
                o.write_byte(t.theirs.len() as i32);
                for i in &t.theirs {
                    o.write_short(i.id).write_short(i.amount & 0xFFFF);
                }
            }
            Outbound::FriendUpdate(f) => {
                o.write_long(username_to_hash(&f.name)).write_byte(status(f.online_status));
            }
            Outbound::FriendList(l) => {
                o.write_byte(l.friends.len() as i32);
                for f in &l.friends {
                    o.write_long(username_to_hash(&f.name)).write_byte(status(f.online_status));
                }
            }
            Outbound::EquipmentStats(e) => {
                o.write_byte(e.armour).write_byte(e.aim).write_byte(e.power).write_byte(e.magic).write_byte(e.prayer);
            }
            // The struct's fields, where every other family writes the prayer and the magic through its getters
            // (Payload69Generator.java:121-122, :139-140): a magic of 0 is 0 here, 1 there.
            Outbound::Stats(s) => {
                for i in 0..16 {
                    o.write_byte(at(&s.current, i)?);
                }
                for i in 0..16 {
                    o.write_byte(at(&s.max, i)?);
                }
                o.write_byte(s.quest_points);
            }
            Outbound::PrivateMessage(m) => {
                o.write_long(username_to_hash(&m.name));
                text(o, &m.message);
            }
            Outbound::GlobalPrivateMessage(m) => {
                o.write_long(username_to_hash("Global"));
                text(o, &format!("@ora@[@gre@{}@ora@]:@cya@ {}", m.sender, m.message));
            }
            Outbound::ShopOpen(s) => {
                o.write_byte(s.ids.len() as i32)
                    .write_byte(if s.general { 1 } else { 0 })
                    .write_byte(s.sell_modifier)
                    .write_byte(s.buy_modifier);
                for i in 0..s.ids.len() {
                    o.write_short(s.ids[i]);
                    o.write_short(at(&s.amounts, i)?);
                    o.write_byte((-127).max(at(&s.base_amounts, i)?.wrapping_sub(at(&s.amounts, i)?).min(127)));
                }
            }
            Outbound::Menu(m) => {
                let n = m.options.len().min(5);
                o.write_byte(n as i32);
                for option in &m.options[..n] {
                    o.write_byte(jstr::length(option) as i32);
                    text(o, option);
                }
            }
            _ => {
                return Err(unreachable(&format!(
                    "{} for a 69 client: every payload the family has an opcode for is written above, and send drops \
                     the rest before write",
                    p.name()
                )));
            }
        }
        Ok(true)
    }
}

impl crate::protocol::generator::Generator for Generator {
    /// The bundle's end (248) is the reference's own and goes to every client (reference Player.java:2611), after a
    /// bundle holding a wire 79, which 69's map never sends.
    fn opcode(&self, p: &Outbound) -> i32 {
        if matches!(p, Outbound::TickEnd(_)) {
            return 248;
        }
        if matches!(p, Outbound::LogoutConfirm(_)) {
            return revision::wire_of(131);
        }
        if matches!(p, Outbound::Yoptin(_)) {
            return revision::Out::SEND_YOPTIN.wire;
        }
        revision::wire_of(p.opcode())
    }

    /// What every 69 generator's messages are kept under: only the inventory reads a generator's definitions.
    fn message_writer(&self) -> Family {
        Family::R69
    }

    fn send(&self, p: &Outbound, o: &mut Outbox) -> Result<(), Fault> {
        if matches!(p, Outbound::Inventory(_)) {
            o.begin(SEND_INVENTORY_SIZE);
            o.write_byte(INVENTORY_SIZE);
            o.end();
        }
        send_default(self, p, o)
    }

    fn write(&self, p: &Outbound, o: &mut Outbox) -> Result<bool, Fault> {
        if let Outbound::Inventory(i) = p {
            o.write(&self.inventory(&i.items)?);
            return Ok(true);
        }
        Generator::write_shared(p, o)
    }
}

/// `onlineStatusConverter` (Payload69Generator.java:392-409).
fn status(modern: i32) -> i32 {
    match (modern & 6) >> 1 {
        3 => 2,
        2 => 1,
        _ => 0,
    }
}

/// SEND_SERVER_MESSAGE (Payload69Generator.java:276-279): the text alone, "@que@" before a quest line
/// (ActionSender.java:1255-1259).
fn message(o: &mut Outbox, r#type: i32, message: &str) {
    if r#type == QUEST {
        text(o, &format!("@que@{message}"));
    } else {
        text(o, message);
    }
}

/// `PacketBuilder.writeNonTerminatedString`: the bytes, no end (PacketBuilder.java:315-317).
fn text(o: &mut Outbox, s: &str) {
    o.write(s.as_bytes());
}

/// `PacketBuilder.writeBits` from bit 0 of an empty payload, which ends at the last byte a bit reached
/// (PacketBuilder.java:208-241).
struct Bits {
    b: Vec<u8>,
    bit: usize,
}

impl Bits {
    fn new() -> Bits {
        Bits { b: vec![0; 16], bit: 0 }
    }

    fn write(&mut self, value: i32, n: i32) {
        for i in (0..n).rev() {
            let at = self.bit >> 3;
            if at >= self.b.len() {
                self.b.resize(self.b.len() * 2, 0);
            }
            if (value >> i & 1) != 0 {
                self.b[at] |= 0x80 >> (self.bit & 7);
            }
            self.bit += 1;
        }
    }

    fn bytes(mut self) -> Vec<u8> {
        self.b.truncate(self.bit.div_ceil(8));
        self.b
    }
}
