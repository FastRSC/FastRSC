//! A hosted-family channel's view (docs/self-hosted-bots.md §3.3): the view updates its player's custom client would be
//! sent, made by the custom family's view generator into an outbox bound to the client's buffer, so its caps, the
//! appearances it leaves for a later tick and its splits are a socket client's own; then written to the seat as typed
//! records, a VIEW record a packet, its bit-packed and line-ended fields unpacked and nothing added.
//! A deliberate deviation (design §2, D-hosted-family).
//!
//! The records, their fields as `HostedView.java` lists them.

use super::hosted_generator;
use super::outbox::Outbox;
use crate::fault::Fault;

pub const PLAYERS: i32 = 84;
pub const NPCS: i32 = 85;
pub const PLAYER_UPDATES: i32 = 86;
pub const NPC_UPDATES: i32 = 87;
pub const SCENERY: i32 = 88;
pub const BOUNDARIES: i32 = 89;
pub const ITEMS: i32 = 90;
pub const CLEARS: i32 = 91;

pub const KEPT: i32 = 0;
pub const MOVED: i32 = 1;
pub const TURNED: i32 = 2;
pub const REMOVED: i32 = 3;
pub const ADDED: i32 = 4;

/// `view`, the custom client's frames of a view update as [`Outbox::take`] hands them over, written to `out` as records
/// for the bot of `interests` whose player is `index`, on a world whose items carry a noted byte or not.
pub fn write(view: &[u8], out: &mut Outbox, interests: i32, index: i32, notes: bool) -> Result<(), Fault> {
    let mut at = 0;
    while at < view.len() {
        if at + 3 > view.len() {
            return Err(Fault::illegal_state("a view update cut short"));
        }
        let size = (view[at] as usize) << 8 | view[at + 1] as usize;
        let opcode = view[at + 2];
        if size < 3 || at + size > view.len() {
            return Err(Fault::illegal_state("a view update cut short"));
        }
        let mut r = In { b: &view[at + 3..at + size], at: 0, bit: 0 };
        at += size;
        match opcode {
            191 => {
                if interests & hosted_generator::PLAYERS != 0 {
                    mobs(&mut r, out, false)?;
                }
            }
            79 => mobs(&mut r, out, true)?,
            234 => player_updates(&mut r, out, if interests & hosted_generator::PLAYERS != 0 { -1 } else { index })?,
            104 => npc_updates(&mut r, out)?,
            48 => objects(&mut r, out, SCENERY)?,
            91 => objects(&mut r, out, BOUNDARIES)?,
            99 => {
                if interests & hosted_generator::GROUND != 0 {
                    items(&mut r, out, notes)?;
                }
            }
            // The appearance keepalive: no record, a bot draws nothing.
            213 => {}
            211 => {
                out.begin(CLEARS);
                while r.more() {
                    let dx = r.u16()?;
                    let dy = r.u16()?;
                    out.write_short(dx).write_short(dy);
                }
                out.end();
            }
            _ => {
                return Err(Fault::illegal_state(format!(
                    "a view update of opcode {opcode}, which no VIEW record carries"
                )));
            }
        }
    }
    Ok(())
}

/// SEND_PLAYER_COORDS or SEND_NPC_COORDS, as the custom client reads its bits.
fn mobs(r: &mut In, out: &mut Outbox, npcs: bool) -> Result<(), Fault> {
    out.begin(if npcs { NPCS } else { PLAYERS });
    if !npcs {
        let x = r.bits(11)?;
        let y = r.bits(13)?;
        let sprite = r.bits(4)?;
        out.write_short(x).write_short(y).write_byte(sprite);
    }
    let known = r.bits(8)?;
    out.write_byte(known);
    for _ in 0..known {
        if r.bits(1)? == 0 {
            out.write_byte(KEPT);
        } else if r.bits(1)? == 0 {
            let sprite = r.bits(3)?;
            out.write_byte(MOVED).write_byte(sprite);
        } else {
            let high = r.bits(2)?;
            if high == 3 {
                out.write_byte(REMOVED);
            } else {
                let sprite = high << 2 | r.bits(2)?;
                out.write_byte(TURNED).write_byte(sprite);
            }
        }
    }
    let entry = if npcs { 38 } else { 27 };
    while r.bits_left() >= entry {
        let index = r.bits(if npcs { 12 } else { 11 })?;
        let dx = offset(r.bits(6)?);
        let dy = offset(r.bits(6)?);
        let sprite = r.bits(4)?;
        out.write_byte(ADDED).write_short(index).write_byte(dx).write_byte(dy).write_byte(sprite);
        if npcs {
            let id = r.bits(10)?;
            out.write_short(id);
        }
    }
    out.end();
    Ok(())
}

/// `DataConversions.getMobCoordOffset`'s inverse: a 6-bit offset, 32 and over negative.
fn offset(b: i32) -> i32 {
    if b > 31 { b - 64 } else { b }
}

