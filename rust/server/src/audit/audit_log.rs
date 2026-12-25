//! `fastrsc.server.audit.AuditLog`, the game thread's half: a world's audit log (docs/item-integrity.md §14.6): what
//! passed between characters, what each save covered and how the store answered it, and, where the world asks for
//! it, every change of an inventory, a bank or what is worn. A file per world and hour,
//! `<dir>/<world's name>-<yyyyMMdd>-<HH>.audit` (UTC), appended to and gzipped once its hour is over:
//! a deliberate deviation (design §2, D-audit-log).
//!
//! The game thread appends records, and [`AuditLog::flush`] formats them and hands the bytes to the log's file
//! ([`AuditFile`], the host's writer thread: `host::audit_writer`), which writes each flush in order, so the game
//! thread never waits on the disk. The save pass flushes before it hands a save to the store, and the store's commit
//! waits for that flush to be written ([`crate::persist::character_store::AuditBarrier`]), so the lines of everything
//! a stored save covers reached the operating system before the commit was sent. Nothing here throws into the game.
//!
//! A line is tab-separated: its kind, the wall clock at its flush (epoch ms), the save pass it happened before
//! (`GameWorld.save_pass`), the world's number, then
//! - `H`, one side of a hand-over, and `M`, a change at a container's funnel: character id, name, container
//!   (`I`nventory, `B`ank, `E`quipment), item id, noted (0 or 1), signed amount, cause, and the pairing number the
//!   two sides of a hand-over share (0 on `M`);
//! - `F`, a hand-over one of whose sides could not be saved: as `H`, then `possible-duplicate` (the character gave)
//!   or `possible-loss` (it received), the cluster's number and the other character's id;
//! - `T`, a save taken by the pass: character id, name, `save`, `autosave` or `logout`, the cluster's number (0
//!   alone), its members' ids and, where movements are logged, the [`sum`] of what the character holds as the save
//!   takes it, in hex; or a character an auction house operation writes: id, name, `auction`, the operation's cluster
//!   number, the ids of the characters it writes, its player's first. Its hand-over lines come just before;
//! - `A`, the store's answer: character id, name, `committed`, `refused`, `unreachable` or `session-lost`, the
//!   cluster's number, the reason; for an auction house operation, the player's id and name, `committed`, `refused`,
//!   `unknown` (held until the store says whether it landed, then a second line) or `session-lost`, its cluster
//!   number, then `auction`, its key and a detail: a sale's listing id; and for each other character it left out, its
//!   session lost alone, a `session-lost` line and its hand-overs' `F` lines;
//! - `C`, a cluster the store split: its number, `split`, the ids committed, the ids refused;
//! - `B`, a boot, and `Z`, a clean stop: the instance's number. A boot not preceded by a stop followed a death: what
//!   stood on the ground or in a shop's stock then is gone, and so is whatever a character's last committed save does
//!   not cover.

use crate::model::Player;
use crate::persist::handover::Handover;
use std::borrow::Cow;

pub const INVENTORY: u8 = b'I';
pub const BANK: u8 = b'B';
pub const EQUIPMENT: u8 = b'E';

pub const DROP: &str = "drop";
pub const TAKE: &str = "take";
pub const TRADE: &str = "trade";
pub const STAKE: &str = "stake";
pub const DEATH: &str = "death";
pub const SHOP_SALE: &str = "shop-sale";
pub const SHOP_BUY: &str = "shop-buy";
pub const USE_ON_PLAYER: &str = "use-on-player";
pub const STAFF: &str = "staff";
pub const AMMUNITION: &str = "ammunition";
/// An item that found no room in the pack it was meant for and went to the ground.
pub const OVERFLOW: &str = "overflow";
/// An item a script laid on the ground for the player it acts for.
pub const LAID: &str = "laid";
pub const AUCTION: &str = "auction";
pub const AUCTION_PAY: &str = "auction-pay";
pub const AUCTION_CANCEL: &str = "auction-cancel";
pub const AUCTION_COLLECT: &str = "auction-collect";

/// The log's file: the host's writer, which writes each flush handed to it in order on a thread of its own.
pub trait AuditFile {
    /// The wall clock flushes are stamped with and the hours are named by, epoch ms (`System.currentTimeMillis`).
    fn now(&self) -> i64;

    /// A flush's lines, formatted at `at`: its number. Past the bytes the writer may hold, it waits for the writer.
    fn hand(&self, bytes: Vec<u8>, lines: i32, at: i64) -> i64;

    /// The number of the last flush handed.
    fn handed(&self) -> i64;

    /// The writer stopped once it has written every flush, the file synced and closed.
    fn end(&self);
}

/// A cause, as what the game thread is doing names it.
pub type Cause = Cow<'static, str>;

