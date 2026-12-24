//! `Payload203Generator.generate` (generators/impl/Payload203Generator.java:118-668) under a family's map, as the
//! 196 to 202 generators hand it their packets, with `Payload202Generator`'s friend packets for 196 to 202
//! (Payload202Generator.java:113-137). An `OpcodeOut` the family does not map is not sent at all (:109-116,
//! ActionSender.java:93-111).
//!
//! As for 235, a record carries what the custom generator writes; what `ActionSender` puts in a struct for an
//! authentic client is the caller's to build. What it builds differently for a client of 204 or below is this
//! generator's: "@que@" before a quest message (ActionSender.java:1255-1259), the trade request's text
//! (PlayerTradeHandler.java:175-176), the friend list in one packet and its same-world number
//! (ActionSender.java:510-557, :604), and the global chat's name (ActionSender.java:1315-1316).

use super::revision::Revision;
use crate::fault::{Fault, Kind};
use crate::not_built::unreachable;
use crate::protocol::chat_compression;
use crate::protocol::client_profile::Family;
use crate::protocol::names::{username_to_hash, xp_authentic_wire};
use crate::protocol::outbound::{self, Outbound};
use crate::protocol::outbox::Outbox;
use fastrsc_java::number;
use fastrsc_java::string as jstr;

/// `ItemId.maxAuthentic`.
const MAX_AUTHENTIC_ITEM: i32 = 1289;
/// `Player.MAX_FATIGUE` over 750 (Payload203Generator.java:268-270).
const FATIGUE_UNIT: i32 = 150000 / 750;
/// `MessageType.QUEST`'s id.
const QUEST: i32 = 3;
/// 196 to 202's this world (ActionSender.java:604).
const SAME_WORLD: i32 = 99;
/// The world a friend is said to be on whose world the client cannot show as its number: 196 to 202's, 203's.
const UNNUMBERED: i32 = 255;
const UNNUMBERED_203: i32 = 219;
/// The highest world 203 shows as its number, sent plus 9 below 200.
const LAST_NUMBERED_203: i32 = 190;

pub struct Generator {
    revision: Revision,
    /// The world a friend on this world is said to be on: 255 for 203, 99 for the others, in the bulk list and in an
    /// update alike for these versions (ActionSender.java:512, :604).
    same_world: i32,
}

/// `a[i]`, an error where it throws.
fn at(a: &[i32], i: usize) -> Result<i32, Fault> {
    a.get(i).copied().ok_or_else(|| out_of_bounds(i as i64, a.len()))
}

fn out_of_bounds(i: i64, length: usize) -> Fault {
    Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {length}"))
}

/// `Integer.parseInt(s, radix)`, an error where it throws.
fn parse_int(s: &str, radix: u32) -> Result<i32, Fault> {
    number::parse_int(s, radix).map_err(|_| {
        Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(number::parse_message(s, radix)))
    })
}

impl Generator {
    pub fn of(r: Revision) -> Generator {
        Generator { revision: r, same_world: if r == Revision::R203 { 255 } else { SAME_WORLD } }
    }

    /// The world a friend is shown on (ActionSender.java:532-547, :606-619): none offline, this world's number
    /// online here, another world's online there; 203 adds 9 to any but 0 and 255
    /// (Payload203Generator.java:409-412), the others send it as it is (Payload202Generator.java:124-130). A 204
    /// client, rsc-c's port of it, reads the byte as the friend's status: 0 offline, 255 this world, below 200 "is on
    /// world" it less 9, from 200 "is on classic" it less 219 (rsc-c `src/ui/social-tab.c:252-268`,
    /// `social-tab.h:29-33`). No 196 to 203 client is at hand; upstream sends 196 to 202 the world as it is, with 99
    /// for this world, as 177's, whose client shows any other value as "is on world" it.
    ///
    /// Another world goes out as its number only where the client shows that number: 203's 1 to 190, plus 9; 196 to
    /// 202's 1 to 254 but 99. Any other goes out as 203's 219, "is on classic 0", or the others' 255, "is on world
    /// 255": online and on a world the client cannot number, never offline, this world nor a lower world's number.
    /// A deliberate deviation (design §2, D-friend-world-number): upstream knows one world and casts its number into
    /// the byte (Payload203Generator.java:419-422, Payload202Generator.java:132).
    fn world(&self, f: &outbound::FriendUpdate) -> i32 {
        if (f.online_status & 6) == 0 {
            return 0;
        }
        let world = f.world_number;
        if world == 0 {
            return self.same_world;
        }
        if self.revision == Revision::R203 {
            return if world <= LAST_NUMBERED_203 { world.wrapping_add(9) } else { UNNUMBERED_203 };
        }
        if world >= UNNUMBERED || world == SAME_WORLD { UNNUMBERED } else { world }
    }
}

