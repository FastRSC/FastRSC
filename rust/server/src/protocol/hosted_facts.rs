//! What a seat's player is told, as one normalized line a fact, read two ways: from the custom client's packets as
//! the custom client reads them (the lab's `world/own/client.ts`), and from a hosted seat's records
//! ([`super::hosted_generator`], docs/hosted-engine.md §3). Each line is the hosted record's kind name, then its
//! fields in order, space-separated: numbers in decimal, strings quoted, a list's count before its items, an absent
//! optional item `-`, a sleep image in hex. The engine's reader renders its records the same way
//! (`engine/src/link/records.rs`), against `hosted-record-vectors.txt`. The relabel replay reads a recorded
//! connection's packets and its seat's records with it, through the host's `GameServer.engineFacts`.

use super::chat_cipher;
use super::hosted_generator as g;
use crate::fault::Fault;
use std::fmt::Write as _;
use std::rc::Rc;

/// A frame of the custom framing: its opcode or kind, and its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub op: i32,
    pub body: Vec<u8>,
}

/// The frames of `b` from `from` to `to`, each a u16 of its whole size, its opcode or kind, its body.
pub fn frames_in(b: &[u8], from: usize, to: usize) -> Result<Vec<Frame>, Fault> {
    let mut out = Vec::new();
    let mut at = from;
    while at < to {
        let byte = |i: usize| b.get(i).copied().ok_or_else(|| out_of_bounds(i, b.len()));
        let size = usize::from(byte(at)?) << 8 | usize::from(byte(at + 1)?);
        if size < 3 || at + size > to {
            return Err(Fault::illegal_argument(format!("a frame of {size} bytes at {at} of {to}")));
        }
        out.push(Frame { op: i32::from(b[at + 2]), body: b[at + 3..at + size].to_vec() });
        at += size;
    }
    Ok(out)
}

/// The frames of the whole of `b`.
pub fn frames(b: &[u8]) -> Result<Vec<Frame>, Fault> {
    frames_in(b, 0, b.len())
}

/// The records of a seat's bot's memory and its character's saves, which no custom client's packet tells of.
pub const SEAT_ONLY: [i32; 2] = [g::MEMORY, g::SAVE];

/// The custom client's view packets, which a seat is not sent (its view is the engine's), and the server configs,
/// which a seat is not sent either (the engine has the realm's).
pub const VIEW: [i32; 9] = [191, 79, 234, 104, 48, 91, 99, 211, 19];

/// The custom client's packets a seat is sent nothing for: the welcome screen (182), a sound (204), the lockstep
/// bundle's end (248), the account's recovery and details screens (224, 232).
pub const NOT_SENT: [i32; 5] = [182, 204, 248, 224, 232];

/// How the custom client reads its items: which stack, and whether the world's offers carry a noted byte.
#[derive(Clone)]
pub struct Reading {
    pub stackable: Rc<dyn Fn(i32) -> bool>,
    pub notes: bool,
}

