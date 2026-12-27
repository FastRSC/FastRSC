//! What a host tells the walker of its bot each tick: the bot itself, what it holds, and what it sees, as the server last
//! told it. The walker reads nothing else of the game, so a host that can fill a view (a JVM bot, the lab's client, the
//! daemon's sessions) drives the same steps.
//!
//! A view travels as bytes (`View::read`, `View::write`), little-endian, in this order:
//!
//! - `VERSION` (u8), then the tick (u32), the bot's tile x, y (u16 each) and `FLAG_*` bits (u8);
//! - the fight, as a host sees it (the walker keeps its swings' schedule from them): hits taken in it (u8), the NPC
//!   fought's server index (u16, `NONE16` for none), the ticks the bot last sent an attack and a walk, and last walked
//!   out of a fight (u32 each, `NONE` for never);
//! - the walk last sent: its waypoints' count (u16, 0 for none ever sent) and its last waypoint's x, y (u16 each);
//! - the skills' current and base levels, a count (u8) then a pair of u8 each;
//! - the inventory, a count (u8) then for each slot the item (u16), amount (u32) and `ITEM_*` bits (u8);
//! - the items worn apart from the inventory (worlds with an equipment tab), a count (u8) then each slot (u8), item
//!   (u16) and amount (u32);
//! - the bank as last seen open, a count (u16, `NONE16` when never seen) then each item (u16) and amount (u32);
//! - the NPCs in view, a count (u16) then each one's server index, id, x, y (u16 each) and `MOB_*` bits (u8);
//! - the other players in view, a count (u16) then each one's server index, x, y (u16 each) and `MOB_*` bits (u8);
//! - the boundaries in view, a count (u16) then each one's x, y (u16 each), direction (u8) and id (u16);
//! - the scenery in view, a count (u16) then each one's x, y, id (u16 each) and direction (u8);
//! - the ground items in view, a count (u16) then each one's x, y and id (u16 each);
//! - the open menu's options, a count (u8) then each as text (`text`);
//! - the conversation: the server index of the NPC whose menu is open (u16, `NONE16` for none or a menu of no NPC's),
//!   the open menu's ordinal in its conversation (u8, from 0), the server index of the NPC last talking to the bot
//!   (u16, `NONE16`), and the tick of the conversation's last move (u32, `NONE`);
//! - the lines shown this tick, a count (u8) then for each whether a player said it (u8: 1 for another player's chat,
//!   private message or global chat, 0 for the server's own line) and its text; then the tick of the last line shown
//!   and of the last of the server's own (u32 each, `NONE`).
//!
//! The open shop (`View::shop`) is no part of the bytes: a host that fills its view in place (the hosted engine) gives
//! it, and `read` leaves it closed.
//!
//! Text is a length (u16) then that many bytes of UTF-8. A view cut short, with a u16 list count of `NONE16` where the
//! list has no unseen state, with text that is not UTF-8, or with bytes left over, is refused (`Refused`).

/// The view's layout; a view of another is refused.
pub const VERSION: u8 = 3;
/// A tick never seen.
pub const NONE: u32 = u32::MAX;
/// A list never seen.
pub const NONE16: u16 = u16::MAX;

/// The bot is in a fight.
pub const FLAG_FIGHTING: u8 = 1;
/// A menu of options is open.
pub const FLAG_MENU: u8 = 2;
/// A conversation is running: its last move, an NPC's line to the bot or the bot's own talk or answer, is no older than
/// the longest pause a plugin takes between lines (headless-bot-java Dialog.inDialog).
pub const FLAG_DIALOG: u8 = 4;
/// The bank is open.
pub const FLAG_BANK: u8 = 8;
/// The bot took damage this tick.
pub const FLAG_HIT: u8 = 16;

/// The slot's item is worn.
pub const ITEM_WORN: u8 = 1;
/// The slot holds the item's note.
pub const ITEM_NOTED: u8 = 2;

