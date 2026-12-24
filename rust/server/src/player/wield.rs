//! The rules of putting an item on (`fastrsc.server.player.Wield`): who may wear it (`Equipment.ableToEquip`), what
//! it takes off (`Item.wieldingAffectsItem`), and the form-fitting chainmail swap. The staff edits' readings of the
//! same rules on a stored character are the staff pages', not here.

use super::items;
use crate::fault::Fault;
use crate::login::world_entry;
use crate::model::{GameWorld, PlayerId};
use fastrsc_java::string as jstr;
use fastrsc_world::defs::ItemDef;

/// `Equipment.chainBodyIds` and `chainTopIds`, pair by pair (Equipment.java:23-42).
const CHAIN_BODY: [i32; 8] = [113, 7, 114, 431, 115, 116, 400, 1368];
const CHAIN_TOP: [i32; 8] = [1530, 1531, 1532, 1533, 1534, 1535, 1536, 1537];

/// `EntityHandler.getItemDef` dereferenced: a null for an id outside the list.
fn def(world: &GameWorld, id: i32) -> Result<&ItemDef, Fault> {
    world.image.definitions.item(id).ok_or_else(Fault::null_pointer)
}

fn form_fitting(world: &GameWorld) -> bool {
    world.config.custom.want_custom_sprites && world.config.custom.form_fitting_chainmail
}

/// A chain top taken off becomes its body, with form-fitting chainmail; any other id stays.
pub fn chain_body_of(world: &GameWorld, id: i32) -> i32 {
    if form_fitting(world)
        && let Some(i) = CHAIN_TOP.iter().position(|&top| top == id)
    {
        return CHAIN_BODY[i];
    }
    id
}

/// The id `equipItem` swaps `id` for before it is put on, with form-fitting chainmail (Equipment.java:300-322): a
/// man's chain top its body, a woman's body its top; -1 for no swap.
pub fn form_fit_swap(world: &GameWorld, id: i32, male: bool) -> i32 {
    if !form_fitting(world) {
        return -1;
    }
    let (mine, theirs) = if male { (CHAIN_TOP, CHAIN_BODY) } else { (CHAIN_BODY, CHAIN_TOP) };
    mine.iter().rposition(|&m| m == id).map_or(-1, |i| theirs[i])
}

/// `Item.wieldingAffectsItem` (Item.java:243-253): whether wearing `wearing` takes `other` off.
pub fn affects(world: &GameWorld, wearing: i32, other: i32) -> Result<bool, Fault> {
    let w = def(world, wearing)?;
    let o = def(world, other)?;
    if !o.is_wearable || !w.is_wearable {
        return Ok(false);
    }
    Ok(world.image.definitions.item_affected_types.get(&w.wearable_id).is_some_and(|a| a.contains(&o.wearable_id)))
}

/// `gatherConflictingItems` (Equipment.java:527-541): the equipment tab's slots, in order, whose items putting on
/// `id` takes off; a stack of the same id is no conflict. `worn` holds each slot's item id, -1 for none.
pub fn conflicting(world: &GameWorld, worn: &[i32], id: i32) -> Result<Vec<usize>, Fault> {
    let stackable = def(world, id)?.is_stackable;
    let mut out = Vec::new();
    for (slot, &w) in worn.iter().enumerate() {
        if w >= 0 && affects(world, id, w)? {
            if stackable && id == w {
                continue;
            }
            out.push(slot);
        }
    }
    Ok(out)
}

/// Whether `equipmentAdd` puts `id` into its slot once the slots `off` are emptied: the slot then empty, or holding
/// a stack of the same stackable item.
pub fn slot_takes(world: &GameWorld, worn: &[i32], off: &[usize], id: i32) -> Result<bool, Fault> {
    let d = def(world, id)?;
    let Some(slot) = usize::try_from(d.worn_item_index).ok().filter(|&s| s < worn.len()) else {
        return Ok(false);
    };
    Ok(worn[slot] < 0 || off.contains(&slot) || d.is_stackable && worn[slot] == id)
}