/// The facts of one of the custom client's packets: none for a view packet or one a seat is not sent.
pub fn custom(f: &Frame, at: &Reading) -> Result<Vec<String>, Fault> {
    if VIEW.contains(&f.op) || NOT_SENT.contains(&f.op) {
        return Ok(Vec::new());
    }
    let stackable = |id: i32| (at.stackable)(id);
    let mut r = In::new(&f.body);
    let mut l = Line::new();
    match f.op {
        25 => {
            l.kind("WORLD_INFO").n(r.u16()?).n(r.u16()?).n(r.u16()?).n(r.u16()?).n(r.u16()?);
        }
        131 => {
            l.kind("MESSAGE").n(r.i32()?);
            l.n(r.u8()?);
            let info = r.u8()?;
            l.n(info).s(&r.line()?);
            let sender = if (info & 1) != 0 { r.line()? } else { String::new() };
            l.s(&sender);
            if (info & 1) != 0 {
                r.line()?;
            }
            let colour = if (info & 2) != 0 { r.line()? } else { String::new() };
            l.s(&colour);
        }
        53 => {
            let n = r.u8()?;
            l.kind("INVENTORY").n(n);
            for _ in 0..n {
                let id = r.u16()?;
                let wielded = r.u8()? != 0;
                let noted = r.u8()? != 0;
                let amount = if stackable(id) || noted { i64::from(r.i32()?) } else { 1 };
                l.n(id).n(amount).n(i32::from(wielded) | if noted { 2 } else { 0 });
            }
        }
        90 => {
            l.kind("INVENTORY_ITEM").n(r.u8()?);
            let v = r.u16()?;
            let id = v & 0x7FFF;
            let noted = r.u8()? != 0;
            let amount = if stackable(id) || noted { i64::from(r.i32()?) } else { 1 };
            l.n(id).n(amount).n(i32::from(v >= 0x8000) | if noted { 2 } else { 0 });
            // An emptied slot's three zero fields: the client reads the id alone.
            r.rest();
        }
        123 => {
            l.kind("INVENTORY_REMOVE").n(r.u8()?);
        }
        156 => {
            let n = (r.left() as i32 - 1) / 6;
            let mut cur = Vec::new();
            let mut max = Vec::new();
            for _ in 0..n {
                cur.push(r.u8()?);
            }
            for _ in 0..n {
                max.push(r.u8()?);
            }
            l.kind("STATS").n(n);
            for i in 0..n as usize {
                l.n(cur[i]).n(max[i]).n(r.u32()?);
            }
            l.n(r.u8()?);
        }
        159 => {
            l.kind("STAT").n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u32()?);
        }
        33 => {
            l.kind("EXPERIENCE").n(r.u8()?).n(r.u32()?);
        }
        114 => {
            l.kind("FATIGUE").n(r.u16()?).n(r.u16()?);
        }
        4 => {
            l.kind("LOGOUT");
        }
        183 => {
            l.kind("CANT_LOGOUT");
        }
        5 => {
            if r.u8()? == 0 {
                let n = r.u8()?;
                l.kind("QUESTS").n(n);
                for _ in 0..n {
                    l.n(r.i32()?).n(r.i32()?).s(&r.line()?);
                }
            } else {
                l.kind("QUEST").n(r.i32()?).n(r.i32()?);
            }
        }
        254 => {
            let n = r.u8()?;
            l.kind("EQUIPMENT").n(n);
            for _ in 0..n {
                let slot = r.u8()?;
                let id = r.u16()?;
                let amount = if stackable(id) { r.i32()? } else { 1 };
                l.n(slot).n(id).n(amount);
            }
        }
        255 => {
            let slot = r.u8()?;
            let id = r.u16()?;
            let amount = if id == 0xFFFF {
                0
            } else if stackable(id) {
                r.i32()?
            } else {
                1
            };
            l.kind("EQUIPMENT_SLOT").n(slot).n(id).n(amount);
        }
        153 => {
            let bytes = [r.u8()?, r.u8()?, r.u8()?, r.u8()?, r.u8()?];
            l.kind("EQUIPMENT_STATS");
            for b in bytes {
                let v = r.i32()?;
                if (v & 0xFF) != b {
                    return Err(Fault::illegal_argument(format!("a bonus's byte {b} beside its int {v}")));
                }
                l.n(v);
            }
        }
        206 => {
            l.kind("PRAYERS").flags(&r.rest());
        }
        129 => {
            l.kind("COMBAT_STYLE").n(r.u8()?);
        }
        34 => {
            l.kind("XP_FROZEN").n(r.u8()?);
        }
        240 => {
            l.kind("GAME_SETTINGS").n(r.u8()?).n(r.u8()?).n(r.u8()?).flags(&r.rest());
        }
        51 => {
            l.kind("PRIVACY").n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u8()?);
        }
        245 => {
            let n = r.u8()?;
            l.kind("MENU").n(n);
            for _ in 0..n {
                l.s(&r.line()?);
            }
        }
        252 => {
            l.kind("MENU_CLOSE");
        }
        222 | 89 => {
            l.kind("BOX").n(i32::from(f.op == 222)).s(&r.line()?);
        }
        42 => {
            let n = r.u16()?;
            l.kind("BANK_OPEN").n(r.u16()?).n(n);
            for _ in 0..n {
                l.n(r.u16()?).n(r.i32()?);
            }
        }
        249 => {
            l.kind("BANK_SLOT").n(r.u8()?).n(r.u16()?).n(r.i32()?);
        }
        203 => {
            l.kind("BANK_CLOSE");
        }
        150 => {
            l.kind("BANK_PRESET").n(r.u16()?).n(30);
            for _ in 0..30 {
                if r.peek()? == 0xFF {
                    r.u8()?;
                    l.none();
                    continue;
                }
                let id = r.u16()?;
                let noted = r.u8()? == 1;
                l.n(id).n(i32::from(noted));
                let amount = if stackable(id) || noted { r.i32()? } else { 1 };
                l.n(amount);
            }
            l.n(14);
            for _ in 0..14 {
                if r.peek()? == 0xFF {
                    r.u8()?;
                    l.none();
                    continue;
                }
                let id = r.u16()?;
                l.n(id);
                let amount = if stackable(id) { r.i32()? } else { 1 };
                l.n(amount);
            }
        }
        101 => {
            let n = r.u8()?;
            l.kind("SHOP_OPEN").n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u8()?).n(n);
            for _ in 0..n {
                l.n(r.u16()?).n(r.u16()?).n(r.u16()?);
            }
        }
        137 => {
            l.kind("SHOP_CLOSE");
        }
        117 => {
            l.kind("SLEEP").hex(&r.rest());
        }
        244 => {
            l.kind("SLEEP_FATIGUE").n(r.u16()?).n(r.u16()?);
        }
        194 => {
            l.kind("SLEEP_WRONG");
        }
        84 => {
            l.kind("SLEEP_END");
        }
        83 => {
            l.kind("DEATH");
        }
        52 => {
            l.kind("SYSTEM_UPDATE").n(r.u16()?);
        }
        134 => {
            let action = r.u8()?;
            let mut delay = 0;
            let mut count = 0;
            if action > 0 && action != 2 {
                if action == 1 {
                    delay = r.u16()?;
                }
                count = r.u8()?;
            }
            l.kind("PROGRESS").n(action).n(delay).n(count);
        }
        111 => {
            l.kind("TUTORIAL").n(r.u8()?);
        }
        115 => {
            l.kind("BLACK_HOLE").n(r.u8()?);
        }
        113 => {
            let iface = r.u8()?;
            let action = r.u8()?;
            l.kind("IRON_MAN").n(iface).n(action);
            if action == 0 {
                l.n(r.u8()?).n(r.u8()?);
            } else {
                l.n(0).n(0);
            }
        }
        59 => {
            l.kind("APPEARANCE_SCREEN");
        }
        250 => {
            let counts = [r.i32()?, r.i32()?, r.i32()?, r.i32()?, r.i32()?, r.i32()?];
            let n = counts[2];
            let bits = r.rest();
            l.kind("UNLOCKED_APPEARANCES").n(n);
            for i in 0..n.max(0) as usize {
                let byte = *bits.get(i >> 3).ok_or_else(|| out_of_bounds(i >> 3, bits.len()))?;
                l.n(i32::from(byte as i8) >> (7 - (i & 7)) & 1);
            }
        }
        147 => {
            l.kind("NPC_KILLS").n(r.i32()?).n(r.i32()?).n(r.i32()?);
        }
        92 => {
            l.kind("TRADE_OPEN").n(r.u16()?);
        }
        97 => {
            l.kind("TRADE_OFFERS");
            offer(&mut l, &mut r, at.notes)?;
            offer(&mut l, &mut r, at.notes)?;
        }
        15 | 162 => {
            l.kind("TRADE_ACCEPTED").n(i32::from(f.op == 162)).n(r.u8()?);
        }
        20 => {
            l.kind("TRADE_CONFIRM").s(&r.line()?);
            offer(&mut l, &mut r, at.notes)?;
            offer(&mut l, &mut r, at.notes)?;
        }
        128 => {
            l.kind("TRADE_CLOSE");
        }
        176 => {
            l.kind("DUEL_OPEN").n(r.u16()?);
        }
        6 => {
            l.kind("DUEL_OFFER");
            offer(&mut l, &mut r, at.notes)?;
        }
        30 => {
            l.kind("DUEL_RULES").n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u8()?);
        }
        210 | 253 => {
            l.kind("DUEL_ACCEPTED").n(i32::from(f.op == 253)).n(r.u8()?);
        }
        172 => {
            l.kind("DUEL_CONFIRM").s(&r.line()?);
            offer(&mut l, &mut r, at.notes)?;
            offer(&mut l, &mut r, at.notes)?;
            l.n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u8()?);
        }
        225 => {
            l.kind("DUEL_CLOSE");
        }
        120 => {
            l.kind("PRIVATE_MESSAGE").s(&r.line()?).s(&r.line()?).n(r.i32()?).s(&chat_cipher::decode(&r.rest()));
        }
        87 => {
            l.kind("PRIVATE_MESSAGE_SENT").s(&r.line()?).s(&chat_cipher::decode(&r.rest()));
        }
        149 => {
            l.kind("FRIEND").s(&r.line()?).s(&r.line()?).n(r.u8()?);
            let world = if r.left() > 0 { r.line()? } else { String::new() };
            l.s(&world);
        }
        109 => {
            let n = r.u8()?;
            l.kind("IGNORES").n(n);
            for _ in 0..n {
                let name = twice(&mut r)?;
                l.s(&name).s(&twice(&mut r)?);
            }
        }
        237 => {
            l.kind("IGNORE_RENAMED").s(&twice(&mut r)?).s(&twice(&mut r)?).n(r.u8()?);
        }
        36 => {
            l.kind("BUBBLE").n(r.u8()?).n(r.i8()?).n(r.i8()?);
        }
        118 => {
            l.kind("KILL_FEED").s(&r.line()?).s(&r.line()?).n(r.i32()?);
        }
        116 => match r.u8()? {
            0 => {
                l.kind("PARTY").s(&r.line()?).n(r.u8()?);
                let n = r.u8()?;
                l.n(n);
                for _ in 0..n {
                    l.s(&r.line()?);
                    for _ in 0..11 {
                        l.n(r.u8()?);
                    }
                    l.n(r.i64()?);
                }
            }
            1 => {
                l.kind("PARTY_LEAVE");
            }
            2 => {
                l.kind("PARTY_INVITE").s(&r.line()?).s(&r.line()?);
            }
            3 => {
                l.kind("PARTY_SETTINGS").n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u8()?);
            }
            4 => {
                let n = r.u16()?;
                l.kind("PARTY_LIST").n(n);
                for i in 0..n {
                    l.n(r.u16()?).n(r.u8()?).n(r.u8()?).n(r.i32()?);
                    rank(&mut r, i)?;
                }
            }
            _ => return Err(Fault::illegal_argument("a party action")),
        },
        112 => match r.u8()? {
            0 => {
                l.kind("CLAN").s(&r.line()?).s(&r.line()?).s(&r.line()?).n(r.u8()?);
                let n = r.u8()?;
                l.n(n);
                for _ in 0..n {
                    l.s(&r.line()?).n(r.u8()?).n(r.u8()?);
                }
            }
            1 => {
                l.kind("CLAN_LEAVE");
            }
            2 => {
                l.kind("CLAN_INVITE").s(&r.line()?).s(&r.line()?);
            }
            3 => {
                l.kind("CLAN_SETTINGS").n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u8()?).n(r.u8()?);
            }
            4 => {
                let n = r.u16()?;
                l.kind("CLAN_LIST").n(n);
                for i in 0..n {
                    l.n(r.u16()?).s(&r.line()?).s(&r.line()?).n(r.u8()?).n(r.u8()?).n(r.i32()?);
                    rank(&mut r, i)?;
                }
            }
            _ => return Err(Fault::illegal_argument("a clan action")),
        },
        98 => {
            l.kind("EXP_SHARED").n(r.u16()?);
        }
        148 => {
            l.kind("PK_POINTS").n(r.i64()?);
        }
        144 => {
            l.kind("PK_POINTS_SCREEN");
        }
        132 => {
            if r.u8()? == 0 {
                l.kind("AUCTION_CLEAR");
            } else {
                let n = r.u16()?;
                l.kind("AUCTION").n(n);
                for _ in 0..n {
                    l.n(r.i32()?).n(r.i32()?).n(r.i32()?).n(r.i32()?);
                    let mine = r.u8()?;
                    let seller = if mine != 0 { String::new() } else { r.line()? };
                    l.n(mine).s(&seller).n(r.u8()?);
                }
            }
        }
        135 => {
            l.kind("BANK_PIN_SCREEN").n(r.u8()?);
        }
        133 => {
            l.kind("TRAWLER").n(r.u8()?);
            let action = r.u8()?;
            l.n(action);
            if action == 1 {
                l.n(r.u16()?).n(r.u16()?).n(r.u8()?).n(r.u8()?);
            } else {
                l.n(0).n(0).n(0).n(0);
            }
        }
        136 => {
            l.kind("ONLINE_LIST").n(r.u16()?);
            let mut players = Vec::new();
            while r.left() > 0 {
                let mut p = Line::new();
                p.s(&r.line()?).n(r.i32()?).s(&r.line()?);
                players.push(p.b);
            }
            l.n(players.len() as i64);
            for p in &players {
                l.raw(p);
            }
        }
        op => return Err(Fault::illegal_argument(format!("the custom client's packet {op}"))),
    }
    if r.left() != 0 {
        return Err(Fault::illegal_argument(format!("{} bytes past packet {}'s fields", r.left(), f.op)));
    }
    Ok(vec![l.b])
}

