//! `Payload38Generator.generate` (generators/impl/Payload38Generator.java:72-366) under 38's map. It is 69's
//! (Payload69Generator.java:77-390, `rev69::Generator`) but for four packets, and an `OpcodeOut` the map lacks is not
//! sent at all (:61-69, ActionSender.java:93-111).
//!
//! - The inventory is the player's: per item its id with the wielded flag in bit 15, then its amount in a short, 0
//!   for an item neither stackable nor noted (:227-235, ActionSender.java:967-997). No SEND_INVENTORY_SIZE goes
//!   before it, which 69 alone is sent (ActionSender.java:970-974).
//! - The stats are nineteen skills by their retro names, the current levels then the maxima, no experience and no
//!   quest points (:108-152), as `sendStats` fills them by the world's skill names (ActionSender.java:1382-1657),
//!   `StatInfoStruct`'s getters reading them: see `stats`.
//! - The equipment stats end with the hiding points (:161), always 1 (Player.java:1645-1650).
//! - The world info has no server index (:262-268).

use super::revision;
use crate::fault::Fault;
use crate::protocol::client_profile::Family;
use crate::protocol::outbound::{self, Outbound};
use crate::protocol::outbox::Outbox;
use crate::protocol::rev69;
use crate::protocol::rev69::generator::at;

pub struct Generator;

// The authentic eighteen skills' ids (constants/Skills.java:210-238), the only table a login is served with.
const ATTACK: usize = 0;
const DEFENSE: usize = 1;
const STRENGTH: usize = 2;
const HITS: usize = 3;
const RANGED: usize = 4;
const COOKING: usize = 7;
const WOODCUT: usize = 8;
const FIREMAKING: usize = 11;
const CRAFTING: usize = 12;
const SMITHING: usize = 13;
const MINING: usize = 14;
const HERBLAW: usize = 15;
const THIEVING: usize = 17;

impl crate::protocol::generator::Generator for Generator {
    /// The bundle's end (248) is the reference's own and goes to every client (reference Player.java:2611), after a
    /// bundle holding a wire 79, which 38's map never sends.
    fn opcode(&self, p: &Outbound) -> i32 {
        if matches!(p, Outbound::TickEnd(_)) {
            return 248;
        }
        if matches!(p, Outbound::LogoutConfirm(_)) {
            return revision::wire_of(131);
        }
        revision::wire_of(p.opcode())
    }

    fn message_writer(&self) -> Family {
        Family::R38
    }

    fn write(&self, p: &Outbound, o: &mut Outbox) -> Result<bool, Fault> {
        match p {
            Outbound::Inventory(i) => {
                for s in &i.items {
                    o.write_short((if s.wielded { 1 << 15 } else { 0 }) | s.id).write_short(s.amount & 0xFFFF);
                }
            }
            Outbound::WorldInfo(w) => {
                o.write_short(w.plane_width)
                    .write_short(w.plane_height)
                    .write_short(w.plane_floor)
                    .write_short(w.distance_between_floors);
            }
            Outbound::EquipmentStats(e) => {
                o.write_byte(e.armour)
                    .write_byte(e.aim)
                    .write_byte(e.power)
                    .write_byte(e.magic)
                    .write_byte(e.prayer)
                    .write_byte(1);
            }
            Outbound::Stats(s) => stats(o, s)?,
            _ => {
                // 69's, for every packet the two write alike.
                return rev69::Generator::write_shared(p, o);
            }
        }
        Ok(true)
    }
}

/// SEND_STATS (:108-152) of the authentic eighteen as `sendStats` files them by name: attack to ranged, then
/// thieving; influence, the quest points' (ActionSender.java:1651-1653), there being no influence skill
/// (StatInfoStruct.java:162-164); the good and the evil prayer each `getCurrentPrayGood`'s mix of the default 1 and
/// the prayer level, which is `getCurrentPrayer`'s (:132-148); the good and the evil magic each the magic level, at
/// least 1 (:150-160); cooking, tailoring at its default 1, woodcutting, firemaking, crafting, smithing, mining and
/// herblaw. The maxima take the higher of the default 1 and the level for the prayers and magics (:166-188).
fn stats(o: &mut Outbox, s: &outbound::Stats) -> Result<(), Fault> {
    let c = &s.current;
    at(c, outbound::Stats::PRAYER)?;
    at(c, outbound::Stats::MAGIC)?;
    let prayer = s.shown_current_prayer();
    let magic = s.shown_current_magic();
    o.write_byte(at(c, ATTACK)?)
        .write_byte(at(c, DEFENSE)?)
        .write_byte(at(c, STRENGTH)?)
        .write_byte(at(c, HITS)?)
        .write_byte(at(c, RANGED)?)
        .write_byte(at(c, THIEVING)?);
    o.write_byte(s.influence).write_byte(prayer).write_byte(prayer).write_byte(magic).write_byte(magic);
    o.write_byte(at(c, COOKING)?)
        .write_byte(1)
        .write_byte(at(c, WOODCUT)?)
        .write_byte(at(c, FIREMAKING)?)
        .write_byte(at(c, CRAFTING)?)
        .write_byte(at(c, SMITHING)?)
        .write_byte(at(c, MINING)?)
        .write_byte(at(c, HERBLAW)?);
    let m = &s.max;
    at(m, outbound::Stats::PRAYER)?;
    at(m, outbound::Stats::MAGIC)?;
    let max_prayer = s.shown_max_prayer();
    let max_magic = s.shown_max_magic();
    o.write_byte(at(m, ATTACK)?)
        .write_byte(at(m, DEFENSE)?)
        .write_byte(at(m, STRENGTH)?)
        .write_byte(at(m, HITS)?)
        .write_byte(at(m, RANGED)?)
        .write_byte(at(m, THIEVING)?);
    o.write_byte(s.influence).write_byte(max_prayer).write_byte(max_prayer).write_byte(max_magic).write_byte(max_magic);
    o.write_byte(at(m, COOKING)?)
        .write_byte(1)
        .write_byte(at(m, WOODCUT)?)
        .write_byte(at(m, FIREMAKING)?)
        .write_byte(at(m, CRAFTING)?)
        .write_byte(at(m, SMITHING)?)
        .write_byte(at(m, MINING)?)
        .write_byte(at(m, HERBLAW)?);
    Ok(())
}
