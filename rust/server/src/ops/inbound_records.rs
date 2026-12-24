//! `fastrsc.server.ops.InboundRecords`: reads the inbound log's records ([`super::inbound_log`]), from the ring or
//! from a segment, and shows a packet as its family's parser makes it. Layouts, each after the type byte and the
//! body's varint length:
//! - `TICK`: the tick (varint), the wall time in ms (8 bytes).
//! - `PACKET`: the player's index (2), its character id (varint), the opcode (1), the flags (1), the frame's length as
//!   the parser reads it (varint, `Frame.length`), then the payload as kept (none when withheld, cut at
//!   [`super::inbound_log::MAX_PAYLOAD`]).
//! - `PLAYER`: the index (2), the character id (varint), the client family's ordinal (1), the name (a length byte,
//!   then ASCII).
//! - `LOST`: how many packets the disk lost before this record (varint).
//! - `SESSION`: the player's index (2), its character id (varint), 1 for a session attached or 0 for one let go of
//!   while another stays (1), the connection's accept ordinal (varint).
//! - `SEGMENT`: the format (1), the world's number (varint), its flags (1: bank notes, drop X, equipment tab), its
//!   server name and its realm (a length byte, then ASCII each).

use super::inbound_log::{
    DUEL_DECLINABLE, HOSTED, IGNORED, LOST, MALFORMED, MAP, PACKET, PLAYER, SEGMENT, SESSION, TICK, WITHHELD,
    put_var_long,
};
use crate::fault::Fault;
use crate::net::Frame;
use crate::protocol::client_profile::Family;
use crate::protocol::decoder::Decoder;
use crate::protocol::parse_context::ParseContext;
use crate::protocol::text::{ToValue, Value};
use std::io::Read;

/// One record, as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rec {
    Tick {
        tick: i64,
        wall_ms: i64,
    },
    Packet {
        tick: i64,
        wall_ms: i64,
        index: i32,
        database_id: i64,
        opcode: i32,
        flags: i32,
        length: i32,
        payload: Vec<u8>,
    },
    Player {
        tick: i64,
        index: i32,
        database_id: i64,
        family: i32,
        name: String,
    },
    Lost {
        packets: i64,
    },
    Session {
        tick: i64,
        index: i32,
        database_id: i64,
        attached: bool,
        ordinal: i32,
    },
    Segment {
        world: i32,
        config_flags: i32,
        server: String,
        realm: String,
    },
}

/// The world's flags a segment carries, which some opcodes' meaning hangs on.
pub const BANK_NOTES: i32 = 1;
pub const DROP_X: i32 = 2;
pub const EQUIPMENT_TAB: i32 = 4;

/// A record's body cut short: what Java's reader throws, `ArrayIndexOutOfBoundsException`.
#[derive(Debug)]
pub struct CutShort;

/// Every record of `input` to `out`, a packet with the tick and wall time of the last tick before it
/// (InboundRecords.java:56-115). A stream that ends within a record ends the reading there.
pub fn read(input: &mut dyn Read, out: &mut dyn FnMut(Rec)) -> Result<(), String> {
    let mut tick = -1;
    let mut wall = 0;
    loop {
        let mut kind = [0u8];
        match input.read(&mut kind) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        }
        let Some(len) = var_long(input)? else { return Ok(()) };
        let mut body = Vec::new();
        input.take(len as u64).read_to_end(&mut body).map_err(|e| e.to_string())?;
        if (body.len() as u64) < len as u64 {
            return Ok(());
        }
        let mut b = Body { b: &body, at: 0 };
        let short = |_: CutShort| "java.lang.ArrayIndexOutOfBoundsException".to_string();
        match kind[0] {
            TICK => {
                tick = b.var_long().map_err(short)?;
                wall = b.long8().map_err(short)?;
                out(Rec::Tick { tick, wall_ms: wall });
            }
            PACKET => {
                let index = b.short2().map_err(short)?;
                let database_id = b.var_long().map_err(short)?;
                let opcode = b.u8().map_err(short)?;
                let flags = b.u8().map_err(short)?;
                let length = b.var_long().map_err(short)? as i32;
                out(Rec::Packet { tick, wall_ms: wall, index, database_id, opcode, flags, length, payload: b.rest() });
            }
            PLAYER => {
                let index = b.short2().map_err(short)?;
                let database_id = b.var_long().map_err(short)?;
                let family = b.u8().map_err(short)?;
                out(Rec::Player { tick, index, database_id, family, name: b.text().map_err(short)? });
            }
            LOST => out(Rec::Lost { packets: b.var_long().map_err(short)? }),
            SESSION => {
                let index = b.short2().map_err(short)?;
                let database_id = b.var_long().map_err(short)?;
                let attached = b.u8().map_err(short)? == 1;
                let ordinal = b.var_long().map_err(short)? as i32;
                out(Rec::Session { tick, index, database_id, attached, ordinal });
            }
            SEGMENT => {
                b.u8().map_err(short)?;
                let world = b.var_long().map_err(short)? as i32;
                let config_flags = b.u8().map_err(short)?;
                let server = b.text().map_err(short)?;
                out(Rec::Segment { world, config_flags, server, realm: b.text().map_err(short)? });
            }
            // A record of a later format: skipped whole.
            _ => {}
        }
    }
}