fn offer(l: &mut Line, r: &mut In, notes: bool) -> Result<(), Fault> {
    let n = r.u8()?;
    l.n(n);
    for _ in 0..n {
        let id = r.u16()?;
        let noted = if notes { i32::from(r.u8()? != 0) } else { 0 };
        l.n(id).n(r.i32()?).n(noted);
    }
    Ok(())
}

fn twice(r: &mut In) -> Result<String, Fault> {
    let a = r.line()?;
    let b = r.line()?;
    if a != b {
        return Err(Fault::illegal_argument(format!("a name twice: {a}, {b}")));
    }
    Ok(a)
}

fn rank(r: &mut In, i: i32) -> Result<(), Fault> {
    let rank = r.u16()?;
    if rank != i + 1 {
        return Err(Fault::illegal_argument(format!("a listed rank {rank} at {i}")));
    }
    Ok(())
}

/// Each hosted record's fields, by kind: `u8 i8 u16 u32 i32 i64 str`, `rest` (the rest of the record, in hex),
/// `nN[…]` a list of a uN count, `?[…]` a u8 1 and the group, or a u8 0 for none.
const LAYOUT: &[(i32, &str, &str)] = &[
    (g::WORLD_INFO, "WORLD_INFO", "u16 u16 u16 u16 u16"),
    (g::MESSAGE, "MESSAGE", "i32 u8 u8 str str str"),
    (g::INVENTORY, "INVENTORY", "n8[ u16 i32 u8 ]"),
    (g::INVENTORY_ITEM, "INVENTORY_ITEM", "u8 u16 i32 u8"),
    (g::INVENTORY_REMOVE, "INVENTORY_REMOVE", "u8"),
    (g::STATS, "STATS", "n8[ u8 u8 u32 ] u8"),
    (g::STAT, "STAT", "u8 u8 u8 u32"),
    (g::EXPERIENCE, "EXPERIENCE", "u8 u32"),
    (g::FATIGUE, "FATIGUE", "u16 u16"),
    (g::LOGOUT, "LOGOUT", ""),
    (g::CANT_LOGOUT, "CANT_LOGOUT", ""),
    (g::HIDDEN_NPCS, "HIDDEN_NPCS", "n16[ u16 ]"),
    (g::QUESTS, "QUESTS", "n8[ i32 i32 str ]"),
    (g::QUEST, "QUEST", "i32 i32"),
    (g::EQUIPMENT, "EQUIPMENT", "n8[ u8 u16 i32 ]"),
    (g::EQUIPMENT_SLOT, "EQUIPMENT_SLOT", "u8 u16 i32"),
    (g::EQUIPMENT_STATS, "EQUIPMENT_STATS", "i32 i32 i32 i32 i32"),
    (g::PRAYERS, "PRAYERS", "n8[ u8 ]"),
    (g::COMBAT_STYLE, "COMBAT_STYLE", "u8"),
    (g::XP_FROZEN, "XP_FROZEN", "u8"),
    (g::GAME_SETTINGS, "GAME_SETTINGS", "u8 u8 u8 n8[ u8 ]"),
    (g::PRIVACY, "PRIVACY", "u8 u8 u8 u8"),
    (g::MENU, "MENU", "n8[ str ]"),
    (g::MENU_CLOSE, "MENU_CLOSE", ""),
    (g::BOX, "BOX", "u8 str"),
    (g::BANK_OPEN, "BANK_OPEN", "u16 n16[ u16 i32 ]"),
    (g::BANK_SLOT, "BANK_SLOT", "u8 u16 i32"),
    (g::BANK_CLOSE, "BANK_CLOSE", ""),
    (g::BANK_PRESET, "BANK_PRESET", "u16 n8[ ?[ u16 u8 i32 ] ] n8[ ?[ u16 i32 ] ]"),
    (g::SHOP_OPEN, "SHOP_OPEN", "u8 u8 u8 u8 n8[ u16 u16 u16 ]"),
    (g::SHOP_CLOSE, "SHOP_CLOSE", ""),
    (g::SLEEP, "SLEEP", "rest"),
    (g::SLEEP_FATIGUE, "SLEEP_FATIGUE", "u16 u16"),
    (g::SLEEP_WRONG, "SLEEP_WRONG", ""),
    (g::SLEEP_END, "SLEEP_END", ""),
    (g::DEATH, "DEATH", ""),
    (g::SYSTEM_UPDATE, "SYSTEM_UPDATE", "u16"),
    (g::PROGRESS, "PROGRESS", "u8 u16 u8"),
    (g::TUTORIAL, "TUTORIAL", "u8"),
    (g::BLACK_HOLE, "BLACK_HOLE", "u8"),
    (g::IRON_MAN, "IRON_MAN", "u8 u8 u8 u8"),
    (g::APPEARANCE_SCREEN, "APPEARANCE_SCREEN", ""),
    (g::UNLOCKED_APPEARANCES, "UNLOCKED_APPEARANCES", "n8[ u8 ]"),
    (g::NPC_KILLS, "NPC_KILLS", "i32 i32 i32"),
    (g::TRADE_OPEN, "TRADE_OPEN", "u16"),
    (g::TRADE_OFFERS, "TRADE_OFFERS", "n8[ u16 i32 u8 ] n8[ u16 i32 u8 ]"),
    (g::TRADE_ACCEPTED, "TRADE_ACCEPTED", "u8 u8"),
    (g::TRADE_CONFIRM, "TRADE_CONFIRM", "str n8[ u16 i32 u8 ] n8[ u16 i32 u8 ]"),
    (g::TRADE_CLOSE, "TRADE_CLOSE", ""),
    (g::DUEL_OPEN, "DUEL_OPEN", "u16"),
    (g::DUEL_OFFER, "DUEL_OFFER", "n8[ u16 i32 u8 ]"),
    (g::DUEL_RULES, "DUEL_RULES", "u8 u8 u8 u8"),
    (g::DUEL_ACCEPTED, "DUEL_ACCEPTED", "u8 u8"),
    (g::DUEL_CONFIRM, "DUEL_CONFIRM", "str n8[ u16 i32 u8 ] n8[ u16 i32 u8 ] u8 u8 u8 u8"),
    (g::DUEL_CLOSE, "DUEL_CLOSE", ""),
    (g::PRIVATE_MESSAGE, "PRIVATE_MESSAGE", "str str i32 str"),
    (g::PRIVATE_MESSAGE_SENT, "PRIVATE_MESSAGE_SENT", "str str"),
    (g::FRIEND, "FRIEND", "str str u8 str"),
    (g::IGNORES, "IGNORES", "n8[ str str ]"),
    (g::IGNORE_RENAMED, "IGNORE_RENAMED", "str str u8"),
    (g::BUBBLE, "BUBBLE", "u8 i8 i8"),
    (g::KILL_FEED, "KILL_FEED", "str str i32"),
    (g::PARTY, "PARTY", "str u8 n8[ str u8 u8 u8 u8 u8 u8 u8 u8 u8 u8 u8 i64 ]"),
    (g::PARTY_LEAVE, "PARTY_LEAVE", ""),
    (g::PARTY_INVITE, "PARTY_INVITE", "str str"),
    (g::PARTY_SETTINGS, "PARTY_SETTINGS", "u8 u8 u8 u8 u8"),
    (g::PARTY_LIST, "PARTY_LIST", "n16[ u16 u8 u8 i32 ]"),
    (g::CLAN, "CLAN", "str str str u8 n8[ str u8 u8 ]"),
    (g::CLAN_LEAVE, "CLAN_LEAVE", ""),
    (g::CLAN_INVITE, "CLAN_INVITE", "str str"),
    (g::CLAN_SETTINGS, "CLAN_SETTINGS", "u8 u8 u8 u8 u8"),
    (g::CLAN_LIST, "CLAN_LIST", "n16[ u16 str str u8 u8 i32 ]"),
    (g::EXP_SHARED, "EXP_SHARED", "u16"),
    (g::PK_POINTS, "PK_POINTS", "i64"),
    (g::PK_POINTS_SCREEN, "PK_POINTS_SCREEN", ""),
    (g::AUCTION_CLEAR, "AUCTION_CLEAR", ""),
    (g::AUCTION, "AUCTION", "n16[ i32 i32 i32 i32 u8 str u8 ]"),
    (g::BANK_PIN_SCREEN, "BANK_PIN_SCREEN", "u8"),
    (g::TRAWLER, "TRAWLER", "u8 u8 u16 u16 u8 u8"),
    (g::ONLINE_LIST, "ONLINE_LIST", "u16 n16[ str i32 str ]"),
    (g::MEMORY, "MEMORY", "u8 u8 u8 rest"),
    (g::SAVE, "SAVE", "u8"),
];

