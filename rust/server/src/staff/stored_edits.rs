//! `fastrsc.server.staff.StoredEdits`: a staff edit made to the stored row of a character no world holds
//! (docs/staff-edits.md §3): what the world's own paths would leave, read from the realm's conf and definitions.
//! Each edit is whole or refused: an item moved is taken from one container and put in the other together, or
//! neither when the other has no room; a batch's edits all, or none. A world holding the character tries a batch
//! here first, on its player as a row (`playing`), before it makes any of it.
//! A deliberate deviation (design §2, D-staff-edits).

use super::staff_edit::{self, Box_, Json, StaffEdit};
use crate::fault::{Fault, Kind};
use crate::login::skill_table;
use crate::model::player::CacheValue;
use crate::model::player::player::{EQUIPMENT_SLOTS, INVENTORY_SIZE};
use crate::persist::character_row::{CharacterRow, JavaKey, Slot, cache_text};
use crate::persist::character_store::Flag;
use crate::player::wield_staff::{self, Held, Moves, Wearer, Wield};
use crate::player::{items, xp};
use crate::protocol::client_profile::UNBOUNDED;
use fastrsc_world::config::ServerConfig;
use fastrsc_world::defs::{Definitions, ItemDef};
use fastrsc_world::map::world_area;

/// The refusal of an item no container may be given, live or stored.
pub const UNKNOWN_ITEM: &str = wield_staff::UNKNOWN_ITEM;

/// The rules of a realm's edits.
#[derive(Clone, Copy)]
pub struct StoredEdits<'a> {
    pub defs: &'a Definitions,
    /// `World.maxBankSize` of the realm's worlds.
    pub bank_size: i32,
    /// `restrict_item_id`, -1 for none.
    pub restrict_item_id: i32,
    /// `player_level_limit`.
    pub level_limit: i32,
    /// No `want_experience_cap` (`Xp.uncapped`).
    pub uncapped_experience: bool,
    /// What a skill's experience set is held at, in quarter points: `experience_limit` read unsigned under
    /// `want_experience_cap`, else -1 for none.
    pub experience_cap: i64,
    /// `want_fatigue`.
    pub fatigue: bool,
    /// Whether quest stages are kept: not on a world with `want_openpk_points` (Player.java:2852-2854).
    pub quests: bool,
    /// The realm's skill names.
    pub skills: &'a [&'static str],
    /// The realm's rules of putting an item on, the ones its worlds' equip reads.
    pub wield: Wield<'a>,
    /// The highest item id a container may be given: the client's, for a player in play.
    pub max_item_id: i32,
    /// Whether the row is a player's in play, whose inventory may be dropped at its feet.
    pub playing: bool,
}

/// What an edit did: the row it leaves, what it read and left (JSON objects) and its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub next: CharacterRow,
    pub before: String,
    pub after: String,
    pub line: String,
}

/// `StoredEdits.Result`: what an edit did, or why it was refused.
pub type Tried = Result<Applied, String>;

/// How much of an id a character holds in a container: the inventory unworn (`inventory`), worn in the inventory
/// (`worn`), the bank (`bank`), the equipment tab (`equipment`).
pub type Counter<'a> = &'a dyn Fn(&str, i32) -> i64;

pub const MOVED_BOXES: [&str; 4] = ["inventory", "worn", "bank", "equipment"];

/// A batch's refusal: the refused edit's number, from 1, then why.
pub fn numbered(index: usize, why: &str) -> String {
    format!("edit {}: {why}", index + 1)
}

/// The three containers as lists of slots, each list in slot order.
struct Boxes {
    inventory: Vec<Slot>,
    bank: Vec<Slot>,
    equipment: Vec<Slot>,
}

impl Boxes {
    fn new(r: &CharacterRow) -> Boxes {
        let mut inventory = r.inventory.clone();
        inventory.sort_by_key(|s| s.slot);
        let mut bank = r.bank.clone();
        bank.sort_by_key(|s| s.slot);
        Boxes { inventory, bank, equipment: r.equipment.clone() }
    }

    fn of(&self, b: Box_) -> &Vec<Slot> {
        match b {
            Box_::Inventory => &self.inventory,
            Box_::Bank => &self.bank,
            Box_::Equipment => &self.equipment,
        }
    }

    fn of_mut(&mut self, b: Box_) -> &mut Vec<Slot> {
        match b {
            Box_::Inventory => &mut self.inventory,
            Box_::Bank => &mut self.bank,
            Box_::Equipment => &mut self.equipment,
        }
    }

