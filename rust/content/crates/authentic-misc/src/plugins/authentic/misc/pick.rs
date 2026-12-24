// Translated from fastrsc/content/plugins/authentic/misc/Pick.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Pick {
    me: Weak<Pick>,
}
impl Pick {
    pub fn new(cx: &Cx) -> Result<Rc<Pick>> {
        Ok(Rc::new_cyclic(|me| Pick { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Pick> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_crop_pickup(&self, cx: &Cx, player: Player, obj_id: i32, pick_message: String) -> Result<()> {
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = player.get_carried_items(cx)?.get_inventory(cx)?.get_free_slots(cx)?;
        }
        startbatch(cx, repeat)?;
        self.batch_crop_pickup(cx, player, obj_id, pick_message.clone()).await?;
        Ok(())
    }
    pub async fn batch_crop_pickup(&self, cx: &Cx, player: Player, obj_id: i32, pick_message: String) -> Result<()> {
        player.player_server_message(cx, MessageType::QUEST, Some(&pick_message))?;
        give(cx, Some(player), obj_id, 1)?;
        player.play_sound(cx, "potato")?;
        if player.get_carried_items(cx)?.get_inventory(cx)?.full(cx)? {
            return Ok(());
        }
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_crop_pickup(cx, player, obj_id, pick_message.clone())).await?;
        }
        Ok(())
    }
}
impl OpLocTrigger for Pick {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((command == "pick") || (obj.get_id(cx)? == 313));
        /* Flax */
    }
    fn on_op_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        object: GameObject,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match object.get_id(cx)? {
                72 => {
                    // Wheat
                    self.handle_crop_pickup(cx, player, ItemId::GRAIN.id(), "You get some grain".to_string()).await?;
                }
                191 => {
                    // Potatos
                    self.handle_crop_pickup(cx, player, ItemId::POTATO.id(), "You pick a potato".to_string()).await?;
                }
                313 => {
                    // Flax
                    self.handle_crop_pickup(cx, player, ItemId::FLAX.id(), "You uproot a flax plant".to_string())
                        .await?;
                }
                _ => {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