fn layout(kind: i32) -> Result<&'static (i32, &'static str, &'static str), Fault> {
    LAYOUT
        .iter()
        .find(|l| l.0 == kind)
        .ok_or_else(|| Fault::illegal_argument(format!("a hosted record of kind {kind}")))
}

/// The kind's name.
pub fn name(kind: i32) -> Result<&'static str, Fault> {
    Ok(layout(kind)?.1)
}

/// A hosted record's fact.
pub fn hosted(f: &Frame) -> Result<String, Fault> {
    let (_, name, fields) = layout(f.op)?;
    let mut r = In::new(&f.body);
    let mut l = Line::new();
    l.kind(name);
    let tokens: Vec<&str> = if fields.is_empty() { Vec::new() } else { fields.split(' ').collect() };
    let end = group(&tokens, 0, &mut r, &mut l)?;
    if end != tokens.len() {
        return Err(Fault::illegal_state("a layout's unmatched ]"));
    }
    if r.left() != 0 {
        return Err(Fault::illegal_argument(format!("{} bytes past a {name}", r.left())));
    }
    Ok(l.b)
}

/// Reads `t` from `at` to their group's end; the index past it.
fn group(t: &[&str], mut at: usize, r: &mut In, l: &mut Line) -> Result<usize, Fault> {
    while at < t.len() {
        let k = t[at];
        match k {
            "]" => return Ok(at),
            "u8" => {
                l.n(r.u8()?);
            }
            "i8" => {
                l.n(r.i8()?);
            }
            "u16" => {
                l.n(r.u16()?);
            }
            "u32" => {
                l.n(r.u32()?);
            }
            "i32" => {
                l.n(r.i32()?);
            }
            "i64" => {
                l.n(r.i64()?);
            }
            "str" => {
                l.s(&r.str()?);
            }
            "rest" => {
                l.hex(&r.rest());
            }
            "n8[" | "n16[" => {
                let n = if k == "n8[" { r.u8()? } else { r.u16()? };
                l.n(n);
                let end = skip(t, at + 1)?;
                for _ in 0..n {
                    group(t, at + 1, r, l)?;
                }
                at = end;
            }
            "?[" => {
                let end = skip(t, at + 1)?;
                if r.u8()? != 0 {
                    group(t, at + 1, r, l)?;
                } else {
                    l.none();
                }
                at = end;
            }
            _ => return Err(Fault::illegal_state(format!("a layout's {k}"))),
        }
        at += 1;
    }
    Ok(at)
}

