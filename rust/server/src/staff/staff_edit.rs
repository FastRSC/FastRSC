//! `fastrsc.server.staff.StaffEdit`: one edit a staff member makes of a character on the website
//! (docs/staff-edits.md), as data: what the page asked for, which the world holding the character applies to its
//! player, or the website to the stored row of one no world holds. An item edit names the slot and what the page saw
//! in it, and applies only while the slot still holds that, so a page a step behind changes nothing (U177's rule).

use super::staff_rules::{self, Capability, StaffRules};
use super::stored_edits;
use crate::fault::{Fault, Kind};
use crate::model::player::CacheValue;
use crate::player::json::{Object, Value};
use fastrsc_java::number;

/// A character's item container.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Box_ {
    Inventory,
    Bank,
    Equipment,
}

impl Box_ {
    pub const VALUES: [Box_; 3] = [Box_::Inventory, Box_::Bank, Box_::Equipment];

    pub fn key(self) -> &'static str {
        match self {
            Box_::Inventory => "inventory",
            Box_::Bank => "bank",
            Box_::Equipment => "equipment",
        }
    }

    pub fn of(key: &str) -> Result<Box_, Fault> {
        Box_::VALUES
            .into_iter()
            .find(|b| b.key() == key)
            .ok_or_else(|| Fault::illegal_argument(format!("no item container is named {key}")))
    }

    pub fn ordinal(self) -> i32 {
        self as i32
    }
}

/// The cache value types as the store keeps them, by their names on the page.
pub const CACHE_TYPES: [&str; 4] = ["int", "string", "boolean", "long"];
/// The longest string a cache value set here is, in characters: well within what the bus carries (`writeUTF`).
pub const CACHE_STRING_MAX: usize = 1_000;
/// The most edits a batch holds (`Batch.MAX`).
pub const BATCH_MAX: usize = 100;
/// The most whole experience there is room for in quarter points (`Experience.MAX`).
pub const EXPERIENCE_MAX: i64 = i64::MAX / 4;

/// An edit; each is made by its constructor here, which refuses what the Java record's does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StaffEdit {
    /// Edits made together, in order, each on what the ones before it left: all of them, or none where one is
    /// refused. Each is allowed by its own capability.
    Batch { edits: Vec<StaffEdit> },
    /// `amount` of the item in the slot taken away; the slot holds `expected` of it.
    Remove { from: Box_, slot: i32, item: i32, noted: bool, expected: i32, amount: i32 },
    /// `amount` of the item made in the inventory or the bank.
    Spawn { to: Box_, item: i32, noted: bool, amount: i32 },
    /// `amount` of the item in the slot moved between the inventory and the bank; a worn item leaves its equipment
    /// slot only by an `Unequip`.
    Move { from: Box_, slot: i32, item: i32, noted: bool, expected: i32, amount: i32, to: Box_ },
    /// `amount` of the item in the inventory slot dropped at the player's tile, the player's.
    Drop { slot: i32, item: i32, noted: bool, expected: i32, amount: i32 },
    /// The inventory slot's item put on, through the game's own wield; `force` passes its quest requirements, never
    /// its level requirements, which the login's check would take it off for, nor any slot or room rule.
    Equip { slot: i32, item: i32, noted: bool, expected: i32, force: bool },
    /// The worn item taken off through the game's own unwield, whole: the equipment tab's slot's into the
    /// inventory, or an inventory slot's wielded item unwielded in place.
    Unequip { from: Box_, slot: i32, item: i32, noted: bool, expected: i32 },
    /// A skill's current and maximum levels; a maximum that changes puts the experience at its level's start.
    Stat { skill: i32, current: i32, max: i32 },
    /// A skill's experience, `xp` whole points (a quarter of what the world holds): the levels move with it as
    /// `::setxp` moves them, the current level keeping its distance from the maximum.
    Experience { skill: i32, xp: i64 },
    /// The character's tile; its floor is in `y`, 944 a floor.
    Location { x: i32, y: i32 },
    /// A quest's stage, -1 complete.
    Quest { quest: i32, stage: i32 },
    /// A cache key set to `value` of `type`, or removed where `value` is none.
    Cache { key: String, r#type: Option<String>, value: Option<String> },
    /// The fatigue, as `::fatigue` takes it: a percentage.
    Fatigue { percent: i32 },
}

