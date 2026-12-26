//! `View`: what one client knows of the world, from the frames the server sends it: its server index and tile, its
//! inventory and hits, the NPCs and ground items in view, an open menu, bank, shop or trade, and the last server
//! message. Only the frames that feed these are parsed; the rest are skipped by length. One client's reader owns it.

use crate::wire::Bits;
use fastrsc_java::string::decode_utf8;
use std::sync::Arc;

pub const MAX_NPCS: usize = 255;
pub const MAX_ITEMS: usize = 48;

/// The step each walking sprite stands for (`Formulae.getDirection`, Mob.direction).
pub const STEP_X: [i32; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
pub const STEP_Y: [i32; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];

pub struct View {
    /// Whether an item stacks, by id: the inventory frames carry an amount only for a stack or a note.
    stackable: Arc<Vec<bool>>,
    notes: bool,
    bits: Bits,

    pub index: i32,
    pub x: i32,
    pub y: i32,
    pub sprite: i32,
    /// The players this one had in view last tick: its local list's size, which the update starts with.
    pub in_view: i32,
    pub placed: bool,
    pub tick: i64,

    pub inv_id: [i32; 30],
    pub inv_amount: [i32; 30],
    pub inv_wielded: [bool; 30],
    pub inv_count: i32,
    pub inv_changes: i32,

    pub hits: i32,
    pub max_hits: i32,

    pub npc_index: [i32; MAX_NPCS],
    pub npc_id: [i32; MAX_NPCS],
    pub npc_x: [i32; MAX_NPCS],
    pub npc_y: [i32; MAX_NPCS],
    pub npc_sprite: [i32; MAX_NPCS],
    pub npc_count: i32,

    pub item_id: [i32; MAX_ITEMS],
    pub item_x: [i32; MAX_ITEMS],
    pub item_y: [i32; MAX_ITEMS],
    pub item_count: i32,

    pub menu_options: i32,
    /// The open menu's options, as 245 names them.
    pub menu: Vec<String>,
    pub bank_open: bool,
    pub shop_open: bool,
    /// The open shop's items and their stock, as 101 opened it.
    pub shop: Vec<(i32, i32)>,
    pub trade_with: i32,
    pub trade_offered: bool,
    pub trade_confirm: bool,
    pub trades: i32,
    pub dead: bool,
    pub sleeping: bool,
    pub message: String,
    pub message_type: i32,
    /// The sender of the last message that names one (a trade request's, type 6, has no text).
    pub message_sender: String,
    pub messages: i32,
    pub desyncs: i32,
}

fn u8_at(b: &[u8], at: usize) -> i32 {
    b[at] as i32
}

fn s8_at(b: &[u8], at: usize) -> i32 {
    b[at] as i8 as i32
}

pub fn u16_at(b: &[u8], at: usize) -> i32 {
    (b[at] as i32) << 8 | b[at + 1] as i32
}

pub fn s32_at(b: &[u8], at: usize) -> i32 {
    i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A 6-bit mob offset: 0 to 31 as it is, 32 to 63 less 64 (DataConversions.getMobCoordOffset).
fn offset(v: i32) -> i32 {
    if v > 31 { v - 64 } else { v }
}

fn line(b: &[u8], from: usize, end: usize) -> usize {
    let mut to = from;
    while to < end && b[to] != 10 {
        to += 1;
    }
    to
}

impl View {
    pub fn new(stackable: Arc<Vec<bool>>, notes: bool) -> View {
        View {
            stackable,
            notes,
            bits: Bits::default(),
            index: -1,
            x: 0,
            y: 0,
            sprite: 0,
            in_view: 0,
            placed: false,
            tick: 0,
            inv_id: [0; 30],
            inv_amount: [0; 30],
            inv_wielded: [false; 30],
            inv_count: 0,
            inv_changes: 0,
            hits: 0,
            max_hits: 0,
            npc_index: [0; MAX_NPCS],
            npc_id: [0; MAX_NPCS],
            npc_x: [0; MAX_NPCS],
            npc_y: [0; MAX_NPCS],
            npc_sprite: [0; MAX_NPCS],
            npc_count: 0,
            item_id: [0; MAX_ITEMS],
            item_x: [0; MAX_ITEMS],
            item_y: [0; MAX_ITEMS],
            item_count: 0,
            menu_options: 0,
            menu: Vec::new(),
            bank_open: false,
            shop_open: false,
            shop: Vec::new(),
            trade_with: -1,
            trade_offered: false,
            trade_confirm: false,
            trades: 0,
            dead: false,
            sleeping: false,
            message: String::new(),
            message_type: 0,
            message_sender: String::new(),
            messages: 0,
            desyncs: 0,
        }
    }

    /// One frame: `len` bytes of payload at `at` in `b`, the client's read buffer, which holds at least 1024 bytes:
    /// a short frame read past its payload reads what the buffer held, as the Java client's does.
    pub fn frame(&mut self, opcode: i32, b: &[u8], at: usize, len: usize) {
        match opcode {
            25 => self.index = u16_at(b, at),
            191 => {
                self.bits.on(at, len);
                self.x = self.bits.read(b, 11);
                self.y = self.bits.read(b, 13);
                self.sprite = self.bits.read(b, 4);
                self.in_view = self.bits.read(b, 8);
                self.placed = true;
                self.tick += 1;
            }
            79 => self.npcs(b, at, len),
            99 => self.ground_items(b, at, len),
            53 => self.inventory(b, at, len),
            90 => self.inventory_item(b, at, len),
            123 => self.inventory_remove(u8_at(b, at)),
            156 => {
                let n = (len as i32 - 1) / 6;
                if n > 3 {
                    self.hits = u8_at(b, at + 3);
                    self.max_hits = u8_at(b, at + n as usize + 3);
                }
            }
            159 => {
                if u8_at(b, at) == 3 {
                    self.hits = u8_at(b, at + 1);
                    self.max_hits = u8_at(b, at + 2);
                }
            }
            245 => {
                self.menu_options = 1.max(u8_at(b, at));
                self.menu.clear();
                let end = at + len;
                let mut from = at + 1;
                while from < end && self.menu.len() < self.menu_options as usize {
                    let to = line(b, from, end);
                    self.menu.push(decode_utf8(&b[from..to]));
                    from = to + 1;
                }
            }
            252 => {
                self.menu_options = 0;
                self.menu.clear();
            }
            42 => self.bank_open = true,
            203 => self.bank_open = false,
            101 => {
                self.shop_open = true;
                self.shop.clear();
                let n = u8_at(b, at) as usize;
                for i in 0..n {
                    let o = at + 5 + i * 6;
                    if o + 4 > at + len {
                        break;
                    }
                    self.shop.push((u16_at(b, o), u16_at(b, o + 2)));
                }
            }
            137 => self.shop_open = false,
            92 => {
                self.trade_with = u16_at(b, at);
                self.trade_offered = false;
                self.trade_confirm = false;
            }
            97 => self.trade_offered = len > 2 && u8_at(b, at) > 0,
            20 => self.trade_confirm = true,
            128 => {
                if self.trade_confirm {
                    self.trades += 1;
                }
                self.trade_with = -1;
                self.trade_confirm = false;
                self.trade_offered = false;
            }
            83 => self.dead = true,
            117 => self.sleeping = true,
            84 => self.sleeping = false,
            131 => {
                // icon (int), type, the has-sender flag, the text up to its newline, then the sender's name twice.
                self.message_type = u8_at(b, at + 4);
                let sender = b[at + 5] != 0;
                let from = at + 6;
                let end = at + len;
                let to = line(b, from, end);
                self.message = decode_utf8(&b[from..to]);
                if sender && to < end {
                    let name_end = line(b, to + 1, end);
                    self.message_sender = decode_utf8(&b[to + 1..name_end]);
                } else {
                    self.message_sender = String::new();
                }
                self.messages += 1;
            }
            _ => {}
        }
    }

    /// 79 (GameStateUpdater.java:144-287): the known NPCs in the order they were added, each kept, moved one step,
    /// turned or removed, then the new ones with their index, offsets from this player, sprite and id.
    fn npcs(&mut self, b: &[u8], at: usize, len: usize) {
        let mut r = std::mem::take(&mut self.bits);
        r.on(at, len);
        let known = r.read(b, 8);
        if known != self.npc_count {
            self.desyncs += 1;
        }
        let mut kept = 0usize;
        for i in 0..known as usize {
            let mut keep = (i as i32) < self.npc_count;
            if r.read(b, 1) == 1 {
                if r.read(b, 1) == 0 {
                    let dir = r.read(b, 3) as usize;
                    if keep {
                        self.npc_x[i] += STEP_X[dir];
                        self.npc_y[i] += STEP_Y[dir];
                        self.npc_sprite[i] = dir as i32;
                    }
                } else {
                    let s = r.read(b, 2);
                    if s == 3 {
                        keep = false;
                    } else {
                        let low = r.read(b, 2);
                        if keep {
                            self.npc_sprite[i] = s << 2 | low;
                        }
                    }
                }
            }
            if keep {
                self.npc_index[kept] = self.npc_index[i];
                self.npc_id[kept] = self.npc_id[i];
                self.npc_x[kept] = self.npc_x[i];
                self.npc_y[kept] = self.npc_y[i];
                self.npc_sprite[kept] = self.npc_sprite[i];
                kept += 1;
            }
        }
        self.npc_count = kept as i32;
        while r.left() >= 38 && (self.npc_count as usize) < MAX_NPCS {
            let n = self.npc_count as usize;
            self.npc_index[n] = r.read(b, 12);
            self.npc_x[n] = self.x + offset(r.read(b, 6));
            self.npc_y[n] = self.y + offset(r.read(b, 6));
            self.npc_sprite[n] = r.read(b, 4);
            self.npc_id[n] = r.read(b, 10);
            self.npc_count += 1;
        }
        self.bits = r;
    }

    /// 99: a tile cleared (255 and its offsets), an item gone (its id + 32768) or one placed, each at an offset.
    fn ground_items(&mut self, b: &[u8], at: usize, len: usize) {
        let end = at + len;
        let entry = if self.notes { 5 } else { 4 };
        let mut p = at;
        while p < end {
            if u8_at(b, p) == 255 {
                if p + entry - 1 > end {
                    break;
                }
                let gx = self.x + s8_at(b, p + 1);
                let gy = self.y + s8_at(b, p + 2);
                let mut i = self.item_count - 1;
                while i >= 0 {
                    let k = i as usize;
                    if self.item_x[k] == gx && self.item_y[k] == gy {
                        self.remove_item(k);
                    }
                    i -= 1;
                }
                p += entry - 1;
            } else {
                if p + entry > end {
                    break;
                }
                let mut id = u16_at(b, p);
                let gx = self.x + s8_at(b, p + 2);
                let gy = self.y + s8_at(b, p + 3);
                if id >= 32768 {
                    id -= 32768;
                    for i in 0..self.item_count as usize {
                        if self.item_id[i] == id && self.item_x[i] == gx && self.item_y[i] == gy {
                            self.remove_item(i);
                            break;
                        }
                    }
                } else if (self.item_count as usize) < MAX_ITEMS {
                    let n = self.item_count as usize;
                    self.item_id[n] = id;
                    self.item_x[n] = gx;
                    self.item_y[n] = gy;
                    self.item_count += 1;
                }
                p += entry;
            }
        }
    }

    fn remove_item(&mut self, i: usize) {
        self.item_count -= 1;
        let last = self.item_count as usize;
        self.item_id[i] = self.item_id[last];
        self.item_x[i] = self.item_x[last];
        self.item_y[i] = self.item_y[last];
    }

    /// 53: the count, then per item its id, wielded and noted bytes, and an amount for a stack or a note.
    fn inventory(&mut self, b: &[u8], at: usize, len: usize) {
        let n = u8_at(b, at) as usize;
        let mut p = at + 1;
        let end = at + len;
        self.inv_count = 0;
        let mut i = 0;
        while i < n && i < 30 && p + 4 <= end {
            let id = u16_at(b, p);
            let wielded = b[p + 2] != 0;
            let noted = b[p + 3] != 0;
            p += 4;
            let mut amount = 1;
            if (noted || self.stacks(id)) && p + 4 <= end {
                amount = s32_at(b, p);
                p += 4;
            }
            self.inv_id[i] = id;
            self.inv_amount[i] = amount;
            self.inv_wielded[i] = wielded;
            self.inv_count += 1;
            i += 1;
        }
        self.inv_changes += 1;
    }

    /// 90: the slot, then the id (+32768 when wielded) and noted byte and a stack's amount; an empty slot all zeros.
    fn inventory_item(&mut self, b: &[u8], at: usize, len: usize) {
        let slot = u8_at(b, at);
        if slot >= 30 {
            return;
        }
        let raw = u16_at(b, at + 1);
        let wielded = raw >= 32768;
        let mut id = raw & 0x7FFF;
        let mut amount = 1;
        if len == 9 {
            // An emptied slot: three zero fields.
            id = -1;
            amount = 0;
        } else if len >= 8 && (b[at + 3] != 0 || self.stacks(id)) {
            amount = s32_at(b, at + 4);
        }
        let s = slot as usize;
        self.inv_id[s] = id;
        self.inv_amount[s] = amount;
        self.inv_wielded[s] = wielded;
        if slot >= self.inv_count {
            self.inv_count = slot + 1;
        }
        self.inv_changes += 1;
    }

    fn inventory_remove(&mut self, slot: i32) {
        if slot >= self.inv_count {
            return;
        }
        for i in slot as usize..(self.inv_count - 1) as usize {
            self.inv_id[i] = self.inv_id[i + 1];
            self.inv_amount[i] = self.inv_amount[i + 1];
            self.inv_wielded[i] = self.inv_wielded[i + 1];
        }
        self.inv_count -= 1;
        self.inv_changes += 1;
    }

    fn stacks(&self, id: i32) -> bool {
        id >= 0 && (id as usize) < self.stackable.len() && self.stackable[id as usize]
    }

    /// The first slot holding `id`, or -1.
    pub fn slot_of(&self, id: i32) -> i32 {
        for i in 0..self.inv_count as usize {
            if self.inv_id[i] == id {
                return i as i32;
            }
        }
        -1
    }

    pub fn amount_of(&self, id: i32) -> i32 {
        let mut n = 0i32;
        for i in 0..self.inv_count as usize {
            if self.inv_id[i] == id {
                n = n.wrapping_add(self.inv_amount[i]);
            }
        }
        n
    }

    pub fn full(&self) -> bool {
        self.inv_count >= 30
    }

    pub fn fighting(&self) -> bool {
        self.sprite == 8 || self.sprite == 9
    }
}