/// The index of the ] that closes the group from `at`.
fn skip(t: &[&str], at: usize) -> Result<usize, Fault> {
    let mut depth = 0;
    for (i, k) in t.iter().enumerate().skip(at) {
        if k.ends_with('[') {
            depth += 1;
        } else if *k == "]" {
            if depth == 0 {
                return Ok(i);
            }
            depth -= 1;
        }
    }
    Err(Fault::illegal_state("a layout's unclosed group"))
}

/// A fact's line.
struct Line {
    b: String,
}

impl Line {
    fn new() -> Line {
        Line { b: String::new() }
    }

    fn kind(&mut self, k: &str) -> &mut Line {
        self.b.push_str(k);
        self
    }

    fn n(&mut self, v: impl Into<i64>) -> &mut Line {
        let _ = write!(self.b, " {}", v.into());
        self
    }

    fn s(&mut self, s: &str) -> &mut Line {
        self.b.push(' ');
        self.b.push_str(&quote(s));
        self
    }

    /// Another line's fields, as written.
    fn raw(&mut self, fields: &str) -> &mut Line {
        self.b.push_str(fields);
        self
    }

    fn none(&mut self) -> &mut Line {
        self.b.push_str(" -");
        self
    }

    fn hex(&mut self, bytes: &[u8]) -> &mut Line {
        self.b.push_str(" x");
        for v in bytes {
            let _ = write!(self.b, "{v:02x}");
        }
        self
    }