impl crate::protocol::generator::Generator for Generator {
    /// The bundle's end (248) is the reference's own and goes to every client (reference Player.java:2611).
    fn opcode(&self, p: &Outbound) -> i32 {
        if matches!(p, Outbound::TickEnd(_)) {
            return 248;
        }
        self.revision.wire_of(if matches!(p, Outbound::ExperienceChange(_)) { 33 } else { p.opcode() })
    }

    fn message_writer(&self) -> Family {
        self.revision.family()
    }

    fn write(&self, p: &Outbound, o: &mut Outbox) -> Result<bool, Fault> {
        match p {
            Outbound::Built(b) => {
                o.write(&b.payload);
            }
            Outbound::TickEnd(_) => {}
            Outbound::LogoutConfirm(_) => {}
            Outbound::StopSleep(_) => {}
            Outbound::CantLogout(_) => {}
            Outbound::TradeClose(_) => {}
            Outbound::DuelClose(_) => {}
            Outbound::Quests(q) => quests(o, &q.ids, &q.stages)?,
            Outbound::QuestUpdate(q) => {
                // The whole list once the quest is complete, and nothing before (ActionSender.java:1183-1198).
                let Some(list) = &q.list else {
                    return Ok(false);
                };
                quests(o, &list.ids, &list.stages)?;
            }
            Outbound::InventoryAfterWithdraw(_) => {
                return Ok(false);
            }
            Outbound::ExperienceChange(e) => {
                o.write_byte(e.skill).write_int(xp_authentic_wire(e.xp));
            }
            Outbound::WorldInfo(w) => {
                o.write_short(w.server_index)
                    .write_short(w.plane_width)
                    .write_short(w.plane_height)
                    .write_short(w.plane_floor)
                    .write_short(w.distance_between_floors);
            }
            Outbound::TeleBubble(t) => {
                o.write_byte(if t.grab { 1 } else { 0 }).write_byte(t.dx).write_byte(t.dy);
            }
            Outbound::BankOpen(b) => {
                // The counts as bytes capped at 255, every item after them (Payload203Generator.java:471-481).
                let stored = b.items.len() as i32;
                o.write_byte(if stored > 255 { 255 } else { stored & 0xFF });
                o.write_byte(if b.max_bank_size > 255 { 255 } else { b.max_bank_size & 0xFF });
                for i in &b.items {
                    o.write_short(at(i, 0)?);
                    o.write_unsigned_byte_int(at(i, 1)?);
                }
            }
            // Whether each blocks anything (getPrivacySettingValue, ActionSender.java:119-126).
            Outbound::PrivacySettings(s) => {
                o.write_byte(if s.block_chat != 0 { 1 } else { 0 })
                    .write_byte(if s.block_private != 0 { 1 } else { 0 })
                    .write_byte(if s.block_trade != 0 { 1 } else { 0 })
                    .write_byte(if s.block_duel != 0 { 1 } else { 0 });
            }
            Outbound::Inventory(i) => {
                o.write_byte(i.items.len() as i32);
                for s in &i.items {
                    o.write_short((if s.wielded { 1 << 15 } else { 0 }) | s.id);
                    if s.amount > 0 {
                        o.write_unsigned_byte_int(s.amount);
                    }
                }
            }
            Outbound::InventoryUpdateItem(u) => {
                o.write_byte(u.slot);
                let s = &u.item;
                if s.id == 0 && s.amount == 0 {
                    o.write_short(0).write_short(0).write_int(0);
                } else {
                    o.write_short(s.id.wrapping_add(if s.wielded { 32768 } else { 0 }));
                    if s.amount > 0 {
                        o.write_unsigned_byte_int(s.amount);
                    }
                }
            }
            Outbound::IgnoreList(l) => {
                o.write_byte(l.names.len() as i32);
                for name in &l.names {
                    o.write_long(username_to_hash(name));
                }
            }
            Outbound::Fatigue(f) => {
                o.write_short(f.server_fatigue / FATIGUE_UNIT);
            }
            Outbound::SleepFatigue(f) => {
                o.write_short(f.server_fatigue / FATIGUE_UNIT);
            }
            Outbound::InventoryRemoveItem(r) => {
                o.write_byte(r.slot);
            }
            Outbound::ServerMessage(m) => message(o, m.r#type, &m.message),
            Outbound::ServerMessageFrom(m) => message(o, m.r#type, &m.message),
            Outbound::ServerMessageColoured(m) => message(o, m.r#type, &m.message),
            // An INVENTORY message, before the TRADE type (PlayerTradeHandler.java:175-176).
            Outbound::TradeRequest(t) => text(o, &format!("{}: wishes to trade with you", t.sender)),
            Outbound::Box(b) => {
                if jstr::length(&b.message) > 4975 {
                    // `substring(0, 4975)`, whose `getBytes` writes half a pair as "?".
                    let units: Vec<u16> = b.message.encode_utf16().take(4975).collect();
                    let cut: String = char::decode_utf16(units).map(|c| c.unwrap_or('?')).collect();
                    text(o, &cut);
                } else {
                    text(o, &b.message);
                }
            }
            Outbound::TradeWindow(t) => {
                o.write_short(t.server_index);
            }
            Outbound::TradeAccept(a) => {
                o.write_byte(if a.accepted { 1 } else { 0 });
            }
            Outbound::TradeItems(t) => offer(o, &t.theirs),
            Outbound::TradeConfirm(t) => {
                // A traded id past the authentic items fails the generator, and the packet is not sent
                // (Payload203Generator.java:315-323, ActionSender.java:97-110).
                for i in &t.theirs {
                    if i.id > MAX_AUTHENTIC_ITEM {
                        return Ok(false);
                    }
                }
                o.write_long(username_to_hash(&t.with));
                offer(o, &t.theirs);
                offer(o, &t.mine);
            }
            Outbound::DuelWindow(d) => {
                o.write_short(d.server_index);
            }
            Outbound::DuelSettings(s) => {
                for b in &s.options {
                    o.write_byte(if *b { 1 } else { 0 });
                }
            }
            Outbound::DuelAccept(a) => {
                o.write_byte(if a.accepted { 1 } else { 0 });
            }
            Outbound::DuelOpponentItems(d) => offer(o, &d.items),
            Outbound::DuelConfirm(d) => {
                o.write_long(username_to_hash(&d.with));
                offer(o, &d.theirs);
                offer(o, &d.mine);
                for b in &d.options {
                    o.write_byte(if *b { 1 } else { 0 });
                }
            }
            Outbound::FriendUpdate(f) => {
                o.write_long(username_to_hash(&f.name)).write_byte(self.world(f));
            }
            Outbound::FriendList(l) => {
                o.write_byte(l.friends.len() as i32);
                for f in &l.friends {
                    o.write_long(username_to_hash(&f.name)).write_byte(self.world(f));
                }
            }
            Outbound::EquipmentStats(e) => {
                o.write_byte(e.armour).write_byte(e.aim).write_byte(e.power).write_byte(e.magic).write_byte(e.prayer);
            }
            Outbound::Stats(s) => stats(o, s)?,
            Outbound::Stat(s) => {
                o.write_byte(s.skill).write_byte(s.current).write_byte(s.max).write_int(xp_authentic_wire(s.xp));
            }
            Outbound::Experience(e) => {
                o.write_byte(e.skill).write_int(xp_authentic_wire(e.xp));
            }
            Outbound::PrivateMessage(m) => {
                o.write_long(username_to_hash(&m.name)).write_int(m.sent_count);
                o.write(&chat_compression::compress(&m.message)?);
            }
            // Global chat as a private message from "Global$" and the sender's name (ActionSender.java:1315-1316).
            Outbound::GlobalPrivateMessage(m) => {
                o.write_long(username_to_hash(&format!("Global${}", m.sender))).write_int(m.sent_count);
                o.write(&chat_compression::compress(&m.message)?);
            }
            Outbound::WelcomeInfo(w) => welcome(o, w)?,
            Outbound::ShopOpen(s) => {
                // No stock sensitivity; each item's stock off its base, a byte (Payload203Generator.java:490-502).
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
            Outbound::PlaySound(s) => text(o, &s.name),
            Outbound::PrayersActive(a) => {
                for b in &a.active {
                    o.write_byte(if *b { 1 } else { 0 });
                }
            }
            Outbound::BankUpdate(b) => {
                o.write_byte(b.slot).write_short(b.id).write_unsigned_byte_int(b.amount);
            }
            Outbound::GameSettings(g) => {
                o.write_byte(g.camera).write_byte(g.mouse).write_byte(g.sound);
            }
            Outbound::Menu(m) => {
                let n = m.options.len().min(5);
                o.write_byte(n as i32);
                for option in &m.options[..n] {
                    o.write_byte(jstr::length(option) as i32);
                    text(o, option);
                }
            }
            // A deliberate deviation (design §2, U46), catalogue P7 as 235's: the ticks left, falling by exactly ten a send.
            Outbound::SystemUpdate(u) => {
                o.write_short(u.ticks_left);
            }
            _ => {
                return Err(unreachable(&format!(
                    "{} for a {} client: every payload the family has an opcode for is written above, and send drops \
                     the rest before write",
                    p.name(),
                    self.revision
                )));
            }
        }
        Ok(true)
    }
}

/// SEND_SERVER_MESSAGE (Payload203Generator.java:504-507): the text alone, "@que@" before a quest line.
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

/// The completed flags of the first fifty quest ids (Payload203Generator.java:253-258, ActionSender.java:1158-1178).
fn quests(o: &mut Outbox, ids: &[i32], stages: &[i32]) -> Result<(), Fault> {
    let mut completed = vec![0; ids.len()];
    for (i, &id) in ids.iter().enumerate() {
        let flag = if at(stages, i)? < 0 { 1 } else { 0 };
        let slot = usize::try_from(id).ok().filter(|slot| *slot < completed.len());
        let Some(slot) = slot else {
            return Err(out_of_bounds(i64::from(id), completed.len()));
        };
        completed[slot] = flag;
    }
    for i in 0..50 {
        o.write_byte(at(&completed, i)?);
    }
    Ok(())
}

/// An offer's count, then each item's id and amount (Payload203Generator.java:325-345, :354-360).
fn offer(o: &mut Outbox, items: &[outbound::Offered]) {
    o.write_byte(items.len() as i32);
    for i in items {
        o.write_short(i.id).write_int(i.amount);
    }
}

/// SEND_STATS (Payload203Generator.java:165-228): the authentic eighteen's levels, maxima and experience, the quest
/// points; the prayer and the magic the struct's getters' (:173-174, :193-194).
fn stats(o: &mut Outbox, s: &outbound::Stats) -> Result<(), Fault> {
    for i in 0..18 {
        if i >= s.current.len() {
            return Err(out_of_bounds(i as i64, s.current.len()));
        }
        o.write_byte(s.shown_current(i));
    }
    for i in 0..18 {
        if i >= s.max.len() {
            return Err(out_of_bounds(i as i64, s.max.len()));
        }
        o.write_byte(s.shown_max(i));
    }
    for i in 0..18 {
        let Some(xp) = s.xp.get(i) else {
            return Err(out_of_bounds(i as i64, s.xp.len()));
        };
        o.write_int(xp_authentic_wire(*xp));
    }
    o.write_byte(s.quest_points);
    Ok(())
}

/// SEND_WELCOME_INFO (Payload203Generator.java:516-579), as 235's.
fn welcome(o: &mut Outbox, w: &outbound::WelcomeInfo) -> Result<(), Fault> {
    let ip = w.last_ip.as_str();
    if !ip.contains(':') {
        let split = jstr::split(ip, '.');
        if split.len() == 4 {
            for part in &split {
                o.write_byte(parse_int(part, 10)? & 0xFF);
            }
        } else {
            o.write_int(0);
        }
    } else {
        o.write_byte(6);
        let groups = jstr::split(ip, ':');
        let mut low = [0u8; 3];
        let mut at = low.len() - 1;
        let mut i = groups.len() as i32 - 1;
        while i > 0 && at > 0 {
            // On a group that is no number the byte stays 0.
            if let Ok(v) = number::parse_int(groups[i as usize], 16) {
                low[at] = (v & 0xFF) as u8;
            }
            at -= 1;
            i -= 1;
        }
        o.write(&low);
    }
    o.write_short(w.days_since_login);
    let recovery = w.days_since_recovery_change;
    o.write_byte(if recovery == -1 {
        200
    } else if recovery < 14 {
        recovery
    } else {
        201
    });
    o.write_short(1);
    Ok(())
}