/// SEND_UPDATE_PLAYERS; with `only` at or past 0, that player's entries alone, none written for none.
fn player_updates(r: &mut In, out: &mut Outbox, only: i32) -> Result<(), Fault> {
    let count = r.u16()?;
    let mark = out.mark()?;
    out.begin(PLAYER_UPDATES);
    let count_at = out.position();
    out.write_short(count);
    let mut kept = 0;
    while r.more() {
        let from = out.position();
        let index = r.u16()?;
        let kind = r.u8()?;
        out.write_short(index).write_byte(kind);
        match kind {
            0 => {
                let item = r.u16()?;
                out.write_short(item);
            }
            1 => {
                let crown = r.i32()?;
                out.write_int(crown);
                string(out, r.line()?);
            }
            6 => string(out, r.line()?),
            7 => {
                let crown = r.i32()?;
                let muted = r.u8()?;
                let tutorial = r.u8()?;
                out.write_int(crown).write_byte(muted).write_byte(tutorial);
                string(out, r.line()?);
            }
            2 => bytes(r, out, 3)?,
            3 | 4 => {
                let kind = r.u16()?;
                let victim = r.u16()?;
                out.write_short(kind).write_short(victim);
            }
            5 => {
                string(out, r.line()?);
                let worn = r.u8()?;
                out.write_byte(worn);
                for _ in 0..worn {
                    let w = r.u16()?;
                    out.write_short(w);
                }
                bytes(r, out, 6)?;
                let clan = r.u8()?;
                out.write_byte(clan);
                if clan == 1 {
                    string(out, r.line()?);
                }
                bytes(r, out, 3)?;
                let crown = r.i32()?;
                out.write_int(crown);
            }
            9 => bytes(r, out, 2)?,
            _ => return Err(Fault::illegal_state(format!("a player update of type {kind}"))),
        }
        if only >= 0 && index != only {
            out.truncate(from);
        } else {
            kept += 1;
        }
    }
    if only >= 0 {
        out.put_short(count_at, kept);
    }
    out.end();
    if only >= 0 && kept == 0 {
        out.roll_back(mark)?;
    }
    Ok(())
}

/// SEND_UPDATE_NPC.
fn npc_updates(r: &mut In, out: &mut Outbox) -> Result<(), Fault> {
    out.begin(NPC_UPDATES);
    let count = r.u16()?;
    out.write_short(count);
    while r.more() {
        let index = r.u16()?;
        let kind = r.u8()?;
        out.write_short(index).write_byte(kind);
        match kind {
            1 => {
                let to = r.u16()?;
                out.write_short(to);
                string(out, r.line()?);
            }
            2 => bytes(r, out, 3)?,
            3 | 4 => {
                let kind = r.u16()?;
                let victim = r.u16()?;
                out.write_short(kind).write_short(victim);
            }
            _ => return Err(Fault::illegal_state(format!("an NPC update of type {kind}"))),
        }
    }
    out.end();
    Ok(())
}

/// SEND_SCENERY_HANDLER or SEND_BOUNDARY_HANDLER.
fn objects(r: &mut In, out: &mut Outbox, kind: i32) -> Result<(), Fault> {
    out.begin(kind);
    while r.more() {
        let id = r.u16()?;
        out.write_short(id);
        bytes(r, out, 3)?;
    }
    out.end();
    Ok(())
}

/// SEND_GROUND_ITEM_HANDLER: 255 for out of range, an id past 32767 a removal.
fn items(r: &mut In, out: &mut Outbox, notes: bool) -> Result<(), Fault> {
    out.begin(ITEMS);
    while r.more() {
        let first = r.u8()?;
        if first == 255 {
            out.write_byte(2).write_short(0);
        } else {
            let id = first << 8 | r.u8()?;
            out.write_byte(if id >= 32768 { 1 } else { 0 }).write_short(id & 0x7FFF);
        }
        bytes(r, out, 2)?;
        let noted = if notes { r.u8()? } else { 0 };
        out.write_byte(noted);
    }
    out.end();
    Ok(())
}

/// The next `n` bytes, each as it is.
fn bytes(r: &mut In, out: &mut Outbox, n: usize) -> Result<(), Fault> {
    for _ in 0..n {
        let b = r.u8()?;
        out.write_byte(b);
    }
    Ok(())
}

fn string(o: &mut Outbox, s: &[u8]) {
    o.write_short(s.len() as i32).write(s);
}

/// A frame's payload, read as the custom client reads it.
struct In<'a> {
    b: &'a [u8],
    at: usize,
    bit: usize,
}

impl<'a> In<'a> {
    fn more(&self) -> bool {
        self.at < self.b.len()
    }

    fn u8(&mut self) -> Result<i32, Fault> {
        let v = *self.b.get(self.at).ok_or_else(|| Fault::illegal_state("a view update read past its end"))?;
        self.at += 1;
        Ok(v as i32)
    }

    fn u16(&mut self) -> Result<i32, Fault> {
        Ok(self.u8()? << 8 | self.u8()?)
    }

    fn i32(&mut self) -> Result<i32, Fault> {
        Ok(self.u16()? << 16 | self.u16()?)
    }