/// The mob is in a fight.
pub const MOB_FIGHTING: u8 = 1;
/// The player is skulled.
pub const MOB_SKULLED: u8 = 2;
/// The player is one of the host's own.
pub const MOB_OURS: u8 = 4;

/// An inventory slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u16,
    pub amount: u32,
    pub bits: u8,
}

/// An item worn apart from the inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worn {
    pub slot: u8,
    pub id: u16,
    pub amount: u32,
}

/// An NPC or another player in view; a player's id is 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mob {
    pub index: u16,
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub bits: u8,
}

/// An item on the ground in view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground {
    pub x: u16,
    pub y: u16,
    pub id: u16,
}

/// A boundary or a piece of scenery in view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thing {
    pub x: u16,
    pub y: u16,
    pub id: u16,
    pub dir: u8,
}

/// One bot's view of a tick. `read` fills one in place, keeping its lists' room, so a host's bot reads each tick into
/// the same view without allocating once its lists have grown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub tick: u32,
    pub x: u16,
    pub y: u16,
    pub flags: u8,
    pub hits_this_fight: u8,
    /// The NPC fought's server index; `NONE16` for none.
    pub opponent: u16,
    pub attack_sent: u32,
    pub walk_sent: u32,
    pub retreated: u32,
    /// The walk last sent: its waypoints' count, 0 for none ever sent, and its last waypoint.
    pub walk_waypoints: u16,
    pub walk_end: (u16, u16),
    /// Each skill's current and base level.
    pub skills: Vec<(u8, u8)>,
    pub inventory: Vec<Item>,
    pub worn: Vec<Worn>,
    /// The bank as last seen open; `bank_seen` false when it never was.
    pub bank: Vec<(u16, u32)>,
    pub bank_seen: bool,
    pub npcs: Vec<Mob>,
    pub players: Vec<Mob>,
    pub boundaries: Vec<Thing>,
    pub scenery: Vec<Thing>,
    pub ground: Vec<Ground>,
    /// The texts of `menu` and `lines`, end to end.
    text: String,
    /// Each menu option's end in `text`.
    menu: Vec<usize>,
    /// The NPC whose menu is open, by server index; `NONE16` for none or a menu of no NPC's.
    pub menu_npc: u16,
    /// The open menu's ordinal in its conversation, from 0.
    pub menu_ordinal: u8,
    /// The NPC last talking to the bot, by server index; `NONE16` for none.
    pub talking: u16,
    /// The tick of the conversation's last move; `NONE` for never.
    pub dialog_at: u32,
    /// Each line's end in `text`, after the menu's, and whether a player said it.
    lines: Vec<(usize, bool)>,
    pub last_line: u32,
    /// The tick of the last of the server's own lines; `NONE` for never.
    pub last_server_line: u32,
    /// The open shop's items, none while no shop is open; filled in place by a host alone.
    pub shop: Option<Vec<ShopItem>>,
}

/// An item an open shop shows: its id, its stock, and its price in coins to buy one at that stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShopItem {
    pub id: u16,
    pub stock: u32,
    pub price: u32,
}

