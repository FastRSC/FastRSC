//! `Payload177Generator.generate` (generators/impl/Payload177Generator.java:120-661) and the 115 and 140 generators
//! it was copied from, each under its family's map. An `OpcodeOut` the family does not map is not sent at all
//! (:110-117, ActionSender.java:93-111).
//!
//! Against 203's: no private message count, the friend's world a byte as it is, the welcome screen's days as ints and
//! no unread messages, and no system update. 140 sends an inventory id past the client's items as 0
//! (Payload140Generator.java:432-435). 115 has neither the sleep packets, the message boxes, the sounds, the bubbles
//! nor the welcome screen, sends sixteen skills and two game settings, no bank size, a friend on this world as world
//! 10, and codes chat in [`chat115`] (Payload115Generator.java:150-206, :246-250, :358-372, :419-428, :455-459).
//!
//! What `ActionSender` builds differently for these clients is this generator's: "@que@" before a quest message
//! (ActionSender.java:1255-1259), the trade request's text (PlayerTradeHandler.java:175-176), the friend list in one
//! packet with 99 for this world (ActionSender.java:510-557, :604), and the global chat's name: 177's "Global" with
//! the sender in brackets, 115 and 140's "Global$" and the sender (ActionSender.java:1304-1316).

use super::chat115;
use super::revision::Revision;
use crate::fault::{Fault, Kind};
use crate::not_built::unreachable;
use crate::protocol::chat_compression;
use crate::protocol::client_profile::Family;
use crate::protocol::names::{username_to_hash, xp_authentic_wire};
use crate::protocol::outbound::{self, Outbound};
use crate::protocol::outbox::Outbox;
use fastrsc_java::number as jnum;
use fastrsc_java::string as jstr;

/// `ItemId.maxAuthentic`.
const MAX_AUTHENTIC_ITEM: i32 = 1289;
/// `Player.MAX_FATIGUE` over 750 (Payload177Generator.java:267-271).
const FATIGUE_UNIT: i32 = 150000 / 750;
/// `MessageType.QUEST`'s id.
const QUEST: i32 = 3;
/// The world a friend on this world is said to be on, in the bulk list and in an update (ActionSender.java:512, :604).
const SAME_WORLD: i32 = 99;
/// 115's own value for this world (Payload115Generator.java:364, :371).
const SAME_WORLD_115: i32 = 10;
/// The world a friend is said to be on whose world the client cannot show as its number.
const UNNUMBERED: i32 = 255;

pub struct Generator {
    revision: Revision,
}

impl Generator {
    pub fn of(r: Revision) -> Generator {
        Generator { revision: r }
    }

    /// The family's chat code: 115's words (Payload115Generator.java:458), else [`chat_compression`]'s.
    pub(crate) fn chat(&self, message: &str) -> Result<Vec<u8>, Fault> {
        if self.revision == Revision::R115 {
            Ok(chat115::encode(message, chat115::generator_words()))
        } else {
            chat_compression::compress(message)
        }
    }

    /// The world a friend is shown on (ActionSender.java:532-547, :606-619): none offline, 99 online here, another
    /// world's online there; 115 shows 99 as 10 (Payload115Generator.java:364, :371). The 177 client reads the byte
    /// as the friend's status: 0 offline, 99 this world, any other "is on world" that number (mudclient177-deob
    /// `GameConnection.java:463`, :506, `mudclient.java:11138-11146`); no 115 or 140 client is at hand, and upstream
    /// sends them alike.
    ///
    /// Another world goes out as its number only where the client shows that number: 1 to 254, but the value the
    /// family reads as this world. Any other goes out as 255, "is on world 255", online and on a world the client
    /// cannot number: never offline, which would also bar a message (:11239), nor this world, nor a lower world's
    /// number.
    /// A deliberate deviation (design §2, D-friend-world-number): upstream knows one world and casts its number into
    /// the byte (Payload177Generator.java:416).
    fn world(&self, f: &outbound::FriendUpdate) -> i32 {
        if (f.online_status & 6) == 0 {
            return 0;
        }
        let here = if self.revision == Revision::R115 { SAME_WORLD_115 } else { SAME_WORLD };
        let world = f.world_number;
        if world == 0 {
            return here;
        }
        if world >= UNNUMBERED || world == here || world == SAME_WORLD { UNNUMBERED } else { world }
    }
}