fn earned(out: &mut Vec<String>, second: &str) {
    out.push("you have not earned the right to wear this yet".to_string());
    out.push(second.to_string());
}

/// `Equipment.ableToEquip` (Equipment.java:614-771): the lines refusing the item to the player, in the order
/// upstream sends them; none when it may be worn. `skip_quests` passes the quest requirements, as
/// `equip_quest_items_without_quests` passes all but the Legends Quest's.
pub fn refusal(world: &GameWorld, p: PlayerId, id: i32, skip_quests: bool) -> Result<Vec<String>, Fault> {
    let config = &world.config;
    let player = world.player(p);
    let mut out = Vec::new();
    let d = def(world, id)?;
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
    let level = |skill: i32| {
        usize::try_from(skill).ok().and_then(|s| player.max_level.get(s)).copied().ok_or_else(|| {
            Fault::index_out_of_bounds(format!("Index {skill} out of bounds for length {}", player.max_level.len()))
        })
    };
    if level(required_skill)? < required_level && !bypass {
        out.push("You are not a high enough level to use this item".to_string());
        let name = world_entry::skill_name(world, required_skill as usize);
        out.push(format!("You need to have a {name} level of {required_level}"));
    }
    if let Some(optional) = optional
        && level(0)? < optional
        && !bypass
    {
        out.push("You are not a high enough level to use this item".to_string());
        out.push(format!("You need to have a {} level of {optional}", world_entry::skill_name(world, 0)));
    }
    if d.is_female_only && player.male {
        out.push("It doesn't fit!".to_string());
        out.push("Perhaps I should get someone to adjust it for me".to_string());
    }
    let stage = |quest: i32| player.quests().get(&quest).copied().unwrap_or(0);
    let wearing = |id: i32| items::has_equipped(world, p, id);
    let quest_free = skip_quests || config.custom.equip_quest_items_without_quests;
    let iron = player.iron_man;
    if !quest_free && (id == 401 || id == 407) && stage(16) != -1 {
        earned(&mut out, "you need to complete the dragon slayer quest");
    } else if !quest_free && id == 593 && stage(18) != -1 {
        earned(&mut out, "you need to complete the Lost city of zanaris quest");
    } else if !quest_free && id == 594 && stage(19) != -1 {
        earned(&mut out, "you need to complete the Hero's guild entry quest");
    } else if !quest_free && id == 1278 && stage(49) != -1 {
        earned(&mut out, "you need to complete the legend's guild quest");
    } else if id == 1217 && (wearing(1213) || wearing(1214))
        || id == 1218 && (wearing(1213) || wearing(1215))
        || id == 1216 && (wearing(1214) || wearing(1215))
    {
        out.push("you may not wield this staff while wearing a cape of another god".to_string());
    } else if id == 1215 && (wearing(1216) || wearing(1218))
        || id == 1214 && (wearing(1216) || wearing(1217))
        || id == 1213 && (wearing(1217) || wearing(1218))
    {
        out.push("you may not wear this cape while wielding staffs of the other gods".to_string());
    } else if matches!(id, 1290 | 1291 | 1554 | 1292 | 1557) && iron != 1 {
        out.push("You need to be an Ironman to wear this".to_string());
    } else if matches!(id, 1293 | 1294 | 1555 | 1295 | 1558) && iron != 2 {
        out.push("You need to be an Ultimate Ironman to wear this".to_string());
    } else if matches!(id, 1296 | 1297 | 1556 | 1298 | 1559) && iron != 3 {
        out.push("You need to be a Hardcore Ironman to wear this".to_string());
    } else if !skip_quests && id == 2254 && stage(49) != -1 {
        earned(&mut out, "you need to complete the Legends Quest");
    }
    Ok(out)
}
