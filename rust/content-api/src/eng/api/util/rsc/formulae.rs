//! `Formulae` (util/rsc/Formulae.java): content's own rolls and tables. A roll draws as `DataConversions.random`
//! does, once, before its level test.

use crate::api::constants::item_id::ItemId;
use crate::api::external::firemaking_def::FiremakingDef;
use crate::api::external::gauntlets::Gauntlets;
use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::cx::Cx;
use crate::eng::api::plugins::functions;
use crate::eng::api::util::rsc::data_conversions::random;
use crate::fault::{Fault, Result, Throwable};
use crate::lang::Arr;

pub fn fishing_tool_ids(_cx: &Cx) -> Result<Arr<i32>> {
    Ok(Arr::from_vec(vec![
        ItemId::OILY_FISHING_ROD.id(),
        ItemId::LOBSTER_POT.id(),
        ItemId::HARPOON.id(),
        ItemId::FLY_FISHING_ROD.id(),
        ItemId::BIG_NET.id(),
        ItemId::FISHING_ROD.id(),
        ItemId::NET.id(),
    ]))
}

pub fn woodcutting_axe_ids(_cx: &Cx) -> Result<Arr<i32>> {
    Ok(Arr::from_vec(vec![
        ItemId::DRAGON_WOODCUTTING_AXE.id(),
        ItemId::RUNE_AXE.id(),
        ItemId::ADAMANTITE_AXE.id(),
        ItemId::MITHRIL_AXE.id(),
        ItemId::BLACK_AXE.id(),
        ItemId::STEEL_AXE.id(),
        ItemId::IRON_AXE.id(),
        ItemId::BRONZE_AXE.id(),
    ]))
}

pub fn mining_axe_ids(_cx: &Cx) -> Result<Arr<i32>> {
    Ok(Arr::from_vec(vec![
        ItemId::RUNE_PICKAXE.id(),
        ItemId::ADAMANTITE_PICKAXE.id(),
        ItemId::MITHRIL_PICKAXE.id(),
        ItemId::STEEL_PICKAXE.id(),
        ItemId::IRON_PICKAXE.id(),
        ItemId::BRONZE_PICKAXE.id(),
    ]))
}

pub fn mining_axe_lvls(_cx: &Cx) -> Result<Arr<i32>> {
    Ok(Arr::from_vec(vec![41, 31, 21, 6, 1, 1]))
}

/// Formulae.java:40-43: the chance in 256 between `low` at level 1 and `high` at level 99.
pub fn interp(_cx: &Cx, low: f64, high: f64, level: i32) -> Result<f64> {
    let value = ((low * f64::from(99i32.wrapping_sub(level)) / 98.0).floor()
        + (high * f64::from(level.wrapping_sub(1)) / 98.0).floor()
        + 1.0) as i32;
    Ok((f64::from(value) / 256.0).clamp(0.0, 1.0))
}

fn height(y: i32) -> i32 {
    y / 944
}

/// Formulae.java:61-82: the same tile a floor up or down, the top floor going up to the ground and the ground
/// down to the cellar.
pub fn get_new_y(_cx: &Cx, current_y: i32, up: bool) -> Result<i32> {
    let height = height(current_y);
    let new_height = if up {
        if height == 3 {
            0
        } else if height >= 2 {
            return Ok(current_y);
        } else {
            height + 1
        }
    } else if height == 0 {
        3
    } else if height >= 3 {
        return Ok(current_y);
    } else {
        height - 1
    };
    Ok(new_height.wrapping_mul(944).wrapping_add(current_y % 944))
}

pub fn get_height(_cx: &Cx, location: Option<Point>) -> Result<i32> {
    Ok(height(crate::eng::api::model::point::xy(location.ok_or_else(Fault::null)?)?.1))
}

const P2P_LOCS: [[i32; 4]; 7] = [
    [436, 432, 719, 906],
    [48, 96, 335, 142],
    [343, 567, 457, 432],
    [203, 3206, 233, 3265],
    [397, 525, 441, 579],
    [431, 0, 1007, 1007],
    [335, 734, 437, 894],
];

