// Translated from fastrsc/content/plugins/authentic/misc/MagicGuildPortals.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MagicGuildPortals {
    me: Weak<MagicGuildPortals>,
}
impl MagicGuildPortals {
    pub const MAGIC_PORTALS: &'static [i32] = &[147, 148, 149];
    pub fn new(cx: &Cx) -> Result<Rc<MagicGuildPortals>> {
        Ok(Rc::new_cyclic(|me| MagicGuildPortals { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MagicGuildPortals> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpBoundTrigger for MagicGuildPortals {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(in_array(cx, obj.get_id(cx)?, Some(Arr::of(MagicGuildPortals::MAGIC_PORTALS)))?);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(MagicGuildPortals::MAGIC_PORTALS)))? {
                player.player_server_message(cx, MessageType::QUEST, Some("you enter the magic portal"))?;
                if obj.get_id(cx)? == Arr::of(MagicGuildPortals::MAGIC_PORTALS).get(0)? {
                    player.teleport(cx, 212, 695)?;
                } else if obj.get_id(cx)? == Arr::of(MagicGuildPortals::MAGIC_PORTALS).get(1)? {
                    player.teleport(cx, 511, 1452)?;
                } else if obj.get_id(cx)? == Arr::of(MagicGuildPortals::MAGIC_PORTALS).get(2)? {
                    player.teleport(cx, 362, 1515)?;
                }
                delay_none(cx).await?;
                display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, false)?;
            }
            Ok(())
        })
    }
}
