//! The rules of putting an item on (`fastrsc.server.player.Wield`), read off what a character holds rather than off
//! a player in play: who may wear it (`Equipment.ableToEquip`), what it takes off (`Item.wieldingAffectsItem`), and
//! the form-fitting chainmail swap. A staff equip of a stored character ([`crate::staff::stored_edits`]) and one of
//! a player in play ([`crate::staff::live_edits`]) read the same; a player's own equip reads them through
//! [`super::wield`], on the world and the player.
//!
//! [`Wield::refusal`], [`Wield::affects`], [`Wield::conflicting`], [`Wield::slot_takes`], [`Wield::chain_body_of`]
//! and [`Wield::form_fit_swap`] are wield.rs's functions of the same names, over a [`Wearer`].

use crate::fault::Fault;
use crate::model::player::player::INVENTORY_SIZE;
use crate::model::{GameWorld, PlayerId};
use fastrsc_java::string as jstr;
use fastrsc_world::config::ServerConfig;
use fastrsc_world::defs::{Definitions, ItemDef};

/// What the rules read of the character (`Wield.Wearer`).
pub trait Wearer {
    /// The skill's maximum level; an index past the levels throws.
    fn max_level(&self, skill: i32) -> Result<i32, Fault>;

    fn quest_stage(&self, quest: i32) -> i32;

    fn male(&self) -> bool;

    fn iron_man(&self) -> i32;

    /// `Equipment.hasEquipped`: the item worn, in the equipment tab or wielded in the inventory.
    fn wearing(&self, id: i32) -> bool;
}

/// `Items.wearer(p)`: what the wield rules read of a player in play.
pub struct PlayerWearer<'a> {
    pub world: &'a GameWorld,
    pub p: PlayerId,
}

impl Wearer for PlayerWearer<'_> {
    fn max_level(&self, skill: i32) -> Result<i32, Fault> {
        let levels = &self.world.player(self.p).max_level;
        usize::try_from(skill).ok().and_then(|s| levels.get(s)).copied().ok_or_else(|| {
            Fault::index_out_of_bounds(format!("Index {skill} out of bounds for length {}", levels.len()))
        })
    }

    fn quest_stage(&self, quest: i32) -> i32 {
        self.world.player(self.p).quests().get(&quest).copied().unwrap_or(0)
    }

    fn male(&self) -> bool {
        self.world.player(self.p).male
    }

    fn iron_man(&self) -> i32 {
        self.world.player(self.p).iron_man
    }

    fn wearing(&self, id: i32) -> bool {
        super::items::has_equipped(self.world, self.p, id)
    }
}

/// An inventory slot as the rules read it (`Wield.Held`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: i32,
    pub amount: i32,
    pub noted: bool,
    pub wielded: bool,
}

/// The items an equip or an unequip moves, each by the id it starts as with the ids it may end as: a
/// `LinkedHashMap<Integer, LinkedHashSet<Integer>>`, in the order put.
pub type Moves = Vec<(i32, Vec<i32>)>;

/// `Equipment.chainBodyIds` and `chainTopIds`, pair by pair (Equipment.java:23-42).
const CHAIN_BODY: [i32; 8] = [113, 7, 114, 431, 115, 116, 400, 1368];
const CHAIN_TOP: [i32; 8] = [1530, 1531, 1532, 1533, 1534, 1535, 1536, 1537];

/// The refusal of an item no container of the realm may hold, live or stored.
pub const UNKNOWN_ITEM: &str = "no such item on this realm";
/// `ItemEquip`'s refusal of an item of members only on a free world.
pub const MEMBERS: &str = "You need to be a member to use this object";
/// `equipItemFromInventory`'s refusal of an inventory without room for what comes off (Equipment.java:392-395).
pub const NO_INVENTORY_ROOM: &str = "You need more inventory space to equip that.";
/// The refusal of an item that does not stack held more than one to a slot: a row no game path writes.
pub const MISCOUNTED: &str = "a slot holds more than one of an item that does not stack";
/// The refusal of an equip whose slot would still hold an item it does not take off.
pub const SLOT_FILLED: &str = "the slot it is worn in holds an item it does not take off";
/// `unequipItem`'s refusal of a full inventory (Equipment.java:210-212).
pub const NO_UNEQUIP_ROOM: &str = "You need more inventory space to unequip that.";