    /// The slot `slot` of `b`: an inventory's or a bank's by its place, the equipment's by its slot; none for none.
    fn at(&self, b: Box_, slot: i32) -> Option<Slot> {
        if b == Box_::Equipment {
            return self.equipment.iter().find(|s| s.slot == slot).copied();
        }
        usize::try_from(slot).ok().and_then(|i| self.of(b).get(i)).copied()
    }

    fn row(&self, r: &CharacterRow) -> CharacterRow {
        let mut next = r.clone();
        next.inventory = renumbered(&self.inventory);
        next.equipment = self.equipment.clone();
        next.bank = renumbered(&self.bank);
        next
    }
}

fn renumbered(l: &[Slot]) -> Vec<Slot> {
    l.iter().enumerate().map(|(i, s)| Slot { slot: i as i32, ..*s }).collect()
}

/// `List.indexOf`: the first slot equal to `s`.
fn index_of(l: &[Slot], s: &Slot) -> Result<usize, Fault> {
    l.iter().position(|x| x == s).ok_or_else(|| index_out_of_bounds(-1, l.len()))
}

fn index_out_of_bounds(index: i64, len: usize) -> Fault {
    Fault::new(
        Kind::Runtime,
        "java.lang.IndexOutOfBoundsException",
        Some(format!("Index {index} out of bounds for length {len}")),
    )
}

/// The slot named, if it still holds what the page saw; else why not.
fn still_holds(b: &Boxes, box_: Box_, slot: i32, item: i32, noted: bool, expected: i32) -> Option<String> {
    match b.at(box_, slot) {
        Some(s) if s.id == item && s.noted == noted && s.amount == expected => None,
        _ => Some(format!("the {} slot no longer holds what the page showed", box_.key())),
    }
}

/// Takes `amount` from the slot: a part of a stack, else the whole slot.
fn take(b: &mut Boxes, box_: Box_, slot: i32, amount: i32) -> Result<(), Fault> {
    let s = b.at(box_, slot).ok_or_else(Fault::null_pointer)?;
    let l = b.of_mut(box_);
    let i = index_of(l, &s)?;
    if s.amount > amount {
        l[i] = Slot { amount: s.amount - amount, ..s };
    } else {
        l.remove(i);
    }
    Ok(())
}

/// `Bank.add`: onto the first stack of the id, notes never kept; a full stack filled and a second opened with the
/// rest.
fn bank_put(bank: &mut Vec<Slot>, id: i32, amount: i32) {
    for i in 0..bank.len() {
        let s = bank[i];
        if s.id == id && s.amount != i32::MAX {
            let sum = i64::from(s.amount) + i64::from(amount);
            bank[i] =
                Slot { slot: s.slot, id, amount: sum.min(i64::from(i32::MAX)) as i32, noted: false, wielded: false };
            if sum > i64::from(i32::MAX) {
                let slot = bank.len() as i32;
                bank.push(Slot { slot, id, amount: (sum - i64::from(i32::MAX)) as i32, noted: false, wielded: false });
            }
            return;
        }
    }
    let slot = bank.len() as i32;
    bank.push(Slot { slot, id, amount, noted: false, wielded: false });
}

/// How much of the item each container holds, as a JSON object.
pub fn counts(inventory: &[Slot], bank: &[Slot], equipment: &[Slot], id: i32) -> String {
    Json::new()
        .i("inventory", count(inventory, id))
        .i("bank", count(bank, id))
        .i("equipment", count(equipment, id))
        .done()
}

fn count(l: &[Slot], id: i32) -> i64 {
    l.iter().filter(|s| s.id == id).map(|s| i64::from(s.amount)).sum()
}

fn counts_of(b: &Boxes, id: i32) -> String {
    counts(&b.inventory, &b.bank, &b.equipment, id)
}

/// What an equip or an unequip read and left of every item it moves (`Wield.equipMoves`), as a JSON object: for
/// each, by the id it starts as, how much of it and of the ids it may end as each container holds, under the keys
/// "id container". Live and stored alike.
pub fn moved_counts(moves: &Moves, c: Counter<'_>) -> String {
    let mut j = Json::new();
    for (from, ids) in moves {
        for box_ in MOVED_BOXES {
            let n: i64 = ids.iter().map(|id| c(box_, *id)).sum();
            j = j.i(&format!("{from} {box_}"), n);
        }
    }
    j.done()
}