struct Record {
    kind: u8,
    /// `H` and `M`: the character's id and name.
    who: Option<(i64, String)>,
    /// The cause of `H` and `M`; the columns of the rest.
    text: Cause,
    pass: i64,
    container: u8,
    item: i32,
    noted: bool,
    amount: i64,
    pair: i64,
}

pub struct AuditLog {
    file: Option<Box<dyn AuditFile>>,
    world: i32,
    movements: bool,
    /// The boot's wall clock, which names this run in its `B` and `Z` lines.
    instance: i64,
    /// What the game thread is doing, for the cause of a change no hand-over names: the event or the packet being
    /// run, set by whoever runs it; none between them.
    pub scope: Option<Cause>,
    /// The name of the script the game thread is running, none outside one; set by the content runtime.
    pub running: Option<Cause>,
    records: Vec<Record>,
    out: Vec<u8>,
    closed: bool,
}

impl Default for AuditLog {
    /// A world's log that writes nothing: a world with no log directory, or with the log off (AuditLog.java:175).
    fn default() -> AuditLog {
        AuditLog {
            file: None,
            world: 0,
            movements: false,
            instance: 0,
            scope: None,
            running: None,
            records: Vec::new(),
            out: Vec::new(),
            closed: false,
        }
    }
}

impl AuditLog {
    /// The log of the world number `world` writing to `file`, its boot line written (AuditLog.java:199-233): the
    /// instance is the boot's wall clock.
    pub fn open(file: Box<dyn AuditFile>, world: i32, movements: bool) -> AuditLog {
        let instance = file.now();
        let mut a = AuditLog {
            file: Some(file),
            world,
            movements,
            instance,
            records: Vec::with_capacity(256),
            out: Vec::with_capacity(8192),
            ..AuditLog::default()
        };
        let boot = format!("{}\t{}", a.instance, if a.movements { "movements" } else { "hand-overs" });
        a.text(b'B', 0, boot);
        a.flush();
        a
    }

    /// Whether anything is written at all.
    pub fn on(&self) -> bool {
        self.file.is_some()
    }

    /// Whether container changes are logged.
    pub fn movements(&self) -> bool {
        self.movements
    }

    /// One side of a hand-over: `amount` is what the character's container gained, negative for what it gave.
    #[allow(clippy::too_many_arguments)]
    pub fn side(
        &mut self,
        p: &Player,
        pass: i64,
        container: u8,
        item: i32,
        noted: bool,
        amount: i64,
        cause: impl Into<Cause>,
        pair: i64,
    ) {
        if self.file.is_none() {
            return;
        }
        self.add(b'H', Some(p), cause.into(), pass, container, item, noted, amount, pair);
    }

    /// A container of the character's changed by `amount`; logged where the world logs movements.
    pub fn moved(&mut self, p: &Player, pass: i64, container: u8, item: i32, noted: bool, amount: i64) {
        if !self.movements {
            return;
        }
        let cause = self.running.clone().or_else(|| self.scope.clone()).unwrap_or(Cow::Borrowed(ENGINE));
        self.add(b'M', Some(p), cause, pass, container, item, noted, amount, 0);
    }

    /// A line of `kind` whose columns after the world's number are `columns`, tab-separated.
    pub fn text(&mut self, kind: u8, pass: i64, columns: impl Into<Cause>) {
        if self.file.is_none() {
            return;
        }
        self.add(kind, None, columns.into(), pass, b' ', 0, false, 0, 0);
    }

    /// An `F` line: `p`'s side of a hand-over of cluster `cluster` with the character `other`, which the store may
    /// hold for one of the two and not the other.
    pub fn flagged(&mut self, p: &Player, h: &Handover, cluster: i64) {
        if self.file.is_none() {
            return;
        }
        let gave = h.giver == p.database_id();
        let line = format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            p.database_id(),
            p.username,
            INVENTORY as char,
            h.item,
            if h.noted { 1 } else { 0 },
            if gave { h.amount.wrapping_neg() } else { h.amount },
            h.cause,
            h.pair,
            if gave { "possible-duplicate" } else { "possible-loss" },
            cluster,
            if gave { h.taker } else { h.giver }
        );
        self.text(b'F', h.pass, line);
    }

    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        kind: u8,
        who: Option<&Player>,
        text: Cause,
        pass: i64,
        container: u8,
        item: i32,
        noted: bool,
        amount: i64,
        pair: i64,
    ) {
        self.records.push(Record {
            kind,
            who: who.map(|p| (p.database_id(), p.username.clone())),
            text,
            pass,
            container,
            item,
            noted,
            amount,
            pair,
        });
    }

    /// Every record so far, formatted and handed to the writer: the flush's number, which the store's commit waits
    /// for; the last flush's when there is nothing to hand. The save pass calls it before it hands its saves to the
    /// store.
    pub fn flush(&mut self) -> i64 {
        let Some(file) = &self.file else {
            self.records.clear();
            return 0;
        };
        if self.records.is_empty() {
            return file.handed();
        }
        let now = file.now();
        self.out.clear();
        let records = std::mem::take(&mut self.records);
        for r in &records {
            format(&mut self.out, self.world, r, now);
        }
        let lines = records.len() as i32;
        self.records = records;
        self.records.clear();
        let bytes = self.out.clone();
        if self.out.capacity() > 1 << 20 {
            self.out = Vec::with_capacity(8192);
        }
        file.hand(bytes, lines, now)
    }

    /// The number of the last flush handed.
    pub fn handed(&self) -> i64 {
        self.file.as_ref().map_or(0, |f| f.handed())
    }

    /// A clean stop: its line written and synced.
    pub fn close(&mut self) {
        self.end(true);
    }

    /// A stop that saved nobody: the file synced and closed with no line of a clean stop, as a death leaves it.
    pub fn halt(&mut self) {
        self.end(false);
    }

    fn end(&mut self, clean: bool) {
        if self.file.is_none() || self.closed {
            return;
        }
        if clean {
            self.text(b'Z', 0, self.instance.to_string());
        }
        self.flush();
        if let Some(file) = &self.file {
            file.end();
        }
        self.closed = true;
    }
}