/// `ItemId.SLAVES_ROBE_BOTTOM`, `SLAVES_ROBE_TOP`; `Quests.TOURIST_TRAP`.
const SLAVES_ROBE_BOTTOM: i32 = 1022;
const SLAVES_ROBE_TOP: i32 = 1023;
const TOURIST_TRAP: i32 = 43;

/// Whether an inventory of `size` has room for `conflicts` items coming off, the one put on leaving it.
pub fn room_for(size: usize, conflicts: usize) -> bool {
    INVENTORY_SIZE as i64 - size as i64 + 1 >= conflicts as i64
}

/// Whether Tourist Trap's `RemoveObjTrigger` takes the item's removal at `(x, y)`
/// (Tourist_Trap_Mechanism.java:39-41): a slave robe in the mining cave before the quest is complete, whose removal
/// there is a scene of the quest's.
pub fn tourist_trap_holds(id: i32, x: i32, y: i32, w: &dyn Wearer) -> bool {
    (id == SLAVES_ROBE_BOTTOM || id == SLAVES_ROBE_TOP)
        && (49..=95).contains(&x)
        && (3600..=3647).contains(&y)
        && w.quest_stage(TOURIST_TRAP) != -1
}

/// `Wield.meetsLoginLevels`, the level half of the login's check of what is worn (Player.java:1047-1171), as
/// `login::world_entry::meets_login_levels` reads it off a player's levels, here off whatever `max_level` reads: the
/// item's own requirement, and the spear, throwing knife, Staff of Iban and battlestaff one, which the equipment-tab
/// check reads on agility and the inventory one on attack (Player.java:1064-1078, :1141-1153); a poisoned dart,
/// knife or spear passes unless the strict checks say not.
pub fn meets_login_levels(
    config: &ServerConfig,
    d: &ItemDef,
    id: i32,
    max_level: &dyn Fn(i32) -> Result<i32, Fault>,
) -> Result<bool, Fault> {
    let required_level = d.required_level;
    let lower = jstr::to_lower_case(d.name.as_deref().ok_or_else(Fault::null_pointer)?);
    let c = &config.checks;
    let bypass = !c.strict_check_all
        && lower.starts_with("poisoned")
        && ((lower.ends_with("throwing dart") && !c.strict_pdart_check)
            || (lower.ends_with("throwing knife") && !c.strict_pknife_check)
            || (lower.ends_with("spear") && !c.strict_pspear_check));
    if bypass {
        return Ok(true);
    }
    let mut optional_level = None;
    if lower.ends_with("spear") || lower.ends_with("throwing knife") {
        optional_level = Some(if required_level <= 10 { required_level } else { required_level + 5 });
    }
    if id == 1000 || lower.contains("battlestaff") {
        optional_level = Some(required_level);
    }
    let optional_skill = if config.custom.want_equipment_tab { 16 } else { 0 };
    if max_level(d.required_skill_index)? < required_level {
        return Ok(false);
    }
    match optional_level {
        None => Ok(true),
        Some(optional) => Ok(max_level(optional_skill)? >= optional),
    }
}

fn moves(out: &mut Moves, from: i32, to: i32) {
    let at = match out.iter().position(|(k, _)| *k == from) {
        Some(i) => i,
        None => {
            out.push((from, Vec::new()));
            out.len() - 1
        }
    };
    for id in [from, to] {
        if !out[at].1.contains(&id) {
            out[at].1.push(id);
        }
    }
}

/// The amount of the last unnoted inventory stack of `id`, the one `equipItemFromInventory` puts on.
fn last_amount(inventory: &[Held], id: i32) -> i32 {
    inventory.iter().rev().find(|h| h.id == id && !h.noted).map_or(1, |h| h.amount)
}

fn earned(out: &mut Vec<String>, second: &str) {
    out.push("you have not earned the right to wear this yet".to_string());
    out.push(second.to_string());
}

