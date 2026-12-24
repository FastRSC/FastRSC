//! `Payload235Generator.generate` (generators/impl/Payload235Generator.java:106-689): each of the engine's
//! outbound packets as a 235 client is sent it. A packet whose opcode is not in the generator's map
//! (:25-93) is not sent at all (:96-103, ActionSender.java:93-111): the custom client's own packets.
//!
//! The records carry what the custom generator writes; what upstream puts in a struct differently for an
//! authentic client (a noted item's placeholder id, a privacy setting's value, a whole quest list for a stage) is
//! the caller's to build, as `ActionSender` does. A record a caller must not send a 235 client throws.

use crate::fault::{Fault, Kind};
use crate::not_built::unreachable;
use crate::protocol::chat_cipher;
use crate::protocol::client_profile::Family;
use crate::protocol::generator::EACH;
use crate::protocol::names::xp_authentic_wire;
use crate::protocol::outbound::{self, Outbound};
use crate::protocol::outbox::Outbox;
use fastrsc_java::number::parse_int;
use fastrsc_java::string as jstr;

pub struct Generator;

/// The opcodes in `Payload235Generator.opcodeMap` (Payload235Generator.java:25-93).
const MAPPED: [bool; 256] = {
    let ops = [
        4, 5, 6, 15, 20, 25, 30, 33, 36, 42, 48, 51, 52, 53, 59, 79, 83, 84, 87, 89, 90, 91, 92, 97, 99, 101, 104, 109,
        111, 114, 117, 120, 123, 128, 131, 137, 149, 153, 156, 159, 162, 165, 172, 176, 182, 183, 189, 191, 194, 203,
        204, 206, 210, 211, 213, 222, 224, 225, 232, 234, 237, 240, 244, 245, 249, 252, 253,
    ];
    let mut mapped = [false; 256];
    let mut i = 0;
    while i < ops.len() {
        mapped[ops[i]] = true;
        i += 1;
    }
    mapped
};

/// `ItemId.maxAuthentic`.
const MAX_AUTHENTIC_ITEM: i32 = 1289;
/// `Player.MAX_FATIGUE` over 750 (Payload235Generator.java:269).
const FATIGUE_UNIT: i32 = 150000 / 750;

impl Generator {
    /// Whether upstream's 235 generator has the opcode.
    pub fn mapped(opcode: i32) -> bool {
        (0..256).contains(&opcode) && MAPPED[opcode as usize]
    }
}

impl crate::protocol::generator::Generator for Generator {
    /// The opcode `p` goes out as: its own, but where a 235 client is sent another packet for it. The lockstep
    /// bundle's end (248) is the reference's own and goes to every client (reference Player.java:2603-2612).
    fn opcode(&self, p: &Outbound) -> i32 {
        if matches!(p, Outbound::TickEnd(_)) {
            return 248;
        }
        if matches!(p, Outbound::FriendList(_)) {
            return EACH;
        }
        let opcode = if matches!(p, Outbound::ExperienceChange(_)) { 33 } else { p.opcode() };
        if Generator::mapped(opcode) { opcode } else { -1 }
    }