const ENGINE: &str = "engine";

/// What a holding of `amount` of an item in a container adds to a character's sum, modulo 2^64. The sum is linear, so
/// between two saves it moves by the sum of the changes logged between them, whatever their order; the factor is odd,
/// so a difference that is one item's gives that item's amount back.
pub fn weight(container: u8, item: i32, noted: bool) -> i64 {
    let mut z = ((i64::from(container) << 40) | (i64::from(item) << 1) | i64::from(noted))
        .wrapping_add(0x9E37_79B9_7F4A_7C15_u64 as i64);
    z = (z ^ ((z as u64) >> 30) as i64).wrapping_mul(0xBF58_476D_1CE4_E5B9_u64 as i64);
    z = (z ^ ((z as u64) >> 27) as i64).wrapping_mul(0x94D0_49BB_1331_11EB_u64 as i64);
    (z ^ ((z as u64) >> 31) as i64) | 1
}

/// The sum of everything `p` holds: its inventory, what it wears in the equipment slots, its bank.
pub fn sum(p: &Player) -> i64 {
    let mut sum: i64 = 0;
    for i in p.inventory.iter() {
        sum = sum.wrapping_add(i64::from(i.amount()).wrapping_mul(weight(INVENTORY, i.id(), i.noted())));
    }
    for i in p.equipment.iter().flatten() {
        sum = sum.wrapping_add(i64::from(i.amount()).wrapping_mul(weight(EQUIPMENT, i.id(), i.noted())));
    }
    for i in p.bank.iter() {
        sum = sum.wrapping_add(i64::from(i.amount()).wrapping_mul(weight(BANK, i.id(), false)));
    }
    sum
}

fn format(out: &mut Vec<u8>, world: i32, r: &Record, now: i64) {
    out.push(r.kind);
    tab_long(out, now);
    tab_long(out, r.pass);
    tab_long(out, i64::from(world));
    if let Some((id, name)) = &r.who {
        tab_long(out, *id);
        tab_text(out, name);
        out.push(b'\t');
        // AuditLog.java:349,547: the container shares its flag byte with the noted bit.
        out.push(r.container & 0x7f);
        tab_long(out, i64::from(r.item));
        out.push(b'\t');
        out.push(if r.noted { b'1' } else { b'0' });
        tab_long(out, r.amount);
        tab_text(out, &cause_name(&r.text));
        tab_long(out, r.pair);
    } else {
        tab_text(out, &r.text);
    }
    out.push(b'\n');
}

/// A cause as the file names it: an event's or a script's name without its package, a packet's opcode
/// (AuditLog.java:561-577).
pub fn cause_name(cause: &str) -> Cow<'_, str> {
    let end = cause.find('$').unwrap_or(cause.len());
    // A script is named <class>.on<Trigger>, which stays whole; an engine event by its class with its package.
    match cause[..end].rfind('.') {
        Some(dot) if cause.starts_with("fastrsc.") => Cow::Borrowed(&cause[dot + 1..]),
        _ => Cow::Borrowed(cause),
    }
}

fn tab_long(out: &mut Vec<u8>, v: i64) {
    out.push(b'\t');
    out.extend_from_slice(v.to_string().as_bytes());
}

/// `s` after a tab; a line break in it is written as a space, and a character outside ASCII as `?`, each UTF-16 unit
/// of it one byte.
fn tab_text(out: &mut Vec<u8>, s: &str) {
    out.push(b'\t');
    for c in s.encode_utf16() {
        out.push(if c == u16::from(b'\n') || c == u16::from(b'\r') {
            b' '
        } else if c < 0x80 {
            c as u8
        } else {
            b'?'
        });
    }
}