/// The rules of a realm: its definitions, its conf and its skills' short names, as the refusal names them.
#[derive(Clone, Copy)]
pub struct Wield<'a> {
    pub defs: &'a Definitions,
    pub config: &'a ServerConfig,
    pub skill_names: &'a [&'static str],
}

impl<'a> Wield<'a> {
    /// `Items.wield()` of a world.
    pub fn of(world: &'a GameWorld) -> Wield<'a> {
        Wield { defs: &world.image.definitions, config: &world.config, skill_names: &world.skills.short_names }
    }

    pub fn def(&self, id: i32) -> Option<&'a ItemDef> {
        self.defs.item(id)
    }

    /// A definition dereferenced: a null for an id outside the list.
    fn def_of(&self, id: i32) -> Result<&'a ItemDef, Fault> {
        self.def(id).ok_or_else(Fault::null_pointer)
    }

    fn skill_name(&self, skill: i32) -> Result<&'static str, Fault> {
        usize::try_from(skill).ok().and_then(|s| self.skill_names.get(s)).copied().ok_or_else(|| {
            Fault::index_out_of_bounds(format!("Index {skill} out of bounds for length {}", self.skill_names.len()))
        })
    }

    /// Whether the realm has the equipment tab.
    pub fn tab(&self) -> bool {
        self.config.custom.want_equipment_tab
    }

    /// Whether the realm's items of members only may be worn: `ItemEquip.process` (ItemEquip.java:66-69).
    pub fn members_refused(&self, d: &ItemDef) -> bool {
        !self.config.game.member_world && d.is_members_only
    }

    /// Why the login's check would take the item off again ([`meets_login_levels`]); none when it
    /// keeps it, or when the realm wields without level requirements and makes no such check.
    fn taken_off_at_login(&self, w: &dyn Wearer, id: i32) -> Result<Option<String>, Fault> {
        if self.config.retro.no_level_requirement_wield {
            return Ok(None);
        }
        let meets = meets_login_levels(self.config, self.def_of(id)?, id, &|skill| w.max_level(skill))?;
        if meets {
            return Ok(None);
        }
        let mut line = "the login's level check would take it off again".to_string();
        if self.tab() {
            line.push_str(": a spear, throwing knife or staff also needs its level in ");
            line.push_str(self.skill_name(16)?);
        }
        Ok(Some(line))
    }

    fn form_fitting(&self) -> bool {
        self.config.custom.want_custom_sprites && self.config.custom.form_fitting_chainmail
    }

    /// A chain top taken off becomes its body, with form-fitting chainmail; any other id stays.
    pub fn chain_body_of(&self, id: i32) -> i32 {
        if self.form_fitting()
            && let Some(i) = CHAIN_TOP.iter().position(|&top| top == id)
        {
            return CHAIN_BODY[i];
        }
        id
    }

    /// The id `equipItem` swaps `id` for before it is put on, with form-fitting chainmail (Equipment.java:300-322):
    /// a man's chain top its body, a woman's body its top; -1 for no swap.
    pub fn form_fit_swap(&self, id: i32, male: bool) -> i32 {
        if !self.form_fitting() {
            return -1;
        }
        let (mine, theirs) = if male { (CHAIN_TOP, CHAIN_BODY) } else { (CHAIN_BODY, CHAIN_TOP) };
        mine.iter().rposition(|&m| m == id).map_or(-1, |i| theirs[i])
    }

    /// `Item.wieldingAffectsItem` (Item.java:243-253): whether wearing `wearing` takes `other` off.
    pub fn affects(&self, wearing: i32, other: i32) -> Result<bool, Fault> {
        let w = self.def_of(wearing)?;
        let o = self.def_of(other)?;
        if !o.is_wearable || !w.is_wearable {
            return Ok(false);
        }
        Ok(self.defs.item_affected_types.get(&w.wearable_id).is_some_and(|a| a.contains(&o.wearable_id)))
    }

    /// `gatherConflictingItems` (Equipment.java:527-541): the equipment tab's slots, in order, whose items putting
    /// on `id` takes off; a stack of the same id is no conflict. `worn` holds each slot's item id, -1 for none.
    pub fn conflicting(&self, worn: &[i32], id: i32) -> Result<Vec<usize>, Fault> {
        let stackable = self.def_of(id)?.is_stackable;
        let mut out = Vec::new();
        for (slot, &w) in worn.iter().enumerate() {
            if w >= 0 && self.affects(id, w)? {
                if stackable && id == w {
                    continue;
                }
                out.push(slot);
            }
        }
        Ok(out)
    }

    /// `Equipment.ableToEquip` (Equipment.java:614-771): the lines refusing the item, in the order upstream sends
    /// them; none when it may be worn. `skip_quests` passes the quest requirements, as
    /// `equip_quest_items_without_quests` passes all but the Legends Quest's.
    pub fn refusal(&self, w: &dyn Wearer, id: i32, skip_quests: bool) -> Result<Vec<String>, Fault> {
        let config = self.config;
        let mut out = Vec::new();
        let d = self.def_of(id)?;
        let has_requirement = !config.retro.no_level_requirement_wield;
        let required_level = if has_requirement { d.required_level } else { 1 };
        let required_skill = d.required_skill_index;
        let lower = jstr::to_lower_case(d.name.as_deref().ok_or_else(Fault::null_pointer)?);
        let mut optional: Option<i32> = None;
        let c = &config.checks;
        let bypass = !c.strict_check_all
            && lower.starts_with("poisoned")
            && ((lower.ends_with("throwing dart") && !c.strict_pdart_check)
                || (lower.ends_with("throwing knife") && !c.strict_pknife_check)
                || (lower.ends_with("spear") && !c.strict_pspear_check));
        if lower.ends_with("spear") || lower.ends_with("throwing knife") {
            optional = Some(if required_level <= 10 { required_level } else { required_level + 5 });
        }
        if id == 1000 || lower.contains("battlestaff") {
            optional = Some(required_level);
        }
        if optional.is_some() && !has_requirement {
            optional = Some(1);
        }
        if w.max_level(required_skill)? < required_level && !bypass {
            out.push("You are not a high enough level to use this item".to_string());
            out.push(format!("You need to have a {} level of {required_level}", self.skill_name(required_skill)?));
        }
        if let Some(optional) = optional
            && w.max_level(0)? < optional
            && !bypass
        {
            out.push("You are not a high enough level to use this item".to_string());
            out.push(format!("You need to have a {} level of {optional}", self.skill_name(0)?));
        }
        if d.is_female_only && w.male() {
            out.push("It doesn't fit!".to_string());
            out.push("Perhaps I should get someone to adjust it for me".to_string());
        }
        let quest_free = skip_quests || config.custom.equip_quest_items_without_quests;
        if !quest_free && (id == 401 || id == 407) && w.quest_stage(16) != -1 {
            earned(&mut out, "you need to complete the dragon slayer quest");
        } else if !quest_free && id == 593 && w.quest_stage(18) != -1 {
            earned(&mut out, "you need to complete the Lost city of zanaris quest");
        } else if !quest_free && id == 594 && w.quest_stage(19) != -1 {
            earned(&mut out, "you need to complete the Hero's guild entry quest");
        } else if !quest_free && id == 1278 && w.quest_stage(49) != -1 {
            earned(&mut out, "you need to complete the legend's guild quest");
        } else if id == 1217 && (w.wearing(1213) || w.wearing(1214))
            || id == 1218 && (w.wearing(1213) || w.wearing(1215))
            || id == 1216 && (w.wearing(1214) || w.wearing(1215))
        {
            out.push("you may not wield this staff while wearing a cape of another god".to_string());
        } else if id == 1215 && (w.wearing(1216) || w.wearing(1218))
            || id == 1214 && (w.wearing(1216) || w.wearing(1217))
            || id == 1213 && (w.wearing(1217) || w.wearing(1218))
        {
            out.push("you may not wear this cape while wielding staffs of the other gods".to_string());
        } else if matches!(id, 1290 | 1291 | 1554 | 1292 | 1557) && w.iron_man() != 1 {
            out.push("You need to be an Ironman to wear this".to_string());
        } else if matches!(id, 1293 | 1294 | 1555 | 1295 | 1558) && w.iron_man() != 2 {
            out.push("You need to be an Ultimate Ironman to wear this".to_string());
        } else if matches!(id, 1296 | 1297 | 1556 | 1298 | 1559) && w.iron_man() != 3 {
            out.push("You need to be a Hardcore Ironman to wear this".to_string());
        } else if !skip_quests && id == 2254 && w.quest_stage(49) != -1 {
            earned(&mut out, "you need to complete the Legends Quest");
        }
        Ok(out)
    }

    /// The id put on for the inventory's item `id`: its form-fitting swap on a realm with the equipment tab, else
    /// itself.
    pub fn put_on(&self, id: i32, male: bool) -> i32 {
        let swapped = if self.tab() { self.form_fit_swap(id, male) } else { -1 };
        if swapped < 0 { id } else { swapped }
    }

    /// Why a staff equip of the inventory's item at `index` is refused, live or stored alike; none when the game's
    /// own wield puts it on whole. The item and what the player's equip packet checks (`ItemEquip.process`,
    /// ItemEquip.java:61-69); `ableToEquip`'s lines, joined, its quest requirements passed when `force`; then the
    /// room for what comes off. What the game would let fall to the ground is refused too: an item coming off that
    /// `client_knows` not, and a worn stack that cannot take the stack put on.
    ///
    /// `worn` is the equipment tab's ids by slot, -1 for none; `worn_amount` its amounts by slot.
    #[allow(clippy::too_many_arguments)]
    pub fn staff_refusal(
        &self,
        w: &dyn Wearer,
        inventory: &[Held],
        worn: &[i32],
        worn_amount: &[i32],
        index: usize,
        force: bool,
        client_knows: &dyn Fn(i32) -> bool,
    ) -> Result<Option<String>, Fault> {
        let it = inventory.get(index).ok_or_else(|| {
            Fault::new(
                crate::fault::Kind::Runtime,
                "java.lang.IndexOutOfBoundsException",
                Some(format!("Index {index} out of bounds for length {}", inventory.len())),
            )
        })?;
        let Some(d) = self.def(it.id) else { return Ok(Some(UNKNOWN_ITEM.to_string())) };
        if inventory.iter().any(|h| self.def(h.id).is_none())
            || worn.iter().any(|&id| id >= 0 && self.def(id).is_none())
        {
            return Ok(Some(UNKNOWN_ITEM.to_string()));
        }
        if it.noted {
            return Ok(Some("a note is not worn".to_string()));
        }
        if !d.is_wearable {
            return Ok(Some("the item is not worn".to_string()));
        }
        if it.wielded {
            return Ok(Some("the item is already worn".to_string()));
        }
        if !d.is_stackable && it.amount != 1 {
            return Ok(Some(MISCOUNTED.to_string()));
        }
        if self.members_refused(d) {
            return Ok(Some(MEMBERS.to_string()));
        }
        let id = self.put_on(it.id, w.male());
        if self.def(id).is_none() {
            return Ok(Some(UNKNOWN_ITEM.to_string()));
        }
        let no = self.refusal(w, id, force)?;
        if !no.is_empty() {
            return Ok(Some(no.join(" ")));
        }
        if let Some(login) = self.taken_off_at_login(w, id)? {
            return Ok(Some(login));
        }
        if !self.tab() {
            return Ok(None);
        }
        if !client_knows(id) {
            return Ok(Some("the player's client does not know the item it is worn as".to_string()));
        }
        let off = self.conflicting(worn, id)?;
        if !room_for(inventory.len(), off.len()) {
            return Ok(Some(NO_INVENTORY_ROOM.to_string()));
        }
        for &slot in &off {
            if !client_knows(self.chain_body_of(worn[slot])) {
                return Ok(Some("the player's client does not know an item that would come off".to_string()));
            }
            if !self.def_of(worn[slot])?.is_stackable && worn_amount[slot] != 1 {
                return Ok(Some(MISCOUNTED.to_string()));
            }
        }
        if !self.slot_takes(worn, &off, id)? {
            return Ok(Some(SLOT_FILLED.to_string()));
        }
        // `slotTakes` passed: the slot is one of `worn`'s.
        let slot = self.def_of(id)?.worn_item_index as usize;
        if worn[slot] == id
            && i64::from(worn_amount[slot]) + i64::from(last_amount(inventory, id)) > i64::from(i32::MAX)
        {
            return Ok(Some("the worn stack has no room for it".to_string()));
        }
        Ok(None)
    }

    /// Whether `equipmentAdd` puts `id` into its slot once the slots `off` are emptied: the slot then empty, or
    /// holding a stack of the same stackable item.
    pub fn slot_takes(&self, worn: &[i32], off: &[usize], id: i32) -> Result<bool, Fault> {
        let d = self.def_of(id)?;
        let Some(slot) = usize::try_from(d.worn_item_index).ok().filter(|&s| s < worn.len()) else {
            return Ok(false);
        };
        Ok(worn[slot] < 0 || off.contains(&slot) || d.is_stackable && worn[slot] == id)
    }

    /// Why a staff unequip of a worn item is refused, live or stored alike; none when the game's own unwield takes
    /// it off whole (`Equipment.unequipItem`, Equipment.java:161-290). `from_tab`: the equipment tab's item, which
    /// goes into the inventory, a chain top as its body; else an inventory item wielded in place. What the player's
    /// remove packet would hand to Tourist Trap's scene rather than the unwield is refused, as is what the add would
    /// let fall. `x` and `y` are the character's tile.
    #[allow(clippy::too_many_arguments)]
    pub fn staff_unequip_refusal(
        &self,
        w: &dyn Wearer,
        from_tab: bool,
        it: Held,
        inventory_size: usize,
        client_knows: &dyn Fn(i32) -> bool,
        x: i32,
        y: i32,
    ) -> Result<Option<String>, Fault> {
        if from_tab && !self.tab() {
            return Ok(Some("this realm has no equipment tab".to_string()));
        }
        if !from_tab && self.tab() {
            return Ok(Some("with the equipment tab a worn item is in its slot".to_string()));
        }
        let Some(d) = self.def(it.id) else { return Ok(Some(UNKNOWN_ITEM.to_string())) };
        if !from_tab && !it.wielded || !d.is_wearable {
            return Ok(Some("the item is not worn".to_string()));
        }
        if !d.is_stackable && it.amount != 1 {
            return Ok(Some(MISCOUNTED.to_string()));
        }
        if tourist_trap_holds(it.id, x, y, w) {
            return Ok(Some(
                "a slave robe comes off in Tourist Trap's mining cave only by the player's own hand".to_string(),
            ));
        }
        if from_tab && inventory_size >= INVENTORY_SIZE {
            return Ok(Some(NO_UNEQUIP_ROOM.to_string()));
        }
        if from_tab && !client_knows(self.chain_body_of(it.id)) {
            return Ok(Some("the player's client does not know the item it comes off as".to_string()));
        }
        Ok(None)
    }

    /// The items an equip of the inventory's item at `index` moves, each by the id it starts as with the ids it may
    /// end as: the item and the id it is worn as; each item it takes off and the id it comes off as.
    pub fn equip_moves(&self, male: bool, inventory: &[Held], worn: &[i32], index: usize) -> Result<Moves, Fault> {
        let mut out = Moves::new();
        let id = inventory[index].id;
        let on = self.put_on(id, male);
        moves(&mut out, id, on);
        if self.tab() {
            for slot in self.conflicting(worn, on)? {
                moves(&mut out, worn[slot], self.chain_body_of(worn[slot]));
            }
        } else {
            for h in inventory {
                if h.wielded && self.affects(on, h.id)? {
                    moves(&mut out, h.id, h.id);
                }
            }
        }
        Ok(out)
    }

    /// The item an unequip of `id` moves, with the id it comes off as.
    pub fn unequip_moves(&self, id: i32) -> Moves {
        let mut out = Moves::new();
        moves(&mut out, id, self.chain_body_of(id));
        out
    }
}