fn counter(b: &Boxes) -> impl Fn(&str, i32) -> i64 + '_ {
    move |box_, id| {
        let l = match box_ {
            "inventory" | "worn" => &b.inventory,
            "bank" => &b.bank,
            _ => &b.equipment,
        };
        l.iter()
            .filter(|s| s.id == id && (box_ != "inventory" || !s.wielded) && (box_ != "worn" || s.wielded))
            .map(|s| i64::from(s.amount))
            .sum()
    }
}

/// What the wield rules read of a stored character, its containers as `b` holds them.
struct RowWearer<'a> {
    r: &'a CharacterRow,
    b: &'a Boxes,
    male: bool,
    tab: bool,
}

impl Wearer for RowWearer<'_> {
    fn max_level(&self, skill: i32) -> Result<i32, Fault> {
        usize::try_from(skill).ok().and_then(|s| self.r.max_level.get(s)).copied().ok_or_else(|| {
            Fault::index_out_of_bounds(format!("Index {skill} out of bounds for length {}", self.r.max_level.len()))
        })
    }

    fn quest_stage(&self, quest: i32) -> i32 {
        self.r.quests.iter().find(|(q, _)| *q == quest).map_or(0, |(_, stage)| *stage)
    }

    fn male(&self) -> bool {
        self.male
    }

    fn iron_man(&self) -> i32 {
        self.r.iron_man.map_or(0, |i| i.mode)
    }

    /// `Items.hasEquipped`: the equipment tab on a realm with it, else the inventory's wielded items.
    fn wearing(&self, id: i32) -> bool {
        if self.tab {
            return self.b.equipment.iter().any(|s| s.id == id);
        }
        self.b.inventory.iter().any(|s| s.id == id && s.wielded)
    }
}

/// The quarter points an experience edit of `whole` sets, as `::setxp` holds what it is given (Admins.java:3270-3275,
/// Skills.java:132-134): uncapped, the count itself; under `want_experience_cap`, held at `cap` where one is set,
/// then upstream's int. None when it does not fit that int, which the command would wrap.
pub fn experience_set(uncapped: bool, cap: i64, whole: i64) -> Option<i64> {
    let mut quarters = whole.wrapping_mul(4);
    if uncapped {
        return Some(xp::set(true, quarters));
    }
    if quarters > xp::UNSIGNED_INT_MAX {
        return None;
    }
    if cap >= 0 && quarters >= cap {
        quarters = cap;
    }
    Some(xp::set(false, quarters))
}

/// The `cap` of [`experience_set`] on a realm of `sc`.
pub fn experience_cap(sc: &ServerConfig, uncapped: bool) -> i64 {
    if uncapped { -1 } else { i64::from(sc.game.experience_limit as u32) }
}

/// Why an experience edit is refused where [`experience_set`] gives none.
pub fn experience_refusal() -> String {
    format!("this realm holds at most {} experience a skill", grouped(xp::UNSIGNED_INT_MAX / 4))
}

/// `String.format(Locale.ROOT, "%,d", n)`.
fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A skill's levels and experience, as an edit of them reads and leaves them.
pub fn skill_json(current: i32, max: i32, xp: i64) -> String {
    Json::new().i("current", i64::from(current)).i("max", i64::from(max)).i("xp", xp).done()
}

/// The line an experience edit answers with.
pub fn experience_line(skill: &str, held: i64, current: i32, max: i32) -> String {
    format!("set {skill} experience to {} at {current}/{max}", grouped(xp::stored(held) / 4))
}

/// `SkillTable.levelForExperience(long, limit)`: a value of an int's range, or one an unsigned int holds read as
/// upstream reads that int, negative past 2^31; one past every step the curve has is the limit.
pub fn level_for_experience(exp: i64, limit: i32) -> i32 {
    if exp > xp::UNSIGNED_INT_MAX { limit } else { skill_table::level_for_experience(exp as i32, 1, limit) }
}

pub fn tile(x: i32, y: i32) -> String {
    Json::new().i("x", i64::from(x)).i("y", i64::from(y)).done()
}

pub fn stage(stage: Option<i32>) -> String {
    Json::new().raw("stage", &stage.map_or("null".to_string(), |s| s.to_string())).done()
}

/// Why a cache key is not the website's to change: `::setcache`'s and `::deletecache`'s refusals; none when it is.
pub fn cache_refusal(key: &str) -> Option<String> {
    if key == "invisible" {
        return Some("Can not change that cache value. Use ::invisible instead.".to_string());
    }
    if key == "invulnerable" {
        return Some("Can not change that cache value. Use ::invulnerable instead.".to_string());
    }
    if Flag::NAMES.contains(&key) {
        return Some("Can not change that cache value: it is the user's, set on the player page.".to_string());
    }
    None
}

