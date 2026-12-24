use crate::api::external::firemaking_def::FiremakingDef;
use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rsc.Formulae`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Formulae(pub Handle);
handle!(Formulae);
pub fn fishing_tool_ids(cx: &Cx) -> Result<Arr<i32>> {
    crate::eng::api::util::rsc::formulae::fishing_tool_ids(cx)
}
pub fn mining_axe_ids(cx: &Cx) -> Result<Arr<i32>> {
    crate::eng::api::util::rsc::formulae::mining_axe_ids(cx)
}
pub fn mining_axe_lvls(cx: &Cx) -> Result<Arr<i32>> {
    crate::eng::api::util::rsc::formulae::mining_axe_lvls(cx)
}
pub fn woodcutting_axe_ids(cx: &Cx) -> Result<Arr<i32>> {
    crate::eng::api::util::rsc::formulae::woodcutting_axe_ids(cx)
}
pub fn break_golden_item(cx: &Cx, _required_lvl: i32, _smithing_lvl: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::break_golden_item(cx, _required_lvl, _smithing_lvl)
}
pub fn burn_food(cx: &Cx, _player: Player, _food_id: i32, _cooking_level: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::burn_food(cx, _player, _food_id, _cooking_level)
}
pub fn calc_gathering_successful_legacy(
    cx: &Cx,
    _level_req: i32,
    _skill_level: i32,
    _equipment_bonus: i32,
) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::calc_gathering_successful_legacy(
        cx,
        _level_req,
        _skill_level,
        _equipment_bonus,
    )
}
pub fn calc_gathering_successful_legacy_i32_i32(cx: &Cx, _level_req: i32, _skill_level: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::calc_gathering_successful_legacy_i32_i32(cx, _level_req, _skill_level)
}
pub fn calc_production_successful_legacy(
    cx: &Cx,
    _level_req: i32,
    _skill_level: i32,
    _stops_failing: bool,
    _level_stop_fail: i32,
) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::calc_production_successful_legacy(
        cx,
        _level_req,
        _skill_level,
        _stops_failing,
        _level_stop_fail,
    )
}
pub fn calc_production_successful_legacy_i32_i32_bool_i32_i32(
    cx: &Cx,
    _level_req: i32,
    _skill_level: i32,
    _stops_failing: bool,
    _level_stop_fail: i32,
    _min_fail_chance: i32,
) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::calc_production_successful_legacy_i32_i32_bool_i32_i32(
        cx,
        _level_req,
        _skill_level,
        _stops_failing,
        _level_stop_fail,
        _min_fail_chance,
    )
}
pub fn calculate_gem_drop(cx: &Cx, _player: Player) -> Result<i32> {
    crate::eng::api::util::rsc::formulae::calculate_gem_drop(cx, _player)
}
pub fn calculate_herb_drop(cx: &Cx) -> Result<i32> {
    crate::eng::api::util::rsc::formulae::calculate_herb_drop(cx)
}
pub fn chop_logs(cx: &Cx, _woodcutting_lvl: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::chop_logs(cx, _woodcutting_lvl)
}
pub fn crack_pot(cx: &Cx, _required_lvl: i32, _crafting_lvl: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::crack_pot(cx, _required_lvl, _crafting_lvl)
}
pub fn cut_cacti(cx: &Cx) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::cut_cacti(cx)
}
pub fn cut_web(cx: &Cx) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::cut_web(cx)
}
pub fn fail_calculation(cx: &Cx, _player: Player, _skill: i32, _req_level: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::fail_calculation(cx, _player, _skill, _req_level)
}
pub fn get_empty_jug(cx: &Cx, _full_jug: i32) -> Result<i32> {
    crate::eng::api::util::rsc::formulae::get_empty_jug(cx, _full_jug)
}
pub fn get_height(cx: &Cx, _location: Option<Point>) -> Result<i32> {
    crate::eng::api::util::rsc::formulae::get_height(cx, _location)
}
pub fn get_new_y(cx: &Cx, _current_y: i32, _up: bool) -> Result<i32> {
    crate::eng::api::util::rsc::formulae::get_new_y(cx, _current_y, _up)
}
pub fn get_repeat_times(cx: &Cx, _player: Player, _skill: i32) -> Result<i32> {
    crate::eng::api::util::rsc::formulae::get_repeat_times(cx, _player, _skill)
}
pub fn good_wine(cx: &Cx, _cooking_level: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::good_wine(cx, _cooking_level)
}
pub fn interp(cx: &Cx, _low: f64, _high: f64, _level: i32) -> Result<f64> {
    crate::eng::api::util::rsc::formulae::interp(cx, _low, _high, _level)
}
pub fn is_f2_p_location(cx: &Cx, _location: Point) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::is_f2_p_location(cx, _location)
}
pub fn is_general_meat(cx: &Cx, _item: Item) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::is_general_meat(cx, _item)
}
pub fn light_custom_logs(cx: &Cx, _def: Option<FiremakingDef>, _firemaking_lvl: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::light_custom_logs(cx, _def, _firemaking_lvl)
}
pub fn light_logs(cx: &Cx, _firemaking_lvl: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::light_logs(cx, _firemaking_lvl)
}
pub fn smash_gem(cx: &Cx, _gem_id: i32, _required_lvl: i32, _crafting_lvl: i32) -> Result<bool> {
    crate::eng::api::util::rsc::formulae::smash_gem(cx, _gem_id, _required_lvl, _crafting_lvl)
}
pub fn weighted_random_choice(cx: &Cx, _list: Arr<i32>, _weights: Arr<i32>) -> Result<i32> {
    crate::eng::api::util::rsc::formulae::weighted_random_choice(cx, _list, _weights)
}