fn slotted(slot: i32, item: i32, expected: i32, amount: i32) -> Result<(), Fault> {
    if slot < 0 || item < 0 || amount < 1 || amount > expected {
        return Err(Fault::illegal_argument("an item edit names a slot, the item in it and 1 to its amount"));
    }
    Ok(())
}

fn number_format(text: &str) -> Fault {
    Fault::new(Kind::Runtime, "java.lang.NumberFormatException", Some(number::parse_message(text, 10)))
}

/// `Cache.typed(type, value)`: the value as the cache holds it. A number `Integer.parseInt` or `Long.parseLong`
/// refuses is a `NumberFormatException`, an `IllegalArgumentException` to its callers.
fn typed(r#type: &str, value: &str) -> Result<CacheValue, Fault> {
    Ok(match r#type {
        "int" => CacheValue::Int(number::parse_int(value, 10).map_err(|_| number_format(value))?),
        "long" => CacheValue::Long(number::parse_long(value, 10).map_err(|_| number_format(value))?),
        "boolean" => match value {
            "true" => CacheValue::Bool(true),
            "false" => CacheValue::Bool(false),
            _ => return Err(Fault::illegal_argument("a boolean is true or false")),
        },
        _ => CacheValue::Str(value.to_string()),
    })
}

/// Whether `e` is what a caller catching `IllegalArgumentException` catches: it, or a `NumberFormatException`.
pub fn is_illegal_argument(e: &Fault) -> bool {
    e.exception == "java.lang.IllegalArgumentException" || e.exception == "java.lang.NumberFormatException"
}

impl StaffEdit {
    pub fn batch(edits: Vec<StaffEdit>) -> Result<StaffEdit, Fault> {
        if edits.is_empty() || edits.len() > BATCH_MAX || edits.iter().any(|e| matches!(e, StaffEdit::Batch { .. })) {
            return Err(Fault::illegal_argument(format!("a batch is 1 to {BATCH_MAX} edits, none of them a batch")));
        }
        Ok(StaffEdit::Batch { edits })
    }

    pub fn remove(
        from: Box_,
        slot: i32,
        item: i32,
        noted: bool,
        expected: i32,
        amount: i32,
    ) -> Result<StaffEdit, Fault> {
        slotted(slot, item, expected, amount)?;
        Ok(StaffEdit::Remove { from, slot, item, noted, expected, amount })
    }