/// Why a view was refused: the byte it was read up to, and what was wrong there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused {
    pub at: usize,
    pub what: &'static str,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize, what: &'static str) -> Result<&'a [u8], Refused> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len()).ok_or(Refused { at: self.at, what })?;
        let s = &self.bytes[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn u8(&mut self, what: &'static str) -> Result<u8, Refused> {
        Ok(self.take(1, what)?[0])
    }

    fn u16(&mut self, what: &'static str) -> Result<u16, Refused> {
        let b = self.take(2, what)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self, what: &'static str) -> Result<u32, Refused> {
        let b = self.take(4, what)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A list's count (u16): `NONE16` is no count.
    fn count16(&mut self, what: &'static str) -> Result<u16, Refused> {
        let at = self.at;
        let n = self.u16(what)?;
        if n == NONE16 {
            return Err(Refused { at, what });
        }
        Ok(n)
    }

    fn text(&mut self, into: &mut String, what: &'static str) -> Result<(), Refused> {
        let at = self.at;
        let n = self.u16(what)? as usize;
        let s = std::str::from_utf8(self.take(n, what)?).map_err(|_| Refused { at, what })?;
        into.push_str(s);
        Ok(())
    }
}

impl Default for View {
    /// A view of nothing: no opponent, no tick ever seen.
    fn default() -> Self {
        Self {
            tick: 0,
            x: 0,
            y: 0,
            flags: 0,
            hits_this_fight: 0,
            opponent: NONE16,
            attack_sent: NONE,
            walk_sent: NONE,
            retreated: NONE,
            walk_waypoints: 0,
            walk_end: (0, 0),
            skills: Vec::new(),
            inventory: Vec::new(),
            worn: Vec::new(),
            bank: Vec::new(),
            bank_seen: false,
            npcs: Vec::new(),
            players: Vec::new(),
            boundaries: Vec::new(),
            scenery: Vec::new(),
            ground: Vec::new(),
            text: String::new(),
            menu: Vec::new(),
            menu_npc: NONE16,
            menu_ordinal: 0,
            talking: NONE16,
            dialog_at: NONE,
            lines: Vec::new(),
            last_line: NONE,
            last_server_line: NONE,
            shop: None,
        }
    }
}

/// The bytes before the skills: the version, tick, tile, flags, fight and walk sent.
const SKILLS_AT: usize = 31;

impl View {
    /// The menu's options, in order.
    pub fn menu(&self) -> impl Iterator<Item = &str> {
        ends(&self.text, 0, &self.menu)
    }

    /// The lines shown this tick, in order: whether a player said each, and its text.
    pub fn lines(&self) -> impl Iterator<Item = (bool, &str)> {
        let from = self.menu.last().copied().unwrap_or(0);
        self.lines.iter().scan(from, move |start, &(end, player)| {
            let s = &self.text[*start..end];
            *start = end;
            Some((player, s))
        })
    }

    /// The menu's options and this tick's lines set from texts, each line with whether a player said it.
    pub fn set_texts<'a>(
        &mut self,
        menu: impl IntoIterator<Item = &'a str>,
        lines: impl IntoIterator<Item = (bool, &'a str)>,
    ) {
        self.text.clear();
        self.menu.clear();
        self.lines.clear();
        for m in menu {
            self.text.push_str(m);
            self.menu.push(self.text.len());
        }
        for (player, l) in lines {
            self.text.push_str(l);
            self.lines.push((self.text.len(), player));
        }
    }

    pub fn menu_open(&self) -> bool {
        self.flags & FLAG_MENU != 0
    }

    pub fn in_dialog(&self) -> bool {
        self.flags & FLAG_DIALOG != 0
    }

    pub fn fighting(&self) -> bool {
        self.flags & FLAG_FIGHTING != 0
    }

    /// The byte the skills' count is at in a view's bytes.
    pub fn skills_byte(&self) -> usize {
        SKILLS_AT
    }

    /// The byte NPC `k`'s id is at in the bytes this view was read from.
    pub fn npc_id_byte(&self, k: usize) -> usize {
        SKILLS_AT
            + 1
            + 2 * self.skills.len()
            + 1
            + 7 * self.inventory.len()
            + 1
            + 7 * self.worn.len()
            + 2
            + 6 * self.bank.len()
            + 2
            + 9 * k
            + 2
    }

    /// The byte the boundaries' count is at.
    fn boundaries_byte(&self) -> usize {
        self.npc_id_byte(0) - 2 + 9 * self.npcs.len() + 2 + 7 * self.players.len()
    }

    /// The byte boundary `k`'s id is at in the bytes this view was read from.
    pub fn boundary_id_byte(&self, k: usize) -> usize {
        self.boundaries_byte() + 2 + 7 * k + 5
    }

    /// The byte scenery `k`'s id is at in the bytes this view was read from.
    pub fn scenery_id_byte(&self, k: usize) -> usize {
        self.boundaries_byte() + 2 + 7 * self.boundaries.len() + 2 + 7 * k + 4
    }

    /// `bytes` read into this view, which keeps its lists' room. On a refusal the view is left part read.
    pub fn read(&mut self, bytes: &[u8]) -> Result<(), Refused> {
        let r = &mut Reader { bytes, at: 0 };
        let version = r.u8("version")?;
        if version != VERSION {
            return Err(Refused { at: 0, what: "version" });
        }
        self.shop = None;
        self.tick = r.u32("tick")?;
        self.x = r.u16("x")?;
        self.y = r.u16("y")?;
        self.flags = r.u8("flags")?;
        self.hits_this_fight = r.u8("hits")?;
        self.opponent = r.u16("opponent")?;
        self.attack_sent = r.u32("attack sent")?;
        self.walk_sent = r.u32("walk sent")?;
        self.retreated = r.u32("retreated")?;
        self.walk_waypoints = r.u16("walk waypoints")?;
        self.walk_end = (r.u16("walk end")?, r.u16("walk end")?);
        self.skills.clear();
        debug_assert_eq!(r.at, SKILLS_AT);
        for _ in 0..r.u8("skills")? {
            self.skills.push((r.u8("skill")?, r.u8("skill")?));
        }
        self.inventory.clear();
        for _ in 0..r.u8("inventory")? {
            self.inventory.push(Item { id: r.u16("item")?, amount: r.u32("item")?, bits: r.u8("item")? });
        }
        self.worn.clear();
        for _ in 0..r.u8("worn")? {
            self.worn.push(Worn { slot: r.u8("worn")?, id: r.u16("worn")?, amount: r.u32("worn")? });
        }
        self.bank.clear();
        let banked = r.u16("bank")?;
        self.bank_seen = banked != NONE16;
        for _ in 0..if self.bank_seen { banked } else { 0 } {
            self.bank.push((r.u16("bank")?, r.u32("bank")?));
        }
        self.npcs.clear();
        for _ in 0..r.count16("npcs")? {
            let (index, id, x, y) = (r.u16("npc")?, r.u16("npc")?, r.u16("npc")?, r.u16("npc")?);
            self.npcs.push(Mob { index, id, x, y, bits: r.u8("npc")? });
        }
        self.players.clear();
        for _ in 0..r.count16("players")? {
            let (index, x, y) = (r.u16("player")?, r.u16("player")?, r.u16("player")?);
            self.players.push(Mob { index, id: 0, x, y, bits: r.u8("player")? });
        }
        self.boundaries.clear();
        for _ in 0..r.count16("boundaries")? {
            let (x, y, dir) = (r.u16("boundary")?, r.u16("boundary")?, r.u8("boundary")?);
            self.boundaries.push(Thing { x, y, id: r.u16("boundary")?, dir });
        }
        self.scenery.clear();
        for _ in 0..r.count16("scenery")? {
            let (x, y, id) = (r.u16("scenery")?, r.u16("scenery")?, r.u16("scenery")?);
            self.scenery.push(Thing { x, y, id, dir: r.u8("scenery")? });
        }
        self.ground.clear();
        for _ in 0..r.count16("ground")? {
            self.ground.push(Ground { x: r.u16("ground")?, y: r.u16("ground")?, id: r.u16("ground")? });
        }
        self.text.clear();
        self.menu.clear();
        for _ in 0..r.u8("menu")? {
            r.text(&mut self.text, "menu")?;
            self.menu.push(self.text.len());
        }
        self.menu_npc = r.u16("menu npc")?;
        self.menu_ordinal = r.u8("menu ordinal")?;
        self.talking = r.u16("talking")?;
        self.dialog_at = r.u32("dialog at")?;
        self.lines.clear();
        for _ in 0..r.u8("lines")? {
            let at = r.at;
            let player = match r.u8("line")? {
                0 => false,
                1 => true,
                _ => return Err(Refused { at, what: "line" }),
            };
            r.text(&mut self.text, "line")?;
            self.lines.push((self.text.len(), player));
        }
        self.last_line = r.u32("last line")?;
        self.last_server_line = r.u32("last server line")?;
        if r.at != bytes.len() {
            return Err(Refused { at: r.at, what: "bytes left over" });
        }
        Ok(())
    }

    /// This view written to `out`, after what it holds. A list longer than its count's width allows, or a text longer
    /// than a u16, is a host's bug: it panics.
    pub fn write(&self, out: &mut Vec<u8>) {
        let count8 = |n: usize| u8::try_from(n).expect("a list of a u8 count");
        let count16 = |n: usize| u16::try_from(n).ok().filter(|&c| c != NONE16).expect("a list of a u16 count");
        out.push(VERSION);
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.x.to_le_bytes());
        out.extend_from_slice(&self.y.to_le_bytes());
        out.push(self.flags);
        out.push(self.hits_this_fight);
        out.extend_from_slice(&self.opponent.to_le_bytes());
        out.extend_from_slice(&self.attack_sent.to_le_bytes());
        out.extend_from_slice(&self.walk_sent.to_le_bytes());
        out.extend_from_slice(&self.retreated.to_le_bytes());
        for v in [self.walk_waypoints, self.walk_end.0, self.walk_end.1] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(count8(self.skills.len()));
        for &(c, b) in &self.skills {
            out.extend_from_slice(&[c, b]);
        }
        out.push(count8(self.inventory.len()));
        for i in &self.inventory {
            out.extend_from_slice(&i.id.to_le_bytes());
            out.extend_from_slice(&i.amount.to_le_bytes());
            out.push(i.bits);
        }
        out.push(count8(self.worn.len()));
        for w in &self.worn {
            out.push(w.slot);
            out.extend_from_slice(&w.id.to_le_bytes());
            out.extend_from_slice(&w.amount.to_le_bytes());
        }
        if self.bank_seen {
            out.extend_from_slice(&count16(self.bank.len()).to_le_bytes());
            for &(id, amount) in &self.bank {
                out.extend_from_slice(&id.to_le_bytes());
                out.extend_from_slice(&amount.to_le_bytes());
            }
        } else {
            out.extend_from_slice(&NONE16.to_le_bytes());
        }
        out.extend_from_slice(&count16(self.npcs.len()).to_le_bytes());
        for m in &self.npcs {
            for v in [m.index, m.id, m.x, m.y] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.push(m.bits);
        }
        out.extend_from_slice(&count16(self.players.len()).to_le_bytes());
        for m in &self.players {
            for v in [m.index, m.x, m.y] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.push(m.bits);
        }
        out.extend_from_slice(&count16(self.boundaries.len()).to_le_bytes());
        for t in &self.boundaries {
            out.extend_from_slice(&t.x.to_le_bytes());
            out.extend_from_slice(&t.y.to_le_bytes());
            out.push(t.dir);
            out.extend_from_slice(&t.id.to_le_bytes());
        }
        out.extend_from_slice(&count16(self.scenery.len()).to_le_bytes());
        for t in &self.scenery {
            for v in [t.x, t.y, t.id] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.push(t.dir);
        }
        out.extend_from_slice(&count16(self.ground.len()).to_le_bytes());
        for g in &self.ground {
            for v in [g.x, g.y, g.id] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        let text = |out: &mut Vec<u8>, s: &str| {
            out.extend_from_slice(&u16::try_from(s.len()).expect("a text of a u16 length").to_le_bytes());
            out.extend_from_slice(s.as_bytes());
        };
        out.push(count8(self.menu.len()));
        for m in self.menu() {
            text(out, m);
        }
        out.extend_from_slice(&self.menu_npc.to_le_bytes());
        out.push(self.menu_ordinal);
        out.extend_from_slice(&self.talking.to_le_bytes());
        out.extend_from_slice(&self.dialog_at.to_le_bytes());
        out.push(count8(self.lines.len()));
        for (player, l) in self.lines() {
            out.push(u8::from(player));
            text(out, l);
        }
        out.extend_from_slice(&self.last_line.to_le_bytes());
        out.extend_from_slice(&self.last_server_line.to_le_bytes());
    }
}

/// The texts ending at `ends` in `text`, the first starting at `from`.
fn ends<'a>(text: &'a str, from: usize, ends: &'a [usize]) -> impl Iterator<Item = &'a str> {
    ends.iter().scan(from, move |start, &end| {
        let s = &text[*start..end];
        *start = end;
        Some(s)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> View {
        let mut v = View {
            tick: 7,
            x: 122,
            y: 647,
            flags: FLAG_FIGHTING | FLAG_MENU,
            hits_this_fight: 2,
            opponent: 3,
            attack_sent: 4,
            walk_sent: NONE,
            retreated: NONE,
            skills: vec![(10, 12), (99, 99)],
            inventory: vec![Item { id: 10, amount: 5000, bits: 0 }, Item { id: 1, amount: 1, bits: ITEM_WORN }],
            worn: vec![Worn { slot: 4, id: 81, amount: 1 }],
            bank: vec![(373, 20)],
            bank_seen: true,
            npcs: vec![Mob { index: 3, id: 21, x: 121, y: 648, bits: MOB_FIGHTING }],
            players: vec![Mob { index: 9, id: 0, x: 130, y: 640, bits: MOB_SKULLED }],
            boundaries: vec![Thing { x: 137, y: 668, id: 2, dir: 1 }],
            scenery: vec![Thing { x: 138, y: 1595, id: 5, dir: 0 }],
            ground: vec![Ground { x: 139, y: 1596, id: 10 }],
            walk_waypoints: 3,
            walk_end: (125, 650),
            menu_npc: 3,
            menu_ordinal: 1,
            talking: 3,
            dialog_at: 5,
            last_line: 6,
            last_server_line: 5,
            ..View::default()
        };
        v.set_texts(["Yes please", "No thanks"], [(false, "You pay 30 coins"), (true, "é")]);
        v
    }

    #[test]
    fn a_view_reads_back_as_written() {
        let v = sample();
        let mut bytes = Vec::new();
        v.write(&mut bytes);
        let mut back = View::default();
        back.read(&bytes).unwrap();
        assert_eq!(back, v);
        assert_eq!(back.menu().collect::<Vec<_>>(), ["Yes please", "No thanks"]);
        assert_eq!(back.lines().collect::<Vec<_>>(), [(false, "You pay 30 coins"), (true, "é")]);
    }

    #[test]
    fn a_things_u16s_read_back_whole_at_their_greatest() {
        let mut v = sample();
        v.boundaries = vec![Thing { x: u16::MAX, y: u16::MAX, id: u16::MAX, dir: 3 }];
        v.scenery = vec![Thing { x: u16::MAX, y: u16::MAX, id: u16::MAX, dir: 7 }];
        let mut bytes = Vec::new();
        v.write(&mut bytes);
        let mut back = View::default();
        back.read(&bytes).unwrap();
        assert_eq!(back, v);
    }

    #[test]
    fn the_skills_and_an_npcs_boundarys_and_scenerys_ids_are_found_at_their_bytes() {
        let v = sample();
        let mut bytes = Vec::new();
        v.write(&mut bytes);
        assert_eq!(bytes[v.skills_byte()] as usize, v.skills.len());
        let at = v.npc_id_byte(0);
        assert_eq!(u16::from_le_bytes([bytes[at], bytes[at + 1]]), v.npcs[0].id);
        assert_eq!(u16::from_le_bytes([bytes[at - 2], bytes[at - 1]]), v.npcs[0].index);
        let at = v.boundary_id_byte(0);
        assert_eq!(u16::from_le_bytes([bytes[at], bytes[at + 1]]), v.boundaries[0].id);
        let at = v.scenery_id_byte(0);
        assert_eq!(u16::from_le_bytes([bytes[at], bytes[at + 1]]), v.scenery[0].id);
    }

    #[test]
    fn a_bank_never_seen_reads_back_unseen() {
        let mut v = sample();
        v.bank.clear();
        v.bank_seen = false;
        let mut bytes = Vec::new();
        v.write(&mut bytes);
        let mut back = sample();
        back.read(&bytes).unwrap();
        assert!(!back.bank_seen && back.bank.is_empty());
    }

    #[test]
    fn a_view_read_into_a_used_one_keeps_its_room() {
        let mut bytes = Vec::new();
        sample().write(&mut bytes);
        let mut v = View::default();
        v.read(&bytes).unwrap();
        let room = (v.npcs.capacity(), v.text.capacity());
        v.read(&bytes).unwrap();
        assert_eq!((v.npcs.capacity(), v.text.capacity()), room);
    }

    #[test]
    fn a_short_long_or_other_version_view_is_refused() {
        let mut bytes = Vec::new();
        sample().write(&mut bytes);
        let mut v = View::default();
        assert_eq!(v.read(&bytes[..bytes.len() - 1]).unwrap_err().what, "last server line");
        let mut one = View::default();
        one.set_texts([], [(false, "a")]);
        let mut said = Vec::new();
        one.write(&mut said);
        let flag = said.len() - 8 - 3 - 1;
        said[flag] = 2;
        assert_eq!(v.read(&said).unwrap_err(), Refused { at: flag, what: "line" });
        let mut long = bytes.clone();
        long.push(0);
        assert_eq!(v.read(&long).unwrap_err(), Refused { at: bytes.len(), what: "bytes left over" });
        let mut other = bytes;
        other[0] = VERSION + 1;
        assert_eq!(v.read(&other).unwrap_err().what, "version");
    }

    #[test]
    fn an_unseen_count_is_refused_for_a_list_always_seen() {
        let mut bytes = Vec::new();
        View::default().write(&mut bytes);
        let npcs = 36;
        assert_eq!(bytes[npcs - 2..npcs], NONE16.to_le_bytes(), "the bank, never seen");
        bytes[npcs..npcs + 2].copy_from_slice(&NONE16.to_le_bytes());
        assert_eq!(View::default().read(&bytes).unwrap_err(), Refused { at: npcs, what: "npcs" });
    }

    /// A view of the shared fixture's state, as hbj's StepView fills one.
    fn of_state(s: &serde_json::Value) -> View {
        let n = |v: &serde_json::Value| v.as_i64().expect("a number");
        let u16s = |v: &serde_json::Value| v.as_array().unwrap().iter().map(|x| n(x) as u16).collect::<Vec<_>>();
        let list = |k: &str| s[k].as_array().unwrap().clone();
        let tick = |v: &serde_json::Value| if n(v) < 0 { NONE } else { n(v) as u32 };
        let u16of = |v: &serde_json::Value| n(v) as u16;
        let fight = s["fight"].as_array().unwrap();
        let walk = u16s(&s["walk"]);
        let mut v = View {
            tick: n(&s["tick"]) as u32,
            x: n(&s["at"][0]) as u16,
            y: n(&s["at"][1]) as u16,
            flags: n(&s["flags"]) as u8,
            hits_this_fight: n(&fight[0]) as u8,
            opponent: n(&fight[1]) as u16,
            attack_sent: tick(&fight[2]),
            walk_sent: tick(&fight[3]),
            retreated: tick(&fight[4]),
            walk_waypoints: walk[0],
            walk_end: (walk[1], walk[2]),
            skills: list("skill").iter().map(|p| (n(&p[0]) as u8, n(&p[1]) as u8)).collect(),
            inventory: list("item")
                .iter()
                .map(|i| Item { id: n(&i[0]) as u16, amount: n(&i[1]) as u32, bits: n(&i[2]) as u8 })
                .collect(),
            worn: list("worn")
                .iter()
                .map(|w| Worn { slot: n(&w[0]) as u8, id: n(&w[1]) as u16, amount: n(&w[2]) as u32 })
                .collect(),
            bank: list("banked").iter().map(|b| (n(&b[0]) as u16, n(&b[1]) as u32)).collect(),
            bank_seen: s["bankSeen"].as_bool().unwrap(),
            npcs: list("npc")
                .iter()
                .map(|m| {
                    let m = u16s(m);
                    Mob { index: m[0], id: m[1], x: m[2], y: m[3], bits: m[4] as u8 }
                })
                .collect(),
            players: list("player")
                .iter()
                .map(|m| {
                    let m = u16s(m);
                    Mob { index: m[0], id: 0, x: m[1], y: m[2], bits: m[3] as u8 }
                })
                .collect(),
            boundaries: list("boundary")
                .iter()
                .map(|t| {
                    let t = u16s(t);
                    Thing { x: t[0], y: t[1], dir: t[2] as u8, id: t[3] }
                })
                .collect(),
            scenery: list("scenery")
                .iter()
                .map(|t| {
                    let t = u16s(t);
                    Thing { x: t[0], y: t[1], id: t[2], dir: t[3] as u8 }
                })
                .collect(),
            ground: list("ground")
                .iter()
                .map(|g| {
                    let g = u16s(g);
                    Ground { x: g[0], y: g[1], id: g[2] }
                })
                .collect(),
            last_line: tick(&s["lastLine"]),
            last_server_line: tick(&s["lastServerLine"]),
            ..View::default()
        };
        let d = list("dialog");
        (v.menu_npc, v.menu_ordinal, v.talking, v.dialog_at) =
            (u16of(&d[0]), d[1].as_u64().unwrap() as u8, u16of(&d[2]), tick(&d[3]));
        let menu = list("option").iter().map(|t| t.as_str().unwrap().to_owned()).collect::<Vec<_>>();
        let lines = list("line")
            .iter()
            .map(|l| (l[0].as_u64().unwrap() == 1, l[1].as_str().unwrap().to_owned()))
            .collect::<Vec<_>>();
        v.set_texts(menu.iter().map(String::as_str), lines.iter().map(|(p, t)| (*p, t.as_str())));
        v
    }

    /// The hosts' encoders are tested against the fixture's bytes, so a layout change writes them anew here: with
    /// `WALK_VIEW_FIXTURE=write`, each case's hex is replaced by the bytes this view writes.
    #[test]
    fn the_shared_fixtures_states_write_its_bytes_and_read_back() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/view-fixture.json");
        let text = std::fs::read_to_string(path).unwrap();
        let cases: serde_json::Value = serde_json::from_str(&text).unwrap();
        let rewrite = std::env::var("WALK_VIEW_FIXTURE").is_ok_and(|v| v == "write");
        let mut written = text.clone();
        for c in cases.as_array().unwrap() {
            let v = of_state(&c["state"]);
            let mut bytes = Vec::new();
            v.write(&mut bytes);
            let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            if rewrite {
                written = written.replacen(
                    &format!("\"hex\": \"{}\"", c["hex"].as_str().unwrap()),
                    &format!("\"hex\": \"{hex}\""),
                    1,
                );
                continue;
            }
            assert_eq!(hex, c["hex"].as_str().unwrap(), "{}", c["name"]);
            let mut back = View::default();
            back.read(&bytes).unwrap();
            assert_eq!(back, v, "{}", c["name"]);
        }
        if rewrite {
            std::fs::write(path, written).unwrap();
        }
    }

    #[test]
    fn a_default_view_has_seen_nothing() {
        let v = View::default();
        assert_eq!(
            (v.opponent, v.attack_sent, v.walk_sent, v.retreated, v.last_line),
            (NONE16, NONE, NONE, NONE, NONE)
        );
        let mut bytes = Vec::new();
        v.write(&mut bytes);
        let mut back = View { tick: 7, ..View::default() };
        back.read(&bytes).unwrap();
        assert_eq!(back, v);
    }
}