    fn message_writer(&self) -> Family {
        Family::R235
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
            // One bubble a packet, where Jagex batched up to ten (Payload235Generator.java:277-282, catalogue P2 in
            // docs/authentic-replays.md §8).
            Outbound::TeleBubble(t) => {
                o.write_byte(if t.grab { 1 } else { 0 }).write_byte(t.dx).write_byte(t.dy);
            }
            Outbound::BankOpen(b) => bank_open(o, b)?,
            // Whether each blocks anything (getPrivacySettingValue, ActionSender.java:119-126).
            Outbound::PrivacySettings(s) => {
                o.write_byte(if s.block_chat != 0 { 1 } else { 0 })
                    .write_byte(if s.block_private != 0 { 1 } else { 0 })
                    .write_byte(if s.block_trade != 0 { 1 } else { 0 })
                    .write_byte(if s.block_duel != 0 { 1 } else { 0 });
            }
            Outbound::Inventory(i) => inventory(o, &i.items),
            Outbound::InventoryUpdateItem(u) => inventory_update(o, u),
            Outbound::IgnoreList(l) => ignore_list(o, l)?,
            Outbound::OnTutorial(t) => {
                o.write_byte(if t.on_tutorial { 1 } else { 0 });
            }
            Outbound::Fatigue(f) => {
                o.write_short(f.server_fatigue / FATIGUE_UNIT);
            }
            Outbound::InventoryRemoveItem(r) => {
                o.write_byte(r.slot);
            }
            Outbound::ServerMessage(m) => message(o, m.r#type, &m.message, None, None),
            Outbound::ServerMessageFrom(m) => message(o, m.r#type, &m.message, Some(&m.sender), None),
            Outbound::ServerMessageColoured(m) => {
                message(o, m.r#type, &m.message, m.sender.as_deref(), m.colour.as_deref())
            }
            Outbound::TradeRequest(t) => message(o, 6, "", Some(&t.sender), None),
            Outbound::Box(b) => {
                if jstr::length(&b.message) > 4975 {
                    o.write_zero_quoted(&substring(&b.message, 4975));
                } else {
                    o.write_zero_quoted(&b.message);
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
                // (Payload235Generator.java:314-321, ActionSender.java:97-110).
                for i in &t.theirs {
                    if i.id > MAX_AUTHENTIC_ITEM {
                        return Ok(false);
                    }
                }
                o.write_zero_quoted(&t.with);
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
                o.write_zero_quoted(&d.with);
                offer(o, &d.theirs);
                offer(o, &d.mine);
                for b in &d.options {
                    o.write_byte(if *b { 1 } else { 0 });
                }
            }
            Outbound::IgnoreRenamed(r) => {
                o.write_zero_quoted(&r.name)
                    .write_zero_quoted(&r.name)
                    .write_zero_quoted(&r.former_name)
                    .write_zero_quoted(&r.former_name)
                    .write_byte(if r.update_existing { 1 } else { 0 });
            }
            Outbound::FriendUpdate(f) => {
                o.write_zero_quoted(&f.name).write_zero_quoted(&f.former_name).write_byte(f.online_status);
                if !f.world_name.is_empty() {
                    o.write_zero_quoted(&f.world_name);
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
                o.write_zero_quoted(&m.name).write_zero_quoted(&m.former_name).write_byte(m.icon_authentic);
                // The eight-byte message id: three bytes of padding, the world, a 24-bit count of the messages the
                // server has sent since it started (Payload235Generator.java:523-531).
                o.write_byte(0).write_byte(0).write_byte(0).write_short(m.world_number);
                o.write_byte(m.sent_count >> 16).write_byte(m.sent_count >> 8).write_byte(m.sent_count);
                o.write(&chat_cipher::encode(&m.message)?);
            }
            Outbound::GlobalPrivateMessage(m) => {
                o.write_zero_quoted("Global$").write_zero_quoted("Global$").write_byte(m.icon_authentic);
                o.write_byte(0).write_byte(0).write_byte(0).write_short(m.world_number);
                o.write_byte(m.sent_count >> 16).write_byte(m.sent_count >> 8).write_byte(m.sent_count);
                o.write(&chat_cipher::encode(&format!("@ora@[@gre@{}@ora@]:@cya@ {}", m.sender, m.message))?);
            }
            Outbound::PrivateMessageSent(m) => {
                o.write_zero_quoted(&m.name);
                o.write(&chat_cipher::encode(&m.message)?);
            }
            Outbound::WelcomeInfo(w) => welcome(o, w)?,
            Outbound::ShopOpen(s) => {
                o.write_byte(s.ids.len() as i32)
                    .write_byte(if s.general { 1 } else { 0 })
                    .write_byte(s.sell_modifier)
                    .write_byte(s.buy_modifier)
                    .write_byte(s.stock_sensitivity);
                for i in 0..s.ids.len() {
                    o.write_short(s.ids[i]);
                    o.write_short(at(&s.amounts, i)?);
                    o.write_short(at(&s.base_amounts, i)?);
                }
            }
            Outbound::PlaySound(s) => {
                o.write_zero_quoted(&s.name);
            }
            Outbound::PrayersActive(a) => {
                for b in &a.active {
                    o.write_byte(if *b { 1 } else { 0 });
                }
            }
            Outbound::BankUpdate(b) => {
                o.write_byte(b.slot).write_short(b.id).write_unsigned_short_int(b.amount);
            }
            Outbound::GameSettings(g) => {
                o.write_byte(g.camera).write_byte(g.mouse).write_byte(g.sound);
            }
            Outbound::Menu(m) => {
                let n = m.options.len().min(5);
                o.write_byte(n as i32);
                for i in 0..n {
                    o.write_zero_quoted(&m.options[i]);
                }
            }
            Outbound::SleepFatigue(f) => {
                o.write_short(f.server_fatigue / FATIGUE_UNIT);
            }
            // A deliberate deviation (design §2, U46), catalogue P7: the ticks left, falling by exactly ten a send, as Jagex's
            // servers sent them.
            Outbound::SystemUpdate(u) => {
                o.write_short(u.ticks_left);
            }
            _ => {
                return Err(unreachable(&format!(
                    "{} for a 235 client: every payload the family has an opcode for is written above, and send drops \
                     the rest before write",
                    p.name()
                )));
            }
        }
        Ok(true)
    }
}

/// `a[i]`.
fn at<T: Copy>(a: &[T], i: usize) -> Result<T, Fault> {
    match a.get(i) {
        Some(v) => Ok(*v),
        None => Err(Fault::index_out_of_bounds(format!("Index {i} out of bounds for length {}", a.len()))),
    }
}

/// `s.substring(0, n)` of a string longer than `n`, as `getBytes(UTF_8)` then writes it: a pair the cut splits
/// leaves its first half, a `?`.
fn substring(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut units = 0;
    for c in s.chars() {
        if units + c.len_utf16() > n {
            if units < n {
                out.push('?');
            }
            break;
        }
        out.push(c);
        units += c.len_utf16();
    }
    out
}

/// SEND_QUESTS (Payload235Generator.java:252-257): the completed flags of the first fifty quest ids, from an array as
/// long as the quest list and indexed by id (ActionSender.java:1158-1178): a list shorter than fifty overruns it.
fn quests(o: &mut Outbox, ids: &[i32], stages: &[i32]) -> Result<(), Fault> {
    let mut completed = vec![0; ids.len()];
    for (i, &id) in ids.iter().enumerate() {
        let flag = if at(stages, i)? < 0 { 1 } else { 0 };
        match usize::try_from(id).ok().and_then(|id| completed.get_mut(id)) {
            Some(slot) => *slot = flag,
            None => {
                return Err(Fault::index_out_of_bounds(format!(
                    "Index {id} out of bounds for length {}",
                    completed.len()
                )));
            }
        }
    }
    for i in 0..50 {
        o.write_byte(at(&completed, i)?);
    }
    Ok(())
}

/// SEND_BANK_OPEN (Payload235Generator.java:468-478): the counts as bytes capped at 255, every item after them.
fn bank_open(o: &mut Outbox, b: &outbound::BankOpen) -> Result<(), Fault> {
    let stored = b.items.len() as i32;
    o.write_byte(if stored > 255 { 255 } else { stored & 0xFF });
    o.write_byte(if b.max_bank_size > 255 { 255 } else { b.max_bank_size & 0xFF });
    for i in &b.items {
        o.write_short(at(i, 0)?);
        o.write_unsigned_short_int(at(i, 1)?);
    }
    Ok(())
}

/// SEND_INVENTORY (Payload235Generator.java:432-444): the wielded flag in the id's top bit.
fn inventory(o: &mut Outbox, items: &[outbound::Shown]) {
    o.write_byte(items.len() as i32);
    for s in items {
        o.write_short((if s.wielded { 1 << 15 } else { 0 }) | s.id);
        if s.amount > 0 {
            o.write_unsigned_short_int(s.amount);
        }
    }
}

/// SEND_INVENTORY_UPDATEITEM (Payload235Generator.java:451-466).
fn inventory_update(o: &mut Outbox, u: &outbound::InventoryUpdateItem) {
    o.write_byte(u.slot);
    let s = &u.item;
    if s.id == 0 && s.amount == 0 {
        o.write_short(0).write_short(0).write_int(0);
        return;
    }
    o.write_short(s.id.wrapping_add(if s.wielded { 32768 } else { 0 }));
    if s.amount > 0 {
        o.write_unsigned_short_int(s.amount);
    }
}

/// SEND_IGNORE_LIST (Payload235Generator.java:420-430): each name twice, each former name twice.
fn ignore_list(o: &mut Outbox, l: &outbound::IgnoreList) -> Result<(), Fault> {
    o.write_byte(l.names.len() as i32);
    for i in 0..l.names.len() {
        o.write_zero_quoted(&l.names[i]).write_zero_quoted(&l.names[i]);
        let Some(former) = l.former_names.get(i) else {
            return Err(Fault::new(
                Kind::Runtime,
                "java.lang.IndexOutOfBoundsException",
                Some(format!("Index {i} out of bounds for length {}", l.former_names.len())),
            ));
        };
        o.write_zero_quoted(former).write_zero_quoted(former);
    }
    Ok(())
}

/// SEND_SERVER_MESSAGE (Payload235Generator.java:502-515, ActionSender.java:1241-1263): the type, what follows (1 a
/// sender, 2 a colour), the text, the sender's name twice, the colour. A colour code leading the text stays in it,
/// where Jagex sent it as the colour (catalogue P6).
fn message(o: &mut Outbox, r#type: i32, message: &str, sender: Option<&str>, colour: Option<&str>) {
    let coloured = colour.filter(|c| !c.is_empty());
    let info = (if sender.is_some() { 1 } else { 0 }) + (if coloured.is_some() { 2 } else { 0 });
    o.write_byte(r#type).write_byte(info).write_zero_quoted(message);
    if let Some(sender) = sender {
        o.write_zero_quoted(sender).write_zero_quoted(sender);
    }
    if let Some(colour) = coloured {
        o.write_zero_quoted(colour);
    }
}

/// An offer's count, then each item's id and amount (Payload235Generator.java:324-334, :339-345, :354-359).
fn offer(o: &mut Outbox, items: &[outbound::Offered]) {
    o.write_byte(items.len() as i32);
    for i in items {
        o.write_short(i.id).write_int(i.amount);
    }
}

/// SEND_STATS (Payload235Generator.java:164-227): the authentic eighteen's levels, maxima and experience, the quest
/// points; the prayer and the magic the struct's getters' (:172-173, :192-193).
fn stats(o: &mut Outbox, s: &outbound::Stats) -> Result<(), Fault> {
    for i in 0..18 {
        at(&s.current, i)?;
        o.write_byte(s.shown_current(i));
    }
    for i in 0..18 {
        at(&s.max, i)?;
        o.write_byte(s.shown_max(i));
    }
    for i in 0..18 {
        o.write_int(xp_authentic_wire(at(&s.xp, i)?));
    }
    o.write_byte(s.quest_points);
    Ok(())
}

/// SEND_WELCOME_INFO (Payload235Generator.java:541-604): the last IP's four octets (0.0.0.0 when it does not split
/// into four; an IPv6 address as 6 and the low bytes of its last two groups), the days since the last login, the
/// recovery field (200 never, the days under fourteen, else 201), the unread messages plus one.
fn welcome(o: &mut Outbox, w: &outbound::WelcomeInfo) -> Result<(), Fault> {
    let ip = &w.last_ip;
    if !ip.contains(':') {
        let split = jstr::split(ip, '.');
        if split.len() == 4 {
            for part in &split {
                let Ok(octet) = parse_int(part, 10) else {
                    return Err(Fault::new(
                        Kind::Runtime,
                        "java.lang.NumberFormatException",
                        Some(format!("For input string: \"{part}\"")),
                    ));
                };
                o.write_byte(octet & 0xFF);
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
            // the byte stays 0
            if let Ok(group) = parse_int(groups[i as usize], 16) {
                low[at] = (group & 0xFF) as u8;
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
