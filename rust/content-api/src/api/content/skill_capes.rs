use crate::api::constants::item_id::ItemId;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.SkillCapes`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SkillCapes(pub Handle);
handle!(SkillCapes);
pub fn should_activate(cx: &Cx, _player: Player, _cape: ItemId) -> Result<bool> {
    crate::eng::api::content::skill_capes::should_activate(cx, _player, _cape)
}
pub fn should_activate_int(cx: &Cx, _player: Player, _cape: ItemId) -> Result<i32> {
    crate::eng::api::content::skill_capes::should_activate_int(cx, _player, _cape)
}
pub fn should_activate_player_item_id_bool(cx: &Cx, _player: Player, _cape: ItemId, _parameter: bool) -> Result<bool> {
    crate::eng::api::content::skill_capes::should_activate_player_item_id_bool(cx, _player, _cape, _parameter)
}