/// The body of a `SEGMENT` record (InboundRecords.java:117-137).
pub fn segment(world: i32, config_flags: i32, server: &str, realm: &str) -> Vec<u8> {
    let mut b = vec![0u8; 16 + 2 * 64];
    b[0] = 1;
    let mut n = put_var_long(&mut b, 1, i64::from(world));
    b[n] = config_flags as u8;
    n += 1;
    n = text(&mut b, n, server);
    n = text(&mut b, n, realm);
    b.truncate(n);
    b
}

fn text(b: &mut [u8], mut n: usize, s: &str) -> usize {
    let units: Vec<u16> = s.encode_utf16().take(64).collect();
    b[n] = units.len() as u8;
    n += 1;
    for c in units {
        b[n] = if c < 128 { c as u8 } else { b'?' };
        n += 1;
    }
    n
}

/// `HexFormat.of().formatHex`.
fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}

/// A packet as its family's parser makes it, with nothing a player keeps secret (those were withheld at capture):
/// the record's fields, or why it shows none (InboundRecords.java:139-161).
pub fn show(opcode: i32, flags: i32, length: i32, payload: &[u8], family: i32, config_flags: i32) -> String {
    if flags & WITHHELD != 0 {
        let why = if flags & MALFORMED != 0 {
            " (malformed)"
        } else if flags & IGNORED != 0 {
            " (ignored)"
        } else {
            ""
        };
        return format!("opcode {opcode}, {length} B withheld{why}");
    }
    if family < 0 || family as usize >= Family::VALUES.len() {
        return format!("opcode {opcode} {}", hex(payload));
    }
    let read = if flags & MAP != 0 { Family::Custom } else { Family::VALUES[family as usize] };
    let mut frame = Frame::read(opcode, payload.to_vec(), length, true);
    let context = Context { duel_declinable: flags & DUEL_DECLINABLE != 0, config: config_flags };
    let decoded = if flags & HOSTED != 0 {
        frame.hosted = true;
        crate::protocol::hosted_decoder::INSTANCE.decode(&frame, &context)
    } else {
        crate::protocol::codecs::decoder(read).decode(&frame, &context)
    };
    match decoded {
        Ok(None) => format!("opcode {opcode} (nothing to process)"),
        Ok(Some(i)) => java_text(&i.to_value()),
        Err(e) => format!("opcode {opcode} {} ({})", hex(payload), e.message.as_deref().unwrap_or("null")),
    }
}

struct Context {
    duel_declinable: bool,
    config: i32,
}

impl ParseContext for Context {
    fn logged_in(&self) -> bool {
        true
    }

    fn duel_declinable(&self) -> bool {
        self.duel_declinable
    }

    fn want_bank_notes(&self) -> bool {
        self.config & BANK_NOTES != 0
    }

    fn want_drop_x(&self) -> bool {
        self.config & DROP_X != 0
    }

    fn want_equipment_tab(&self) -> bool {
        self.config & EQUIPMENT_TAB != 0
    }

    fn decrypt_rsa(&self, _block: &[u8]) -> Result<Vec<u8>, Fault> {
        Err(Fault::not_built("no RSA block is logged"))
    }
}

