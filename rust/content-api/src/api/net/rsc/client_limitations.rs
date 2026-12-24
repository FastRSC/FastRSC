#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.net.rsc.ClientLimitations`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ClientLimitations(pub Handle);
handle!(ClientLimitations);
impl ClientLimitations {
    pub fn max_animation_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_max_animation_id(cx, self)
    }
    pub fn max_boundary_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_max_boundary_id(cx, self)
    }
    pub fn max_dialogue_options(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_max_dialogue_options(cx, self)
    }
    pub fn max_item_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_max_item_id(cx, self)
    }
    pub fn max_npc_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_max_npc_id(cx, self)
    }
    pub fn max_scenery_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_max_scenery_id(cx, self)
    }
    pub fn supports_click_fish(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_supports_click_fish(cx, self)
    }
    pub fn supports_click_mine(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_supports_click_mine(cx, self)
    }
    pub fn supports_click_woodcut(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_supports_click_woodcut(cx, self)
    }
    pub fn supports_item_bank(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_supports_item_bank(cx, self)
    }
    pub fn supports_message_box(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_supports_message_box(cx, self)
    }
    pub fn supports_skill_update(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_supports_skill_update(cx, self)
    }
    pub fn supports_typed_pickaxes(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_supports_typed_pickaxes(cx, self)
    }
    pub fn to_string(self, cx: &Cx) -> Result<String> {
        crate::eng::api::net::rsc::client_limitations::client_limitations_to_string(cx, self)
    }
}
