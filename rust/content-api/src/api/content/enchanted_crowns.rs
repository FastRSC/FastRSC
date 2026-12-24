use crate::api::constants::item_id::ItemId;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.EnchantedCrowns`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct EnchantedCrowns(pub Handle);
handle!(EnchantedCrowns);
pub const ARTISAN_CROWN_USES: i32 = 15;
pub const DEW_CROWN_USES: i32 = 30;
pub const HERBALIST_CROWN_USES: i32 = 5;
pub const ITEMS_CROWN_USES: i32 = 10;
pub const MIMICRY_CROWN_USES: i32 = 20;
pub const OCCULT_CROWN_USES: i32 = 5;
pub fn should_activate(cx: &Cx, _player: Player, _crown: ItemId) -> Result<bool> {
    crate::eng::api::content::enchanted_crowns::should_activate(cx, _player, _crown)
}
pub fn use_charge(cx: &Cx, _player: Player, _crown: ItemId) -> Result<()> {
    crate::eng::api::content::enchanted_crowns::use_charge(cx, _player, _crown)
}