/// The components of each `Inbound` record, as Java names them (Inbound.java:124-241), which `fields` prints.
fn java_fields(record: &str) -> &'static [&'static str] {
    match record {
        "Point" => &["x", "y"],
        "Bank" => &["op", "catalogID", "amount", "noted", "magicNumber", "presetSlot"],
        "Chat" => &["op", "message"],
        "CombatStyle" => &["op", "style"],
        "Command" => &["op", "command"],
        "DebugInfo" => &["op", "infoString"],
        "Equip" => &["op", "slotIndex"],
        "Friend" => &["op", "player", "message"],
        "GameSetting" => &["op", "index", "value", "cameraModeAuto", "playerKiller", "mouseButtonOne", "soundDisabled"],
        "ItemCommand" => &["op", "index", "amount", "realIndex", "commandIndex"],
        "ItemOnGroundItem" => &["op", "groundItemCoord", "slotIndex", "groundItemId"],
        "ItemOnItem" => &["op", "slotIndex1", "slotIndex2"],
        "ItemOnMob" => &["op", "serverIndex", "slotIndex"],
        "ItemOnObject" => &["op", "coordObject", "direction", "slotID", "itemID"],
        "KnownPlayers" => &["op", "playerCount", "playerServerIndex", "playerServerAppearanceId"],
        "MenuOption" => &["op", "option"],
        "NoPayload" => &["op"],
        "Options" => &[
            "op", "index", "value", "value2", "value3", "slot", "to", "pin", "id", "amount", "price", "name", "tag",
            "player",
        ],
        "PlayerAppearance" => &[
            "op",
            "headRestrictions",
            "headType",
            "bodyType",
            "mustEqual2",
            "hairColour",
            "topColour",
            "trouserColour",
            "skinColour",
            "chosenClass",
            "pkMode",
            "ironmanMode",
            "isOneXp",
        ],
        "PlayerDuel" => &[
            "op",
            "targetPlayerID",
            "duelCount",
            "duelCatalogIDs",
            "duelAmounts",
            "duelNoted",
            "disallowRetreat",
            "disallowMagic",
            "disallowPrayer",
            "disallowWeapons",
        ],
        "PlayerTrade" => {
            &["op", "targetPlayerID", "tradeCount", "tradeCatalogIDs", "tradeAmounts", "tradeNoted", "tradeAccepted"]
        }
        "Prayer" => &["op", "prayerID"],
        "PrivacySettings" => &["op", "hideStatus", "blockChat", "blockPrivate", "blockTrade", "blockDuel"],
        "Report" => &["op", "targetPlayerName", "reason", "suggestsOrMutes"],
        "SecuritySettings" => &["op", "passwords", "questions", "answers", "details"],
        "Shop" => &["op", "catalogID", "stockAmount", "price", "amount"],
        "Sleep" => &["op", "sleepDelay", "sleepWord"],
        "Spell" => &["op", "spell", "targetIndex", "targetCoord", "direction"],
        "TargetMob" => &["op", "serverIndex"],
        "TargetObject" => &["op", "coordObject", "direction"],
        "TargetPosition" => &["op", "coordinate", "itemId"],
        "Walk" => &["op", "firstStep", "steps"],
        _ => &[],
    }
}

/// A parsed packet's record as `InboundRecords.fields` writes it: its simple name and each component as
/// `name=value`, a record's `toString`, an array's `Arrays.toString`, a string as it is (InboundRecords.java:197-218).
pub fn java_text(v: &Value) -> String {
    let mut out = String::new();
    write_java(v, &mut out);
    out
}

fn write_java(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Str(s) => out.push_str(s),
        Value::Name(n) => out.push_str(n),
        Value::Bytes(b) => {
            out.push('[');
            for (k, x) in b.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                out.push_str(&(*x as i8).to_string());
            }
            out.push(']');
        }
        Value::List(l) => {
            out.push('[');
            for (k, x) in l.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                write_java(x, out);
            }
            out.push(']');
        }
        Value::Record(name, values) => {
            let names = java_fields(name);
            out.push_str(name);
            out.push('[');
            for (k, x) in values.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                out.push_str(names.get(k).copied().unwrap_or("?"));
                out.push('=');
                write_java(x, out);
            }
            out.push(']');
        }
    }
}

fn var_long(input: &mut dyn Read) -> Result<Option<i64>, String> {
    let mut v: i64 = 0;
    let mut shift = 0;
    loop {
        let mut b = [0u8];
        match input.read(&mut b) {
            Ok(0) => return Ok(None),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        }
        v |= i64::from(b[0] & 0x7F).wrapping_shl(shift);
        if b[0] < 0x80 {
            return Ok(Some(v));
        }
        shift += 7;
    }
}

/// A record's body as it is read.
struct Body<'a> {
    b: &'a [u8],
    at: usize,
}

impl Body<'_> {
    fn u8(&mut self) -> Result<i32, CutShort> {
        let v = *self.b.get(self.at).ok_or(CutShort)?;
        self.at += 1;
        Ok(i32::from(v))
    }

    fn short2(&mut self) -> Result<i32, CutShort> {
        Ok((self.u8()? << 8) | self.u8()?)
    }

    fn long8(&mut self) -> Result<i64, CutShort> {
        let mut v: i64 = 0;
        for _ in 0..8 {
            v = (v << 8) | i64::from(self.u8()?);
        }
        Ok(v)
    }

    fn var_long(&mut self) -> Result<i64, CutShort> {
        let mut v: i64 = 0;
        let mut shift = 0u32;
        loop {
            let x = self.u8()?;
            v |= i64::from(x & 0x7F).wrapping_shl(shift);
            if x < 0x80 {
                return Ok(v);
            }
            shift += 7;
        }
    }

    fn text(&mut self) -> Result<String, CutShort> {
        let len = self.u8()? as usize;
        let s = self.b.get(self.at..self.at + len).ok_or(CutShort)?;
        self.at += len;
        // US-ASCII decoding: a byte past 0x7f is the replacement character.
        Ok(s.iter().map(|&c| if c < 0x80 { c as char } else { '\u{fffd}' }).collect())
    }

    fn rest(&self) -> Vec<u8> {
        self.b[self.at.min(self.b.len())..].to_vec()
    }
}
