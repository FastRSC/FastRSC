use crate::api::model::entity::update::chat_message::ChatMessage;
use crate::api::model::entity::update::damage::Damage;
use crate::api::model::entity::update::hp_update::HpUpdate;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.update.UpdateFlags`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct UpdateFlags(pub Handle);
handle!(UpdateFlags);
impl UpdateFlags {
    pub fn set_appearance_changed(self, cx: &Cx, _b: bool) -> Result<()> {
        crate::eng::api::model::entity::update::update_flags::update_flags_set_appearance_changed(cx, self, _b)
    }
    pub fn set_chat_message(self, cx: &Cx, _message: Option<ChatMessage>) -> Result<()> {
        crate::eng::api::model::entity::update::update_flags::update_flags_set_chat_message(cx, self, _message)
    }
    pub fn set_damage(self, cx: &Cx, _damage: Damage) -> Result<()> {
        crate::eng::api::model::entity::update::update_flags::update_flags_set_damage(cx, self, _damage)
    }
    pub fn set_hp_update(self, cx: &Cx, _update: HpUpdate) -> Result<()> {
        crate::eng::api::model::entity::update::update_flags::update_flags_set_hp_update(cx, self, _update)
    }
}