/// Formulae.java:92-102: outside every members' box, on each floor.
pub fn is_f2_p_location(_cx: &Cx, location: Point) -> Result<bool> {
    let (x, y) = crate::eng::api::model::point::xy(location)?;
    for loc in P2P_LOCS {
        for floor in 0..4 {
            if x >= loc[0] && x <= loc[2] && y >= loc[1] + floor * 944 && y <= loc[3] + floor * 944 {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub fn chop_logs(cx: &Cx, woodcutting_lvl: i32) -> Result<bool> {
    calc_production_successful_legacy(cx, 1, woodcutting_lvl, true, 60)
}

/// Formulae.java:113-148: how often a skill's action repeats, by its level.
pub fn get_repeat_times(cx: &Cx, player: Player, skill: i32) -> Result<i32> {
    let max_stat = functions::get_max_level(cx, Some(player), skill)?;
    Ok(match max_stat {
        i32::MIN..=10 => 10,
        11..=19 => 12,
        20..=29 => 14,
        30..=39 => 16,
        40..=49 => 20,
        50..=59 => 24,
        60..=69 => 32,
        70..=79 => 40,
        80..=89 => 48,
        90..=95 => 56,
        96..=99 => 64,
        _ => 1000,
    })
}

pub fn cut_web(cx: &Cx) -> Result<bool> {
    Ok(random(cx, 0, 4)? <= 1)
}

pub fn fail_calculation(cx: &Cx, player: Player, skill: i32, req_level: i32) -> Result<bool> {
    let level_diff = functions::get_current_level(cx, Some(player), skill)?.wrapping_sub(req_level);
    if level_diff < 0 {
        return Ok(false);
    }
    if level_diff >= 20 {
        return Ok(true);
    }
    Ok(random(cx, 0, level_diff + 1)? != 0)
}

pub fn calc_gathering_successful_legacy_i32_i32(cx: &Cx, level_req: i32, skill_level: i32) -> Result<bool> {
    calc_gathering_successful_legacy(cx, level_req, skill_level, 0)
}

pub fn calc_gathering_successful_legacy(
    cx: &Cx,
    level_req: i32,
    skill_level: i32,
    equipment_bonus: i32,
) -> Result<bool> {
    let roll = random(cx, 1, 128)?;
    if skill_level < level_req {
        return Ok(false);
    }
    let needed = (f64::from(level_req) * 1.5) as i32;
    let threshold = skill_level.wrapping_add(equipment_bonus).wrapping_add(40).wrapping_sub(needed).clamp(1, 127);
    Ok(roll <= threshold)
}

pub fn calc_production_successful_legacy(
    cx: &Cx,
    level_req: i32,
    skill_level: i32,
    stops_failing: bool,
    level_stop_fail: i32,
) -> Result<bool> {
    calc_production_successful_legacy_i32_i32_bool_i32_i32(
        cx,
        level_req,
        skill_level,
        stops_failing,
        level_stop_fail,
        1,
    )
}

pub fn calc_production_successful_legacy_i32_i32_bool_i32_i32(
    cx: &Cx,
    level_req: i32,
    skill_level: i32,
    stops_failing: bool,
    level_stop_fail: i32,
    min_fail_chance: i32,
) -> Result<bool> {
    let roll = random(cx, 1, 256)?;
    if skill_level < level_req {
        return Ok(false);
    }
    let max_threshold = if stops_failing { 256 } else { 256i32.wrapping_sub(min_fail_chance) };
    let slope = 19200.0 / f64::from(level_stop_fail.wrapping_mul(98));
    let threshold = max_threshold.min((64.0 + f64::from(skill_level.wrapping_sub(1)) * slope).floor() as i32);
    Ok(roll <= threshold)
}

fn weighted(cx: &Cx, list: &[i32], weights: &[i32], default_return: i32) -> Result<i32> {
    if list.len() != weights.len() {
        return Err(Fault::with(
            Throwable::IllegalArgumentException,
            "weightedRandomChoice ID list and weights must be of equal length",
        ));
    }
    let mut total = weights.iter().fold(0i32, |a, w| a.wrapping_add(*w));
    let r = random(cx, 0, total.wrapping_sub(1))?;
    total = 0;
    for (item, weight) in list.iter().zip(weights) {
        if r >= total && r < total.wrapping_add(*weight) {
            return Ok(*item);
        }
        total = total.wrapping_add(*weight);
    }
    Ok(default_return)
}

pub fn weighted_random_choice(cx: &Cx, list: Arr<i32>, weights: Arr<i32>) -> Result<i32> {
    weighted(cx, &list.to_vec(), &weights.to_vec(), 0)
}

pub fn calculate_herb_drop(cx: &Cx) -> Result<i32> {
    let ids = [
        ItemId::UNIDENTIFIED_GUAM_LEAF,
        ItemId::UNIDENTIFIED_MARRENTILL,
        ItemId::UNIDENTIFIED_TARROMIN,
        ItemId::UNIDENTIFIED_HARRALANDER,
        ItemId::UNIDENTIFIED_RANARR_WEED,
        ItemId::UNIDENTIFIED_IRIT_LEAF,
        ItemId::UNIDENTIFIED_AVANTOE,
        ItemId::UNIDENTIFIED_KWUARM,
        ItemId::UNIDENTIFIED_CADANTINE,
        ItemId::UNIDENTIFIED_DWARF_WEED,
    ]
    .map(ItemId::id);
    weighted(cx, &ids, &[33, 25, 19, 14, 11, 8, 6, 5, 4, 3], ItemId::UNIDENTIFIED_GUAM_LEAF.id())
}

/// Formulae.java: a gem, or with the reroll the rare table's draw.
pub fn calculate_gem_drop(cx: &Cx, _player: Player) -> Result<i32> {
    let ids = [
        ItemId::NOTHING,
        ItemId::UNCUT_SAPPHIRE,
        ItemId::UNCUT_EMERALD,
        ItemId::UNCUT_RUBY,
        ItemId::UNCUT_DIAMOND,
        ItemId::LOOP_KEY_HALF,
        ItemId::TOOTH_KEY_HALF,
        ItemId::NOTHING_REROLL,
    ]
    .map(ItemId::id);
    let roll = weighted(cx, &ids, &[63, 32, 16, 8, 4, 2, 2, 1], ItemId::NOTHING.id())?;
    if roll != ItemId::NOTHING_REROLL.id() {
        return Ok(roll);
    }
    let rare = [ItemId::NOTHING.id(), ItemId::LEFT_HALF_DRAGON_SQUARE_SHIELD.id()];
    weighted(cx, &rare, &[124, 4], ItemId::NOTHING.id())
}

pub fn good_wine(cx: &Cx, cooking_level: i32) -> Result<bool> {
    calc_production_successful_legacy(cx, 35, cooking_level, true, 70)
}

pub fn crack_pot(cx: &Cx, required_lvl: i32, crafting_lvl: i32) -> Result<bool> {
    Ok(!calc_production_successful_legacy(cx, required_lvl, crafting_lvl, true, required_lvl.wrapping_add(8))?)
}

pub fn break_golden_item(cx: &Cx, required_lvl: i32, smithing_lvl: i32) -> Result<bool> {
    Ok(!calc_production_successful_legacy(cx, required_lvl, smithing_lvl, true, required_lvl.wrapping_add(30))?)
}

/// Only the semiprecious gems smash.
pub fn smash_gem(cx: &Cx, gem_id: i32, required_lvl: i32, crafting_lvl: i32) -> Result<bool> {
    if ![ItemId::UNCUT_OPAL.id(), ItemId::UNCUT_JADE.id(), ItemId::UNCUT_RED_TOPAZ.id()].contains(&gem_id) {
        return Ok(false);
    }
    Ok(!calc_production_successful_legacy(cx, required_lvl, crafting_lvl, true, required_lvl.wrapping_add(89))?)
}

pub fn cut_cacti(cx: &Cx) -> Result<bool> {
    Ok(random(cx, 0, 100)? > 75)
}

pub fn is_general_meat(cx: &Cx, item: Item) -> Result<bool> {
    let id = crate::eng::objects::item(cx, item)?.item.id();
    Ok([ItemId::COOKEDMEAT, ItemId::RAW_CHICKEN, ItemId::RAW_BEAR_MEAT, ItemId::RAW_RAT_MEAT, ItemId::RAW_BEEF]
        .map(ItemId::id)
        .contains(&id))
}

/// Formulae.java:602-604, failing stopping at level 35: Jagex's lights never fail from about there,
/// a deliberate deviation (design §2, U211).
pub fn light_logs(cx: &Cx, firemaking_lvl: i32) -> Result<bool> {
    calc_production_successful_legacy(cx, 1, firemaking_lvl, true, 35)
}

pub fn get_empty_jug(_cx: &Cx, full_jug: i32) -> Result<i32> {
    Ok(if full_jug == ItemId::BUCKET_OF_WATER.id() {
        ItemId::BUCKET.id()
    } else if full_jug == ItemId::JUG_OF_WATER.id() {
        ItemId::JUG.id()
    } else if full_jug == ItemId::BOWL_OF_WATER.id() {
        ItemId::BOWL.id()
    } else {
        ItemId::NOTHING.id()
    })
}

/// `burnFood` (Formulae.java:231-242): the cooking gauntlets, worn and set for cooking, raise the level for
/// swordfish, lobster and shark; the food burns until the level its perfect-cooking record names, 35 past the
/// level it needs with no such record.
pub fn burn_food(cx: &Cx, player: Player, food_id: i32, cooking_level: i32) -> Result<bool> {
    let gauntlet_bonus =
        player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::GAUNTLETS_OF_COOKING.id())?
            && player.get_cache(cx)?.get_int(cx, "famcrest_gauntlets")? == Gauntlets::COOKING.id();
    let bonus_level = if !gauntlet_bonus {
        0
    } else if food_id == ItemId::RAW_SWORDFISH.id() {
        6
    } else if food_id == ItemId::RAW_LOBSTER.id() || food_id == ItemId::RAW_SHARK.id() {
        11
    } else {
        0
    };
    let effective_level = cooking_level.wrapping_add(bonus_level);
    let levels = crate::eng::world(cx, |w| {
        let defs = &w.image.definitions;
        defs.item_cooking
            .get(&food_id)
            .map(|d| (d.required_lvl, defs.item_perfect_cooking.get(&food_id).map(|d| d.required_lvl)))
    });
    let (level_req, perfect) = levels.ok_or_else(Fault::null)?;
    let level_stop_fail = perfect.unwrap_or_else(|| level_req.wrapping_add(35));
    Ok(!calc_production_successful_legacy(cx, level_req, effective_level, true, level_stop_fail)?)
}

/// `lightCustomLogs` (Formulae.java:305-309).
pub fn light_custom_logs(cx: &Cx, def: Option<FiremakingDef>, firemaking_lvl: i32) -> Result<bool> {
    let level_req = def.ok_or_else(Fault::null)?.get_required_level(cx)?;
    calc_production_successful_legacy(cx, level_req, firemaking_lvl, true, level_req.wrapping_add(59))
}