    pub fn spawn(to: Box_, item: i32, noted: bool, amount: i32) -> Result<StaffEdit, Fault> {
        if to == Box_::Equipment || item < 0 || amount < 1 {
            return Err(Fault::illegal_argument("an item is made in the inventory or the bank, one or more of it"));
        }
        if noted && to == Box_::Bank {
            return Err(Fault::illegal_argument("the bank keeps no notes"));
        }
        Ok(StaffEdit::Spawn { to, item, noted, amount })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn move_(
        from: Box_,
        slot: i32,
        item: i32,
        noted: bool,
        expected: i32,
        amount: i32,
        to: Box_,
    ) -> Result<StaffEdit, Fault> {
        slotted(slot, item, expected, amount)?;
        if from == to || from == Box_::Equipment || to == Box_::Equipment {
            return Err(Fault::illegal_argument("an item moves between the inventory and the bank"));
        }
        Ok(StaffEdit::Move { from, slot, item, noted, expected, amount, to })
    }

    pub fn drop(slot: i32, item: i32, noted: bool, expected: i32, amount: i32) -> Result<StaffEdit, Fault> {
        slotted(slot, item, expected, amount)?;
        Ok(StaffEdit::Drop { slot, item, noted, expected, amount })
    }

    pub fn equip(slot: i32, item: i32, noted: bool, expected: i32, force: bool) -> Result<StaffEdit, Fault> {
        slotted(slot, item, expected, expected)?;
        Ok(StaffEdit::Equip { slot, item, noted, expected, force })
    }

    pub fn unequip(from: Box_, slot: i32, item: i32, noted: bool, expected: i32) -> Result<StaffEdit, Fault> {
        slotted(slot, item, expected, expected)?;
        if from == Box_::Bank {
            return Err(Fault::illegal_argument("an item is taken off from the equipment tab or the inventory"));
        }
        Ok(StaffEdit::Unequip { from, slot, item, noted, expected })
    }

    pub fn stat(skill: i32, current: i32, max: i32) -> Result<StaffEdit, Fault> {
        if skill < 0 || !(1..=255).contains(&current) || max < 1 {
            return Err(Fault::illegal_argument("a skill's current level is 1 to 255, its maximum 1 or more"));
        }
        Ok(StaffEdit::Stat { skill, current, max })
    }

    pub fn experience(skill: i32, xp: i64) -> Result<StaffEdit, Fault> {
        if skill < 0 || !(0..=EXPERIENCE_MAX).contains(&xp) {
            return Err(Fault::illegal_argument(format!("a skill's experience is 0 to {EXPERIENCE_MAX}")));
        }
        Ok(StaffEdit::Experience { skill, xp })
    }

    pub fn location(x: i32, y: i32) -> StaffEdit {
        StaffEdit::Location { x, y }
    }

    pub fn quest(quest: i32, stage: i32) -> Result<StaffEdit, Fault> {
        if quest < 0 {
            return Err(Fault::illegal_argument("no quest has a negative id"));
        }
        Ok(StaffEdit::Quest { quest, stage })
    }

    /// `key` none is Java's null key, refused as a blank one is.
    pub fn cache(key: Option<String>, r#type: Option<String>, value: Option<String>) -> Result<StaffEdit, Fault> {
        // `String.isBlank`: empty or white space only (`Character.isWhitespace`); `length` in UTF-16 units.
        let key = match key {
            Some(k) if !fastrsc_java::string::is_blank(&k) && k.encode_utf16().count() <= 64 => k,
            _ => return Err(Fault::illegal_argument("a cache key is a name of 1 to 64 characters")),
        };
        if let Some(v) = &value {
            // `List.of(...).contains(null)` throws.
            let t = r#type.as_deref().ok_or_else(Fault::null_pointer)?;
            if !CACHE_TYPES.contains(&t) {
                return Err(Fault::illegal_argument("a cache value is an int, a string, a boolean or a long"));
            }
            if v.encode_utf16().count() > CACHE_STRING_MAX {
                return Err(Fault::illegal_argument(format!("a cache value is at most {CACHE_STRING_MAX} characters")));
            }
            typed(t, v)?;
        }
        Ok(StaffEdit::Cache { key, r#type, value })
    }

    pub fn fatigue(percent: i32) -> Result<StaffEdit, Fault> {
        if !(0..=100).contains(&percent) {
            return Err(Fault::illegal_argument("fatigue is 0 to 100 per cent"));
        }
        Ok(StaffEdit::Fatigue { percent })
    }

    /// The capability that allows it. A batch has none of its own, [`not_allowed`] checks each edit's: an
    /// `UnsupportedOperationException`.
    pub fn capability(&self) -> Result<Capability, Fault> {
        Ok(match self {
            StaffEdit::Batch { .. } => {
                return Err(Fault::not_built("a batch's edits each need their own capability"));
            }
            StaffEdit::Remove { .. }
            | StaffEdit::Move { .. }
            | StaffEdit::Drop { .. }
            | StaffEdit::Equip { .. }
            | StaffEdit::Unequip { .. } => Capability::EditItems,
            StaffEdit::Spawn { .. } => Capability::SpawnItems,
            StaffEdit::Stat { .. } | StaffEdit::Experience { .. } => Capability::EditStats,
            StaffEdit::Location { .. } => Capability::EditLocation,
            StaffEdit::Quest { .. } => Capability::EditQuests,
            StaffEdit::Cache { .. } => Capability::EditCache,
            StaffEdit::Fatigue { .. } => Capability::EditFatigue,
        })
    }

    /// Whether the edit is of items; a batch where any of its edits is.
    pub fn items(&self) -> bool {
        match self {
            StaffEdit::Batch { edits } => edits.iter().any(StaffEdit::items),
            StaffEdit::Remove { .. }
            | StaffEdit::Spawn { .. }
            | StaffEdit::Move { .. }
            | StaffEdit::Drop { .. }
            | StaffEdit::Equip { .. }
            | StaffEdit::Unequip { .. } => true,
            _ => false,
        }
    }

    /// `Cache.typed()`: the value as the cache holds it; a null pointer for a removal, which no caller asks.
    pub fn cache_typed(&self) -> Result<CacheValue, Fault> {
        match self {
            StaffEdit::Cache { r#type: Some(t), value: Some(v), .. } => typed(t, v),
            _ => Err(Fault::null_pointer()),
        }
    }

    /// The edit as its JSON object, the `staff_edits.op` column's.
    pub fn json(&self) -> String {
        let o = Json::new();
        match self {
            StaffEdit::Remove { from, slot, item, noted, expected, amount } => o
                .s("kind", Some("remove"))
                .s("from", Some(from.key()))
                .i("slot", i64::from(*slot))
                .i("item", i64::from(*item))
                .b("noted", *noted)
                .i("expected", i64::from(*expected))
                .i("amount", i64::from(*amount)),
            StaffEdit::Spawn { to, item, noted, amount } => o
                .s("kind", Some("spawn"))
                .s("to", Some(to.key()))
                .i("item", i64::from(*item))
                .b("noted", *noted)
                .i("amount", i64::from(*amount)),
            StaffEdit::Move { from, slot, item, noted, expected, amount, to } => o
                .s("kind", Some("move"))
                .s("from", Some(from.key()))
                .i("slot", i64::from(*slot))
                .i("item", i64::from(*item))
                .b("noted", *noted)
                .i("expected", i64::from(*expected))
                .i("amount", i64::from(*amount))
                .s("to", Some(to.key())),
            StaffEdit::Drop { slot, item, noted, expected, amount } => o
                .s("kind", Some("drop"))
                .i("slot", i64::from(*slot))
                .i("item", i64::from(*item))
                .b("noted", *noted)
                .i("expected", i64::from(*expected))
                .i("amount", i64::from(*amount)),
            StaffEdit::Stat { skill, current, max } => o
                .s("kind", Some("stat"))
                .i("skill", i64::from(*skill))
                .i("current", i64::from(*current))
                .i("max", i64::from(*max)),
            StaffEdit::Experience { skill, xp } => o.s("kind", Some("xp")).i("skill", i64::from(*skill)).i("xp", *xp),
            StaffEdit::Location { x, y } => o.s("kind", Some("location")).i("x", i64::from(*x)).i("y", i64::from(*y)),
            StaffEdit::Quest { quest, stage } => {
                o.s("kind", Some("quest")).i("quest", i64::from(*quest)).i("stage", i64::from(*stage))
            }
            StaffEdit::Cache { key, r#type, value } => {
                o.s("kind", Some("cache")).s("key", Some(key)).s("type", r#type.as_deref()).s("value", value.as_deref())
            }
            StaffEdit::Fatigue { percent } => o.s("kind", Some("fatigue")).i("percent", i64::from(*percent)),
            StaffEdit::Equip { slot, item, noted, expected, force } => o
                .s("kind", Some("equip"))
                .i("slot", i64::from(*slot))
                .i("item", i64::from(*item))
                .b("noted", *noted)
                .i("expected", i64::from(*expected))
                .b("force", *force),
            StaffEdit::Unequip { from, slot, item, noted, expected } => o
                .s("kind", Some("unequip"))
                .s("from", Some(from.key()))
                .i("slot", i64::from(*slot))
                .i("item", i64::from(*item))
                .b("noted", *noted)
                .i("expected", i64::from(*expected)),
            StaffEdit::Batch { edits } => {
                let each: Vec<String> = edits.iter().map(StaffEdit::json).collect();
                o.s("kind", Some("batch")).raw("edits", &array(&each))
            }
        }
        .done()
    }

    /// The edit a JSON object read into a map names ([`StaffEdit::json`]); an `IllegalArgumentException` for
    /// anything else.
    pub fn of(o: &Object) -> Result<StaffEdit, Fault> {
        let kind = text(o, "kind")?;
        match kind.as_deref().unwrap_or("") {
            "remove" => StaffEdit::remove(
                box_(o, "from")?,
                num(o, "slot")?,
                num(o, "item")?,
                flag(o, "noted")?,
                num(o, "expected")?,
                num(o, "amount")?,
            ),
            "spawn" => StaffEdit::spawn(box_(o, "to")?, num(o, "item")?, flag(o, "noted")?, num(o, "amount")?),
            "move" => StaffEdit::move_(
                box_(o, "from")?,
                num(o, "slot")?,
                num(o, "item")?,
                flag(o, "noted")?,
                num(o, "expected")?,
                num(o, "amount")?,
                box_(o, "to")?,
            ),
            "drop" => StaffEdit::drop(
                num(o, "slot")?,
                num(o, "item")?,
                flag(o, "noted")?,
                num(o, "expected")?,
                num(o, "amount")?,
            ),
            "stat" => StaffEdit::stat(num(o, "skill")?, num(o, "current")?, num(o, "max")?),
            "xp" => StaffEdit::experience(num(o, "skill")?, whole(o, "xp")?),
            "location" => Ok(StaffEdit::location(num(o, "x")?, num(o, "y")?)),
            "quest" => StaffEdit::quest(num(o, "quest")?, num(o, "stage")?),
            "cache" => StaffEdit::cache(text(o, "key")?, text(o, "type")?, text(o, "value")?),
            "fatigue" => StaffEdit::fatigue(num(o, "percent")?),
            "equip" => StaffEdit::equip(
                num(o, "slot")?,
                num(o, "item")?,
                flag(o, "noted")?,
                num(o, "expected")?,
                flag(o, "force")?,
            ),
            "unequip" => StaffEdit::unequip(
                box_(o, "from")?,
                num(o, "slot")?,
                num(o, "item")?,
                flag(o, "noted")?,
                num(o, "expected")?,
            ),
            "batch" => {
                let Some(Value::Array(l)) = o.get(&"edits".to_string()) else {
                    return Err(Fault::illegal_argument("a batch's edits are a list"));
                };
                let mut edits = Vec::new();
                for one in l {
                    let Value::Object(m) = one else {
                        return Err(Fault::illegal_argument("a batch's edit is an object"));
                    };
                    edits.push(StaffEdit::of(m)?);
                }
                StaffEdit::batch(edits)
            }
            // A null kind is named as string concatenation names it.
            _ => Err(Fault::illegal_argument(format!(
                "no staff edit is of the kind {}",
                kind.as_deref().unwrap_or("null")
            ))),
        }
    }

    /// The edit on the bus (`DataOutput`).
    pub fn write(&self, out: &mut Vec<u8>) -> Result<(), Fault> {
        match self {
            StaffEdit::Remove { from, slot, item, noted, expected, amount } => {
                out.push(1);
                write_slotted(out, *from, *slot, *item, *noted, *expected, *amount);
            }
            StaffEdit::Spawn { to, item, noted, amount } => {
                out.push(2);
                out.push(to.ordinal() as u8);
                write_int(out, *item);
                out.push(u8::from(*noted));
                write_int(out, *amount);
            }
            StaffEdit::Move { from, slot, item, noted, expected, amount, to } => {
                out.push(3);
                write_slotted(out, *from, *slot, *item, *noted, *expected, *amount);
                out.push(to.ordinal() as u8);
            }
            StaffEdit::Drop { slot, item, noted, expected, amount } => {
                out.push(4);
                write_slotted(out, Box_::Inventory, *slot, *item, *noted, *expected, *amount);
            }
            StaffEdit::Stat { skill, current, max } => {
                out.push(5);
                write_int(out, *skill);
                write_int(out, *current);
                write_int(out, *max);
            }
            StaffEdit::Location { x, y } => {
                out.push(6);
                write_int(out, *x);
                write_int(out, *y);
            }
            StaffEdit::Quest { quest, stage } => {
                out.push(7);
                write_int(out, *quest);
                write_int(out, *stage);
            }
            StaffEdit::Cache { key, r#type, value } => {
                out.push(8);
                write_utf(out, key)?;
                out.push(u8::from(value.is_some()));
                if let Some(v) = value {
                    write_utf(out, r#type.as_deref().ok_or_else(Fault::null_pointer)?)?;
                    write_utf(out, v)?;
                }
            }
            StaffEdit::Fatigue { percent } => {
                out.push(9);
                write_int(out, *percent);
            }
            StaffEdit::Equip { slot, item, noted, expected, force } => {
                out.push(10);
                write_slotted(out, Box_::Inventory, *slot, *item, *noted, *expected, *expected);
                out.push(u8::from(*force));
            }
            StaffEdit::Unequip { from, slot, item, noted, expected } => {
                out.push(11);
                write_slotted(out, *from, *slot, *item, *noted, *expected, *expected);
            }
            StaffEdit::Experience { skill, xp } => {
                out.push(12);
                write_int(out, *skill);
                out.extend_from_slice(&xp.to_be_bytes());
            }
            StaffEdit::Batch { edits } => {
                out.push(13);
                write_int(out, edits.len() as i32);
                for one in edits {
                    one.write(out)?;
                }
            }
        }
        Ok(())
    }

    /// An edit [`StaffEdit::write`] wrote; an `IllegalArgumentException` for anything else, an `EOFException` where
    /// the bytes run out.
    pub fn read(input: &mut In<'_>) -> Result<StaffEdit, Fault> {
        let kind = input.byte()?;
        match kind {
            1 => StaffEdit::remove(
                read_box(input)?,
                input.int()?,
                input.int()?,
                input.boolean()?,
                input.int()?,
                input.int()?,
            ),
            2 => StaffEdit::spawn(read_box(input)?, input.int()?, input.boolean()?, input.int()?),
            3 => {
                let (from, slot, item, noted, expected, amount) =
                    (read_box(input)?, input.int()?, input.int()?, input.boolean()?, input.int()?, input.int()?);
                StaffEdit::move_(from, slot, item, noted, expected, amount, read_box(input)?)
            }
            4 => {
                read_box(input)?;
                StaffEdit::drop(input.int()?, input.int()?, input.boolean()?, input.int()?, input.int()?)
            }
            5 => StaffEdit::stat(input.int()?, input.int()?, input.int()?),
            6 => Ok(StaffEdit::location(input.int()?, input.int()?)),
            7 => StaffEdit::quest(input.int()?, input.int()?),
            8 => {
                let key = input.utf()?;
                if input.boolean()? {
                    let r#type = input.utf()?;
                    let value = input.utf()?;
                    StaffEdit::cache(Some(key), Some(r#type), Some(value))
                } else {
                    StaffEdit::cache(Some(key), None, None)
                }
            }
            9 => StaffEdit::fatigue(input.int()?),
            10 => {
                read_box(input)?;
                let (slot, item, noted, expected) = (input.int()?, input.int()?, input.boolean()?, input.int()?);
                input.int()?;
                StaffEdit::equip(slot, item, noted, expected, input.boolean()?)
            }
            11 => {
                let from = read_box(input)?;
                let (slot, item, noted, expected) = (input.int()?, input.int()?, input.boolean()?, input.int()?);
                input.int()?;
                StaffEdit::unequip(from, slot, item, noted, expected)
            }
            12 => StaffEdit::experience(input.int()?, input.long()?),
            13 => {
                let n = input.int()?;
                if n < 1 || n as usize > BATCH_MAX {
                    return Err(Fault::illegal_argument("not a staff edit batch"));
                }
                let mut edits = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    edits.push(StaffEdit::read(input)?);
                }
                StaffEdit::batch(edits)
            }
            _ => Err(Fault::illegal_argument("not a staff edit")),
        }
    }
}

/// Why a staff member of `group` may not make `e` under `rules`; none when they may. The website checks it on the
/// issuer's stored rank (a player's while banned) and their session's group, the stricter; the world on the group
/// the edit was posted with.
pub fn not_allowed(rules: &StaffRules, issuer: &str, group: i32, e: &StaffEdit) -> Result<Option<String>, Fault> {
    if let StaffEdit::Batch { edits } = e {
        for (i, one) in edits.iter().enumerate() {
            if let Some(no) = not_allowed(rules, issuer, group, one)? {
                return Ok(Some(stored_edits::numbered(i, &no)));
            }
        }
        return Ok(None);
    }
    let capability = e.capability()?;
    if !rules.allows(group, capability) {
        return Ok(Some(format!("{issuer}'s group ({group}) may not {}", capability.key())));
    }
    if matches!(e, StaffEdit::Equip { force: true, .. }) && !rules.allows(group, Capability::ForceEquip) {
        return Ok(Some(format!("{issuer}'s group ({group}) may not {}", Capability::ForceEquip.key())));
    }
    Ok(None)
}

/// Why a staff member of `group` may not edit a character of `target`'s group: the staff commands' rank test, one of
/// the issuer's rank or higher out of reach but for the issuer's own (`own`); none when they may.
pub fn outranked(group: i32, own: bool, target: i32) -> Option<&'static str> {
    (!own && target != staff_rules::USER && group >= target)
        .then_some("You can not modify a staff member of equal or greater rank.")
}

/// JSON values as one array.
pub fn array(values: &[String]) -> String {
    format!("[{}]", values.join(","))
}

/// `Map.get`: none for no key and for a JSON null alike.
fn value<'a>(o: &'a Object, k: &str) -> Option<&'a Value> {
    o.get(&k.to_string()).filter(|v| !matches!(v, Value::Null))
}

fn text(o: &Object, k: &str) -> Result<Option<String>, Fault> {
    match value(o, k) {
        None => Ok(None),
        Some(Value::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(Fault::illegal_argument(format!("{k} is a string"))),
    }
}

/// `Math.rint(d) == d`: whole, or infinite; never a NaN.
fn rint_equal(d: f64) -> bool {
    !d.is_nan() && (d.is_infinite() || d == d.trunc())
}

fn num(o: &Object, k: &str) -> Result<i32, Fault> {
    let refused = || Fault::illegal_argument(format!("{k} is a whole number"));
    match value(o, k) {
        Some(Value::Int(i)) => Ok(*i),
        Some(Value::Long(l)) => i32::try_from(*l).map_err(|_| refused()),
        // `longValue` and `intValue` hold a double at their ends, so one out of an int's range differs.
        Some(Value::Double(d)) if rint_equal(*d) && (*d as i64) == i64::from(*d as i32) => Ok(*d as i32),
        _ => Err(refused()),
    }
}

fn whole(o: &Object, k: &str) -> Result<i64, Fault> {
    match value(o, k) {
        Some(Value::Int(i)) => Ok(i64::from(*i)),
        Some(Value::Long(l)) => Ok(*l),
        Some(Value::Double(d)) if rint_equal(*d) && d.abs() < 9_223_372_036_854_775_808.0 => Ok(*d as i64),
        _ => Err(Fault::illegal_argument(format!("{k} is a whole number"))),
    }
}

fn flag(o: &Object, k: &str) -> Result<bool, Fault> {
    match value(o, k) {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(Fault::illegal_argument(format!("{k} is true or false"))),
    }
}

fn box_(o: &Object, k: &str) -> Result<Box_, Fault> {
    match text(o, k)? {
        None => Err(Fault::illegal_argument(format!("{k} names an item container"))),
        Some(v) => Box_::of(&v),
    }
}

fn write_int(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_be_bytes());
}

#[allow(clippy::too_many_arguments)]
fn write_slotted(out: &mut Vec<u8>, b: Box_, slot: i32, item: i32, noted: bool, expected: i32, amount: i32) {
    out.push(b.ordinal() as u8);
    write_int(out, slot);
    write_int(out, item);
    out.push(u8::from(noted));
    write_int(out, expected);
    write_int(out, amount);
}

/// `DataOutputStream.writeUTF`: the length in bytes as an unsigned short, then modified UTF-8, each UTF-16 unit on
/// its own (a NUL two bytes, a surrogate three); a `UTFDataFormatException` past 65535 bytes.
pub fn write_utf(out: &mut Vec<u8>, s: &str) -> Result<(), Fault> {
    let mut bytes = Vec::with_capacity(s.len());
    for c in s.encode_utf16() {
        match c {
            0x0001..=0x007F => bytes.push(c as u8),
            0x0000 | 0x0080..=0x07FF => {
                bytes.push(0xC0 | (c >> 6) as u8);
                bytes.push(0x80 | (c & 0x3F) as u8);
            }
            _ => {
                bytes.push(0xE0 | (c >> 12) as u8);
                bytes.push(0x80 | ((c >> 6) & 0x3F) as u8);
                bytes.push(0x80 | (c & 0x3F) as u8);
            }
        }
    }
    if bytes.len() > 65535 {
        return Err(Fault::new(
            Kind::Runtime,
            "java.io.UTFDataFormatException",
            Some(format!("encoded string too long: {} bytes", bytes.len())),
        ));
    }
    out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    out.extend_from_slice(&bytes);
    Ok(())
}

fn read_box(input: &mut In<'_>) -> Result<Box_, Fault> {
    let b = input.byte()?;
    usize::try_from(b)
        .ok()
        .and_then(|b| Box_::VALUES.get(b).copied())
        .ok_or_else(|| Fault::illegal_argument("not an item container"))
}

/// A `DataInput` over bytes.
pub struct In<'a> {
    bytes: &'a [u8],
    at: usize,
}

fn eof() -> Fault {
    Fault::new(Kind::Runtime, "java.io.EOFException", None)
}

fn malformed(message: String) -> Fault {
    Fault::new(Kind::Runtime, "java.io.UTFDataFormatException", Some(message))
}

impl<'a> In<'a> {
    pub fn new(bytes: &'a [u8]) -> In<'a> {
        In { bytes, at: 0 }
    }

    /// The bytes not yet read.
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.at
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], Fault> {
        if self.remaining() < n {
            return Err(eof());
        }
        let taken = &self.bytes[self.at..self.at + n];
        self.at += n;
        Ok(taken)
    }

    pub fn byte(&mut self) -> Result<i8, Fault> {
        Ok(self.take(1)?[0] as i8)
    }

    pub fn boolean(&mut self) -> Result<bool, Fault> {
        Ok(self.take(1)?[0] != 0)
    }

    pub fn short(&mut self) -> Result<i16, Fault> {
        Ok(i16::from_be_bytes(self.take(2)?.try_into().expect("two bytes")))
    }

    /// `readFully`: `n` bytes.
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], Fault> {
        self.take(n)
    }

    pub fn int(&mut self) -> Result<i32, Fault> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().expect("four bytes")))
    }

    pub fn long(&mut self) -> Result<i64, Fault> {
        Ok(i64::from_be_bytes(self.take(8)?.try_into().expect("eight bytes")))
    }

    /// `DataInputStream.readUTF`: modified UTF-8, a `UTFDataFormatException` for bytes that are not.
    pub fn utf(&mut self) -> Result<String, Fault> {
        let len = u16::from_be_bytes(self.take(2)?.try_into().expect("two bytes")) as usize;
        let b = self.take(len)?;
        let mut units: Vec<u16> = Vec::with_capacity(len);
        let mut i = 0;
        while i < len {
            let c = b[i];
            match c >> 4 {
                0..=7 => {
                    units.push(u16::from(c));
                    i += 1;
                }
                12 | 13 => {
                    if i + 2 > len {
                        return Err(malformed("malformed input: partial character at end".to_string()));
                    }
                    let c2 = b[i + 1];
                    if c2 & 0xC0 != 0x80 {
                        return Err(malformed(format!("malformed input around byte {}", i + 2)));
                    }
                    units.push((u16::from(c & 0x1F) << 6) | u16::from(c2 & 0x3F));
                    i += 2;
                }
                14 => {
                    if i + 3 > len {
                        return Err(malformed("malformed input: partial character at end".to_string()));
                    }
                    let (c2, c3) = (b[i + 1], b[i + 2]);
                    if c2 & 0xC0 != 0x80 || c3 & 0xC0 != 0x80 {
                        return Err(malformed(format!("malformed input around byte {}", i + 2)));
                    }
                    units.push((u16::from(c & 0x0F) << 12) | (u16::from(c2 & 0x3F) << 6) | u16::from(c3 & 0x3F));
                    i += 3;
                }
                _ => return Err(malformed(format!("malformed input around byte {i}"))),
            }
        }
        Ok(String::from_utf16_lossy(&units))
    }
}