/// A cache value as an edit of it reads and leaves it; none, or a null held, for no value.
pub fn cache_value(v: Option<&CacheValue>) -> String {
    let j = Json::new();
    let Some(v) = v.filter(|v| **v != CacheValue::Null) else {
        return j.raw("value", "null").done();
    };
    let r#type = match v {
        CacheValue::Int(_) => "int",
        CacheValue::Long(_) => "long",
        CacheValue::Bool(_) => "boolean",
        _ => "string",
    };
    j.s("type", Some(r#type)).s("value", Some(&cache_text(v))).done()
}

pub fn fatigue_json(fatigue: i32) -> String {
    Json::new().i("fatigue", i64::from(fatigue)).done()
}

impl<'a> StoredEdits<'a> {
    /// The rules of a stored character's edits: any item id, no drop.
    #[allow(clippy::too_many_arguments)]
    pub fn stored(
        defs: &'a Definitions,
        bank_size: i32,
        restrict_item_id: i32,
        level_limit: i32,
        uncapped_experience: bool,
        experience_cap: i64,
        fatigue: bool,
        quests: bool,
        skills: &'a [&'static str],
        wield: Wield<'a>,
    ) -> StoredEdits<'a> {
        StoredEdits {
            defs,
            bank_size,
            restrict_item_id,
            level_limit,
            uncapped_experience,
            experience_cap,
            fatigue,
            quests,
            skills,
            wield,
            max_item_id: UNBOUNDED,
            playing: false,
        }
    }

    /// `e` made to `r`.
    pub fn apply(&self, r: &CharacterRow, e: &StaffEdit) -> Result<Tried, Fault> {
        match e {
            StaffEdit::Remove { .. } => self.remove(r, e),
            StaffEdit::Spawn { .. } => self.spawn(r, e),
            StaffEdit::Move { .. } => self.move_(r, e),
            StaffEdit::Drop { .. } => {
                if self.playing {
                    self.drop(r, e)
                } else {
                    Ok(Err("an item is dropped only where the character plays".to_string()))
                }
            }
            StaffEdit::Stat { .. } => Ok(self.stat(r, e)),
            StaffEdit::Experience { .. } => Ok(self.experience(r, e)),
            StaffEdit::Location { .. } => Ok(self.location(r, e)),
            StaffEdit::Quest { .. } => Ok(self.quest(r, e)),
            StaffEdit::Cache { .. } => self.cache(r, e),
            StaffEdit::Fatigue { .. } => Ok(self.fatigue(r, e)),
            StaffEdit::Equip { .. } => self.equip(r, e),
            StaffEdit::Unequip { .. } => self.unequip(r, e),
            StaffEdit::Batch { edits } => self.batch(r, edits),
        }
    }

    /// The batch's edits made in order, each to the row the ones before it left: what each read and left as JSON
    /// arrays, in order, and their lines one a line; refused, with the edit's number ([`numbered`]), at the first
    /// refused.
    fn batch(&self, r: &CharacterRow, edits: &[StaffEdit]) -> Result<Tried, Fault> {
        let mut row = r.clone();
        let mut before = Vec::new();
        let mut after = Vec::new();
        let mut lines = Vec::new();
        for (i, e) in edits.iter().enumerate() {
            match self.apply(&row, e)? {
                Err(refused) => return Ok(Err(numbered(i, &refused))),
                Ok(one) => {
                    row = one.next;
                    before.push(one.before);
                    after.push(one.after);
                    lines.push(one.line);
                }
            }
        }
        Ok(Ok(Applied {
            next: row,
            before: staff_edit::array(&before),
            after: staff_edit::array(&after),
            line: lines.join("\n"),
        }))
    }

    // ---- items ----

    fn def(&self, id: i32) -> Option<&'a ItemDef> {
        self.defs.item(id)
    }

    /// Why the item is none a container of a stored character may be given ([`items::known`]); none when it is.
    fn unknown(&self, id: i32) -> Option<String> {
        (!items::known(self.def(id), id, self.restrict_item_id, self.max_item_id)).then(|| UNKNOWN_ITEM.to_string())
    }

    /// The item's name in a string concatenation: "null" for a definition with none.
    fn name(&self, id: i32) -> String {
        match self.def(id) {
            None => format!("item {id}"),
            Some(d) => items::name(d).to_string(),
        }
    }

    fn stacks(&self, id: i32, noted: bool) -> bool {
        noted || self.def(id).is_some_and(|d| d.is_stackable)
    }

    /// Why the inventory cannot take `amount` of the item, as `Inventory.add` would leave nothing at the player's
    /// feet; none when it can. One that does not stack takes a slot each.
    fn inventory_room(&self, inv: &[Slot], id: i32, amount: i32, noted: bool) -> Option<String> {
        if let Some(unknown) = self.unknown(id) {
            return Some(unknown);
        }
        let needed = if !self.stacks(id, noted) {
            amount
        } else {
            match inv.iter().find(|s| s.id == id && s.noted == noted && s.amount != i32::MAX) {
                Some(s) => i32::from(i64::from(s.amount) + i64::from(amount) > i64::from(i32::MAX)),
                None => 1,
            }
        };
        (INVENTORY_SIZE as i32 - (inv.len() as i32) < needed).then(|| "the inventory has no room for it".to_string())
    }

    /// `Inventory.add` of `amount`, which [`StoredEdits::inventory_room`] has found room for; one a slot where it
    /// does not stack.
    fn inventory_put(&self, inv: &mut Vec<Slot>, id: i32, amount: i32, noted: bool) {
        if !self.stacks(id, noted) {
            for _ in 0..amount {
                let slot = inv.len() as i32;
                inv.push(Slot { slot, id, amount: 1, noted, wielded: false });
            }
            return;
        }
        for i in 0..inv.len() {
            let s = inv[i];
            if s.id == id && s.noted == noted && s.amount != i32::MAX {
                let sum = i64::from(s.amount) + i64::from(amount);
                inv[i] =
                    Slot { slot: s.slot, id, amount: sum.min(i64::from(i32::MAX)) as i32, noted, wielded: s.wielded };
                if sum > i64::from(i32::MAX) {
                    let slot = inv.len() as i32;
                    inv.push(Slot { slot, id, amount: (sum - i64::from(i32::MAX)) as i32, noted, wielded: false });
                }
                return;
            }
        }
        let slot = inv.len() as i32;
        inv.push(Slot { slot, id, amount, noted, wielded: false });
    }

    /// Why the bank cannot take the item, as `Bank.add` refuses it (no stack of it and no free slot); none when it
    /// can.
    fn bank_room(&self, bank: &[Slot], id: i32) -> Option<String> {
        if let Some(unknown) = self.unknown(id) {
            return Some(unknown);
        }
        if bank.iter().any(|s| s.id == id && s.amount != i32::MAX) {
            return None;
        }
        (bank.len() as i32 >= self.bank_size).then(|| "the bank has no room for it".to_string())
    }

    fn remove(&self, r: &CharacterRow, e: &StaffEdit) -> Result<Tried, Fault> {
        let StaffEdit::Remove { from, slot, item, noted, expected, amount } = *e else { unreachable!() };
        let mut b = Boxes::new(r);
        if let Some(not) = still_holds(&b, from, slot, item, noted, expected) {
            return Ok(Err(not));
        }
        let before = counts_of(&b, item);
        take(&mut b, from, slot, amount)?;
        Ok(Ok(Applied {
            next: b.row(r),
            before,
            after: counts_of(&b, item),
            line: format!("removed {amount} {} from the {}", self.name(item), from.key()),
        }))
    }

    /// A playing row's drop: the amount out of the inventory slot, onto the ground the row does not hold.
    fn drop(&self, r: &CharacterRow, e: &StaffEdit) -> Result<Tried, Fault> {
        let StaffEdit::Drop { slot, item, noted, expected, amount } = *e else { unreachable!() };
        let mut b = Boxes::new(r);
        if let Some(not) = still_holds(&b, Box_::Inventory, slot, item, noted, expected) {
            return Ok(Err(not));
        }
        let before = counts_of(&b, item);
        take(&mut b, Box_::Inventory, slot, amount)?;
        Ok(Ok(Applied {
            next: b.row(r),
            before,
            after: counts_of(&b, item),
            line: format!("dropped {amount} {}", self.name(item)),
        }))
    }

    fn spawn(&self, r: &CharacterRow, e: &StaffEdit) -> Result<Tried, Fault> {
        let StaffEdit::Spawn { to, item, noted, amount } = *e else { unreachable!() };
        if noted && self.def(item).is_some_and(|d| !items::noteable(d)) {
            return Ok(Err(format!("{} has no note", self.name(item))));
        }
        let mut b = Boxes::new(r);
        let room = if to == Box_::Inventory {
            self.inventory_room(&b.inventory, item, amount, noted)
        } else {
            self.bank_room(&b.bank, item)
        };
        if let Some(room) = room {
            return Ok(Err(room));
        }
        let before = counts_of(&b, item);
        if to == Box_::Inventory {
            self.inventory_put(&mut b.inventory, item, amount, noted);
        } else {
            bank_put(&mut b.bank, item, amount);
        }
        Ok(Ok(Applied {
            next: b.row(r),
            before,
            after: counts_of(&b, item),
            line: format!("made {amount} {} in the {}", self.name(item), to.key()),
        }))
    }

    fn move_(&self, r: &CharacterRow, e: &StaffEdit) -> Result<Tried, Fault> {
        let StaffEdit::Move { from, slot, item, noted, expected, amount, to } = *e else { unreachable!() };
        let mut b = Boxes::new(r);
        if let Some(not) = still_holds(&b, from, slot, item, noted, expected) {
            return Ok(Err(not));
        }
        // A withdrawal from the bank is never noted; the bank keeps no notes.
        let before = counts_of(&b, item);
        // The source taken first: the slot it frees counts for the destination, as the world's take-then-add does.
        take(&mut b, from, slot, amount)?;
        let room = if to == Box_::Inventory {
            self.inventory_room(&b.inventory, item, amount, false)
        } else {
            self.bank_room(&b.bank, item)
        };
        if let Some(room) = room {
            return Ok(Err(room));
        }
        if to == Box_::Inventory {
            self.inventory_put(&mut b.inventory, item, amount, false);
        } else {
            bank_put(&mut b.bank, item, amount);
        }
        Ok(Ok(Applied {
            next: b.row(r),
            before,
            after: counts_of(&b, item),
            line: format!("moved {amount} {} from the {} to the {}", self.name(item), from.key(), to.key()),
        }))
    }

    /// What a world's equip of the inventory slot's item would leave (`Items.equip`, from the inventory), refused
    /// whole where the world's would refuse or let anything fall (`Wield.staffRefusal`). With the equipment tab: a
    /// form-fitting swap first, the swapped item put where an add puts it; what comes off taken from the tab in slot
    /// order; the last unnoted stack of the id taken out; what came off added to the inventory, a chain top as its
    /// body; the item into its slot, onto a stack of its id there. Without: each wielded inventory item it affects
    /// unwielded, then it wielded. A forced equip passes the quest requirements only,
    /// a deliberate deviation (design §2, D-staff-edits).
    fn equip(&self, r: &CharacterRow, e: &StaffEdit) -> Result<Tried, Fault> {
        let StaffEdit::Equip { slot, item, noted, expected, force } = *e else { unreachable!() };
        let mut b = Boxes::new(r);
        if let Some(not) = still_holds(&b, Box_::Inventory, slot, item, noted, expected) {
            return Ok(Err(not));
        }
        let index = slot as usize;
        let inv: Vec<Held> = b
            .inventory
            .iter()
            .map(|s| Held { id: s.id, amount: s.amount, noted: s.noted, wielded: s.wielded })
            .collect();
        let mut worn = [-1; EQUIPMENT_SLOTS];
        let mut worn_amount = [0; EQUIPMENT_SLOTS];
        for s in &b.equipment {
            if let Some(at) = usize::try_from(s.slot).ok().filter(|&at| at < EQUIPMENT_SLOTS) {
                worn[at] = s.id;
                worn_amount[at] = s.amount;
            }
        }
        let male = r.appearance.male;
        let wield = self.wield;
        let no = {
            let wearer = RowWearer { r, b: &b, male, tab: wield.tab() };
            wield.staff_refusal(&wearer, &inv, &worn, &worn_amount, index, force, &|id| self.unknown(id).is_none())?
        };
        if let Some(no) = no {
            return Ok(Err(no));
        }
        let on = wield.put_on(item, male);
        let moves = wield.equip_moves(male, &inv, &worn, index)?;
        let before = moved_counts(&moves, &counter(&b));
        if wield.tab() {
            if on != item {
                b.inventory.remove(index);
                self.inventory_put(&mut b.inventory, on, 1, false);
            }
            let mut off = Vec::new();
            for at in wield.conflicting(&worn, on)? {
                let s = b.at(Box_::Equipment, at as i32).ok_or_else(Fault::null_pointer)?;
                let i = index_of(&b.equipment, &s)?;
                b.equipment.remove(i);
                off.push(s);
            }
            let last = b
                .inventory
                .iter()
                .rposition(|s| s.id == on && !s.noted)
                .ok_or_else(|| index_out_of_bounds(-1, b.inventory.len()))?;
            let put = b.inventory.remove(last);
            for s in &off {
                self.inventory_put(&mut b.inventory, wield.chain_body_of(s.id), s.amount, false);
            }
            let d = self.def(on).ok_or_else(Fault::null_pointer)?;
            let at = d.worn_item_index;
            match b.at(Box_::Equipment, at) {
                None => b.equipment.push(Slot { slot: at, id: on, amount: put.amount, noted: false, wielded: true }),
                Some(there) if there.id == on && d.is_stackable => {
                    let i = index_of(&b.equipment, &there)?;
                    b.equipment[i] = Slot {
                        slot: at,
                        id: on,
                        amount: there.amount.wrapping_add(put.amount),
                        noted: false,
                        wielded: there.wielded,
                    };
                }
                Some(_) => {
                    return Err(Fault::illegal_state(
                        "the slot an equip puts on is still filled after what it takes off",
                    ));
                }
            }
        } else {
            for i in 0..b.inventory.len() {
                let s = b.inventory[i];
                if s.wielded && wield.affects(on, s.id)? {
                    b.inventory[i] = Slot { wielded: false, ..s };
                }
            }
            b.inventory[index].wielded = true;
        }
        let after = moved_counts(&moves, &counter(&b));
        Ok(Ok(Applied {
            next: b.row(r),
            before,
            after,
            line: format!("equipped {}{}", self.name(on), if force { ", forced" } else { "" }),
        }))
    }

    /// What a world's unequip of the worn item would leave (`Items.unequip`), refused whole where the world's would
    /// refuse (`Wield.staffUnequipRefusal`): the equipment tab's item, whole, out of its slot and added to the
    /// inventory, a chain top as its body; an inventory item unwielded in place.
    fn unequip(&self, r: &CharacterRow, e: &StaffEdit) -> Result<Tried, Fault> {
        let StaffEdit::Unequip { from, slot, item, noted, expected } = *e else { unreachable!() };
        let mut b = Boxes::new(r);
        if let Some(not) = still_holds(&b, from, slot, item, noted, expected) {
            return Ok(Err(not));
        }
        let from_tab = from == Box_::Equipment;
        let s = b.at(from, slot).ok_or_else(Fault::null_pointer)?;
        let wield = self.wield;
        let no = {
            let wearer = RowWearer { r, b: &b, male: r.appearance.male, tab: wield.tab() };
            wield.staff_unequip_refusal(
                &wearer,
                from_tab,
                Held { id: s.id, amount: s.amount, noted: s.noted, wielded: s.wielded },
                b.inventory.len(),
                &|id| self.unknown(id).is_none(),
                r.x,
                r.y,
            )?
        };
        if let Some(no) = no {
            return Ok(Err(no));
        }
        let off = wield.chain_body_of(item);
        let moves = wield.unequip_moves(item);
        let before = moved_counts(&moves, &counter(&b));
        if from_tab {
            let i = index_of(&b.equipment, &s)?;
            b.equipment.remove(i);
            self.inventory_put(&mut b.inventory, off, s.amount, s.noted);
        } else {
            b.inventory[slot as usize].wielded = false;
        }
        let after = moved_counts(&moves, &counter(&b));
        Ok(Ok(Applied { next: b.row(r), before, after, line: format!("unequipped {}", self.name(item)) }))
    }

    // ---- the rest ----

    /// The skill's index where the row and the realm both have it.
    fn skill(&self, r: &CharacterRow, skill: i32) -> Option<usize> {
        usize::try_from(skill).ok().filter(|&s| s < r.level.len() && s < self.skills.len())
    }

    fn stat(&self, r: &CharacterRow, e: &StaffEdit) -> Tried {
        let StaffEdit::Stat { skill, current, max } = *e else { unreachable!() };
        let Some(s) = self.skill(r, skill) else { return Err("no such skill on this realm".to_string()) };
        let max = max.max(1).min(self.level_limit);
        let mut next = r.clone();
        let before = skill_json(next.level[s], next.max_level[s], next.xp[s]);
        if max != next.max_level[s] {
            // Skills.setLevelTo (Skills.java:368-381), as ::setstat sets it.
            next.xp[s] = xp::from_int(self.uncapped_experience, skill_table::experience_for_level(max));
            next.max_level[s] = max;
            next.level[s] = max;
        }
        next.level[s] = current;
        let after = skill_json(next.level[s], next.max_level[s], next.xp[s]);
        let line = format!("set {} to {}/{}", self.skills[s], next.level[s], next.max_level[s]);
        Ok(Applied { next, before, after, line })
    }

    fn experience(&self, r: &CharacterRow, e: &StaffEdit) -> Tried {
        let StaffEdit::Experience { skill, xp: whole } = *e else { unreachable!() };
        let Some(s) = self.skill(r, skill) else { return Err("no such skill on this realm".to_string()) };
        let Some(set) = experience_set(self.uncapped_experience, self.experience_cap, whole) else {
            return Err(experience_refusal());
        };
        let mut next = r.clone();
        let before = skill_json(next.level[s], next.max_level[s], next.xp[s]);
        // Skills.setExperience (Skills.java:132-151): both levels move by what the maximum moves, the current
        // level's drain or boost kept.
        next.xp[s] = set;
        let moved = level_for_experience(set, self.level_limit).wrapping_sub(next.max_level[s]);
        next.level[s] = next.level[s].wrapping_add(moved);
        next.max_level[s] = next.max_level[s].wrapping_add(moved);
        let after = skill_json(next.level[s], next.max_level[s], next.xp[s]);
        let line = experience_line(self.skills[s], next.xp[s], next.level[s], next.max_level[s]);
        Ok(Applied { next, before, after, line })
    }

    fn location(&self, r: &CharacterRow, e: &StaffEdit) -> Tried {
        let StaffEdit::Location { x, y } = *e else { unreachable!() };
        if !world_area::within_world(x, y) {
            return Err("Invalid coordinates".to_string());
        }
        let mut next = r.clone();
        next.x = x;
        next.y = y;
        Ok(Applied {
            next,
            before: tile(r.x, r.y),
            after: tile(x, y),
            line: format!("moved to ({x}, {y}) from ({}, {})", r.x, r.y),
        })
    }

    fn quest(&self, r: &CharacterRow, e: &StaffEdit) -> Tried {
        let StaffEdit::Quest { quest, stage: to } = *e else { unreachable!() };
        if !self.quests {
            return Err("this realm keeps no quest stages".to_string());
        }
        let mut next = r.clone();
        // A `LinkedHashMap`'s put: a quest already there keeps its place.
        let was = match next.quests.iter_mut().find(|(q, _)| *q == quest) {
            Some(entry) => Some(std::mem::replace(&mut entry.1, to)),
            None => {
                next.quests.push((quest, to));
                None
            }
        };
        Ok(Applied {
            next,
            before: stage(was),
            after: stage(Some(to)),
            line: format!("set quest {quest} to stage {to}"),
        })
    }

    fn cache(&self, r: &CharacterRow, e: &StaffEdit) -> Result<Tried, Fault> {
        let StaffEdit::Cache { key, value, .. } = e else { unreachable!() };
        if let Some(no) = cache_refusal(key) {
            return Ok(Err(no));
        }
        let mut next = r.clone();
        let java_key = JavaKey(key.clone());
        let was = next.cache.get(&java_key).cloned();
        let typed = match value {
            None => {
                if was.as_ref().is_none_or(|v| *v == CacheValue::Null) {
                    return Ok(Err(format!("no cache key {key}")));
                }
                next.cache.remove(&java_key);
                None
            }
            Some(_) => {
                let typed = e.cache_typed()?;
                next.cache.insert(java_key, typed.clone());
                Some(typed)
            }
        };
        let line = match value {
            None => format!("removed cache key {key}"),
            Some(v) => format!("set cache key {key} to {v}"),
        };
        Ok(Ok(Applied { next, before: cache_value(was.as_ref()), after: cache_value(typed.as_ref()), line }))
    }

    fn fatigue(&self, r: &CharacterRow, e: &StaffEdit) -> Tried {
        let StaffEdit::Fatigue { percent } = *e else { unreachable!() };
        if !self.fatigue {
            return Err("this realm has no fatigue".to_string());
        }
        let now = percent * 1500;
        let mut next = r.clone();
        next.fatigue = now;
        Ok(Applied {
            next,
            before: fatigue_json(r.fatigue),
            after: fatigue_json(now),
            line: format!("set fatigue to {percent}%"),
        })
    }
}