    /// `Outbox::write_string`'s: the bytes to the line's end.
    fn line(&mut self) -> Result<&'a [u8], Fault> {
        let from = self.at;
        while self.u8()? != 10 {}
        Ok(&self.b[from..self.at - 1])
    }

    fn bits(&mut self, n: usize) -> Result<i32, Fault> {
        let mut v = 0;
        for _ in 0..n {
            if self.at * 8 + self.bit >= self.b.len() * 8 {
                return Err(Fault::illegal_state("a view update's bits read past its end"));
            }
            let byte = self.b[self.at + self.bit / 8] as i32;
            v = v << 1 | (byte >> (7 - self.bit % 8)) & 1;
            self.bit += 1;
        }
        Ok(v)
    }

    fn bits_left(&self) -> usize {
        (self.b.len() - self.at) * 8 - self.bit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame as the custom framing writes it: its size, opcode and payload.
    fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
        let size = payload.len() + 3;
        let mut v = vec![(size >> 8) as u8, size as u8, opcode];
        v.extend_from_slice(payload);
        v
    }

    /// The records `out` holds: each one's kind and body.
    fn records(out: &mut Outbox) -> Vec<(u8, Vec<u8>)> {
        let b = out.take();
        let mut at = 0;
        let mut v = Vec::new();
        while at < b.len() {
            let size = (b[at] as usize) << 8 | b[at + 1] as usize;
            v.push((b[at + 2], b[at + 3..at + size].to_vec()));
            at += size;
        }
        v
    }

    #[test]
    fn a_players_list_is_unpacked_from_its_bits() {
        let mut bits = Outbox::new();
        bits.begin(191);
        bits.start_bits();
        bits.write_bits(120, 11).write_bits(648, 13).write_bits(2, 4).write_bits(3, 8);
        bits.write_bits(0, 1);
        bits.write_bits(2 << 3 | 5, 5);
        bits.write_bits(15, 4);
        bits.write_bits(7, 11).write_bits(64 - 3, 6).write_bits(4, 6).write_bits(1, 4);
        bits.finish_bits();
        bits.end();
        let view = bits.take();
        let mut out = Outbox::new();
        write(&view, &mut out, hosted_generator::ALL, 1, false).unwrap();
        assert_eq!(
            records(&mut out),
            vec![(PLAYERS as u8, vec![0, 120, 2, 136, 2, 3, 0, 1, 5, 3, 4, 0, 7, 0xFD, 4, 1])]
        );
    }

    #[test]
    fn a_bot_with_no_players_interest_is_written_its_own_updates_alone() {
        let mut p = vec![0, 2];
        p.extend_from_slice(&[0, 9, 0, 0, 12]);
        p.extend_from_slice(&[0, 4, 9, 50, 60]);
        let view = [frame(191, &[0, 0, 0, 0, 0]), frame(234, &p)].concat();
        let mut out = Outbox::new();
        write(&view, &mut out, hosted_generator::ALL & !hosted_generator::PLAYERS, 4, false).unwrap();
        assert_eq!(records(&mut out), vec![(PLAYER_UPDATES as u8, vec![0, 1, 0, 4, 9, 50, 60])]);
    }

    #[test]
    fn chat_and_items_take_their_strings_and_noted_bytes() {
        let mut p = vec![0, 1, 0, 3, 1, 0, 0, 0, 2];
        p.extend_from_slice(b"hi\n");
        let items = [0x80, 10, 1, 2, 1, 255, 3, 4, 0];
        let view = [frame(234, &p), frame(99, &items)].concat();
        let mut out = Outbox::new();
        write(&view, &mut out, hosted_generator::ALL, 0, true).unwrap();
        assert_eq!(
            records(&mut out),
            vec![
                (PLAYER_UPDATES as u8, vec![0, 1, 0, 3, 1, 0, 0, 0, 2, 0, 2, b'h', b'i']),
                (ITEMS as u8, vec![1, 0, 10, 1, 2, 1, 2, 0, 0, 3, 4, 0]),
            ]
        );
    }

    /// `name`'s bytes in `rust/server/tests/vectors/hosted-family.txt`, which the Java server's `HostedFamilyVectorsTest`
    /// reads too.
    fn vector(name: &str) -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/hosted-family.txt");
        let all = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let line = all
            .lines()
            .find_map(|l| l.strip_prefix(name).and_then(|r| r.strip_prefix('\t')))
            .unwrap_or_else(|| panic!("no vector {name}"));
        (0..line.len()).step_by(2).map(|k| u8::from_str_radix(&line[k..k + 2], 16).expect("hex")).collect()
    }

    #[test]
    fn a_custom_clients_view_update_is_written_as_the_vectors_view_records() {
        let mut out = Outbox::new();
        write(&vector("view-frames"), &mut out, hosted_generator::ALL, 1, true).unwrap();
        assert_eq!(vector("view-records"), out.take());
        write(&vector("view-frames"), &mut out, hosted_generator::ALL & !hosted_generator::PLAYERS, 9, true).unwrap();
        assert_eq!(vector("view-records-no-players"), out.take(), "no players list and the bot's own updates alone");
    }

    #[test]
    fn an_opcode_no_record_carries_is_a_fault() {
        let mut out = Outbox::new();
        assert!(write(&frame(5, &[]), &mut out, hosted_generator::ALL, 0, false).is_err());
    }
}