/// A JSON object written field by field, in order (`StaffEdit.Json`).
pub struct Json {
    b: String,
}

impl Default for Json {
    fn default() -> Json {
        Json::new()
    }
}

impl Json {
    pub fn new() -> Json {
        Json { b: "{".to_string() }
    }

    pub fn s(mut self, k: &str, v: Option<&str>) -> Json {
        self.key(k);
        match v {
            None => self.b.push_str("null"),
            Some(v) => quote(&mut self.b, v),
        }
        self
    }

    pub fn i(mut self, k: &str, v: i64) -> Json {
        self.key(k);
        self.b.push_str(&v.to_string());
        self
    }

    pub fn b(mut self, k: &str, v: bool) -> Json {
        self.key(k);
        self.b.push_str(if v { "true" } else { "false" });
        self
    }

    /// `v`, a JSON value as text, as it is.
    pub fn raw(mut self, k: &str, v: &str) -> Json {
        self.key(k);
        self.b.push_str(v);
        self
    }

    fn key(&mut self, k: &str) {
        if self.b.len() > 1 {
            self.b.push(',');
        }
        quote(&mut self.b, k);
        self.b.push(':');
    }

    pub fn done(mut self) -> String {
        self.b.push('}');
        self.b
    }
}

/// `Json.quote`: each UTF-16 unit below a space escaped, a surrogate pair as it is.
pub fn quote(b: &mut String, s: &str) {
    b.push('"');
    for c in s.chars() {
        match c {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            '\n' => b.push_str("\\n"),
            '\r' => b.push_str("\\r"),
            '\t' => b.push_str("\\t"),
            c if (c as u32) < 0x20 => b.push_str(&format!("\\u{:04x}", c as u32)),
            c => b.push(c),
        }
    }
    b.push('"');
}
