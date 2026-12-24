use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.update.HpUpdate`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HpUpdate(pub Handle);
handle!(HpUpdate);
impl HpUpdate {
    pub fn new(cx: &Cx, _player: Player, _damage: i32) -> Result<HpUpdate> {
        crate::eng::api::model::entity::update::hp_update::hp_update_new(cx, _player, _damage)
    }
}