    fn flags(&mut self, bytes: &[u8]) -> &mut Line {
        self.n(bytes.len() as i64);
        for x in bytes {
            self.n(*x);
        }
        self
    }
}

/// A string quoted: a backslash before each backslash and quote, tabs, line ends and other controls as \uXXXX.
pub fn quote(s: &str) -> String {
    let mut b = String::with_capacity(s.len() + 2);
    b.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            b.push('\\');
            b.push(c);
        } else if (c as u32) < 0x20 || c as u32 == 0x7F {
            let _ = write!(b, "\\u{:04x}", c as u32);
        } else {
            b.push(c);
        }
    }
    b.push('"');
    b
}

fn out_of_bounds(index: usize, length: usize) -> Fault {
    Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {length}"))
}

/// A body read in order.
struct In<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> In<'a> {
    fn new(b: &'a [u8]) -> In<'a> {
        In { b, at: 0 }
    }

    fn left(&self) -> usize {
        self.b.len() - self.at
    }

    fn need(&self, n: usize) -> Result<(), Fault> {
        if self.left() < n {
            return Err(Fault::illegal_argument(format!("{n} bytes wanted, {} left", self.left())));
        }
        Ok(())
    }

    fn peek(&self) -> Result<i32, Fault> {
        self.need(1)?;
        Ok(i32::from(self.b[self.at]))
    }

    fn u8(&mut self) -> Result<i32, Fault> {
        self.need(1)?;
        let v = i32::from(self.b[self.at]);
        self.at += 1;
        Ok(v)
    }

    fn i8(&mut self) -> Result<i32, Fault> {
        self.need(1)?;
        let v = i32::from(self.b[self.at] as i8);
        self.at += 1;
        Ok(v)
    }

    fn u16(&mut self) -> Result<i32, Fault> {
        self.need(2)?;
        let v = i32::from(self.b[self.at]) << 8 | i32::from(self.b[self.at + 1]);
        self.at += 2;
        Ok(v)
    }

    fn i32(&mut self) -> Result<i32, Fault> {
        self.need(4)?;
        let v = i32::from_be_bytes([self.b[self.at], self.b[self.at + 1], self.b[self.at + 2], self.b[self.at + 3]]);
        self.at += 4;
        Ok(v)
    }

    fn u32(&mut self) -> Result<i64, Fault> {
        Ok(i64::from(self.i32()? as u32))
    }

    fn i64(&mut self) -> Result<i64, Fault> {
        Ok(i64::from(self.i32()?) << 32 | self.u32()?)
    }

    fn str(&mut self) -> Result<String, Fault> {
        let n = self.u16()? as usize;
        self.need(n)?;
        let s = String::from_utf8_lossy(&self.b[self.at..self.at + n]).into_owned();
        self.at += n;
        Ok(s)
    }

    /// The custom client's line: its UTF-8 bytes to a newline.
    fn line(&mut self) -> Result<String, Fault> {
        let mut o = Vec::new();
        loop {
            let c = self.u8()?;
            if c == 10 {
                return Ok(String::from_utf8_lossy(&o).into_owned());
            }
            o.push(c as u8);
        }
    }

    fn rest(&mut self) -> Vec<u8> {
        let r = self.b[self.at..].to_vec();
        self.at = self.b.len();
        r
    }
}