impl crate::protocol::generator::Generator for Generator {
    /// The bundle's end (248) is the reference's own and goes to every client (reference Player.java:2611), after a
    /// bundle holding a wire 79, which none of these families' maps sends.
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
        let revision = self.revision;
        let r115 = revision == Revision::R115;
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
                // The counts as bytes capped at 255, 115 without the bank's size (Payload177Generator.java:464-474).
                let stored = b.items.len() as i32;
                o.write_byte(if stored > 255 { 255 } else { stored & 0xFF });
                if !r115 {
                    o.write_byte(if b.max_bank_size > 255 { 255 } else { b.max_bank_size & 0xFF });
                }
                for i in &b.items {
                    o.write_short(at(i, 0)?).write_unsigned_byte_int(at(i, 1)?);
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
                    let id = if revision == Revision::R140 && s.id > 736 { 0 } else { s.id };
                    o.write_short((if s.wielded { 1 << 15 } else { 0 }) | id);
                    if s.amount > 0 {
                        o.write_unsigned_byte_int(if r115 { s.amount & 0xFFFF } else { s.amount });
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
                    let units: Vec<u16> = b.message.encode_utf16().take(4975).collect();
                    o.write(&utf8(&units));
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
                // (Payload177Generator.java:315-322, ActionSender.java:97-110).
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
            Outbound::Stats(s) => stats(o, s, if r115 { 16 } else { 18 })?,
            Outbound::Stat(s) => {
                o.write_byte(s.skill).write_byte(s.current).write_byte(s.max).write_int(xp_authentic_wire(s.xp));
            }
            Outbound::Experience(e) => {
                o.write_byte(e.skill).write_int(xp_authentic_wire(e.xp));
            }
            Outbound::PrivateMessage(m) => {
                o.write_long(username_to_hash(&m.name));
                o.write(&self.chat(&m.message)?);
            }
            Outbound::GlobalPrivateMessage(m) => {
                // ActionSender.java:1304-1316: 177's "Global" with the sender in brackets, the others' "Global$" and
                // the sender.
                if revision == Revision::R177 {
                    o.write_long(username_to_hash("Global"));
                    o.write(&self.chat(&format!("[{}]: {}", m.sender, m.message))?);
                } else {
                    o.write_long(username_to_hash(&format!("Global${}", m.sender)));
                    o.write(&self.chat(&m.message)?);
                }
            }
            Outbound::WelcomeInfo(w) => welcome(o, w)?,
            Outbound::ShopOpen(s) => {
                // No stock sensitivity; each item's stock off its base, a byte (Payload177Generator.java:483-495).
                o.write_byte(s.ids.len() as i32)
                    .write_byte(if s.general { 1 } else { 0 })
                    .write_byte(s.sell_modifier)
                    .write_byte(s.buy_modifier);
                for i in 0..s.ids.len() {
                    o.write_short(s.ids[i]).write_short(at(&s.amounts, i)?);
                    o.write_byte((-127).max((at(&s.base_amounts, i)?.wrapping_sub(at(&s.amounts, i)?)).min(127)));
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
                o.write_byte(g.camera).write_byte(g.mouse);
                if !r115 {
                    o.write_byte(g.sound);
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
                    "{} for a {} client: every payload the family has an opcode for is written above, and send drops \
                     the rest before write",
                    p.name(),
                    revision.name()
                )));
            }
        }
        Ok(true)
    }
}

/// `a[i]`, which throws past the array's end.
fn at(a: &[i32], i: usize) -> Result<i32, Fault> {
    a.get(i)
        .copied()
        .ok_or_else(|| Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", a.len())))
}

/// `String.getBytes(UTF_8)` of UTF-16 units: a surrogate without its pair is a '?'.
fn utf8(units: &[u16]) -> Vec<u8> {
    char::decode_utf16(units.iter().copied()).map(|c| c.unwrap_or('?')).collect::<String>().into_bytes()
}

/// SEND_SERVER_MESSAGE (Payload177Generator.java:497-500): the text alone, "@que@" before a quest line.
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

/// The completed flags of the first fifty quest ids (Payload177Generator.java:253-258, ActionSender.java:1158-1178).
fn quests(o: &mut Outbox, ids: &[i32], stages: &[i32]) -> Result<(), Fault> {
    let mut completed = vec![0; ids.len()];
    for (i, &id) in ids.iter().enumerate() {
        let stage = at(stages, i)?;
        if id < 0 || id as usize >= completed.len() {
            return Err(Fault::index_out_of_bounds(format!("Index {id} out of bounds for length {}", completed.len())));
        }
        completed[id as usize] = if stage < 0 { 1 } else { 0 };
    }
    for i in 0..50 {
        o.write_byte(at(&completed, i)?);
    }
    Ok(())
}

/// An offer's count, then each item's id and amount (Payload177Generator.java:326-345, :354-360).
fn offer(o: &mut Outbox, items: &[outbound::Offered]) {
    o.write_byte(items.len() as i32);
    for i in items {
        o.write_short(i.id).write_int(i.amount);
    }
}

/// SEND_STATS (Payload177Generator.java:165-228): the first `skills` of the authentic eighteen's levels, maxima and
/// experience, 115 without agility and thieving; the quest points. The prayer and the magic are the struct's getters'
/// (Payload177Generator.java:173-174, :193-194, Payload140Generator.java:172-173, :192-193,
/// Payload115Generator.java:158-159, :176-177).
fn stats(o: &mut Outbox, s: &outbound::Stats, skills: usize) -> Result<(), Fault> {
    for i in 0..skills {
        o.write_byte(s.shown_current(i));
    }
    for i in 0..skills {
        o.write_byte(s.shown_max(i));
    }
    for i in 0..skills {
        let xp =
            s.xp.get(i).copied().ok_or_else(|| {
                Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", s.xp.len()))
            })?;
        o.write_int(xp_authentic_wire(xp));
    }
    o.write_byte(s.quest_points);
    Ok(())
}

/// SEND_WELCOME_INFO (Payload177Generator.java:508-572): the days since the last login and to the recovery questions'
/// change as ints, then the last IP as four bytes, 203's way.
fn welcome(o: &mut Outbox, w: &outbound::WelcomeInfo) -> Result<(), Fault> {
    o.write_int(w.days_since_login);
    let recovery = w.days_since_recovery_change;
    o.write_int(if recovery == -1 {
        -1
    } else if recovery < 14 {
        14 - recovery
    } else {
        -1
    });
    let ip = w.last_ip.as_str();
    if !ip.contains(':') {
        let split = jstr::split(ip, '.');
        if split.len() == 4 {
            for part in &split {
                let v = jnum::parse_int(part, 10).map_err(|_| {
                    Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(jnum::parse_message(part, 10)))
                })?;
                o.write_byte(v & 0xFF);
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
            let slot = at;
            at -= 1;
            // the byte stays 0
            if let Ok(v) = jnum::parse_int(groups[i as usize], 16) {
                low[slot] = (v & 0xFF) as u8;
            }
            i -= 1;
        }
        o.write(&low);
    }
    Ok(())
}
