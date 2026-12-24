// Translated from fastrsc/content/plugins/custom/misc/FiremakingCape.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FiremakingCape {
    me: Weak<FiremakingCape>,
}
impl FiremakingCape {
    pub fn new(cx: &Cx) -> Result<Rc<FiremakingCape>> {
        Ok(Rc::new_cyclic(|me| FiremakingCape { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FiremakingCape> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for FiremakingCape {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? != ItemId::FIREMAKING_CAPE.id())
                || (!fastrsc_java::string::equals_ignore_case(&command, "Combust"))
            {
                return Ok(());
            }
            if nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, player.get_location(cx)?)?.is_some() {
                player.player_server_message(cx, MessageType::QUEST, Some("You can't light a fire here"))?;
                return Ok(());
            }
            if formulae::get_height(cx, player.get_location(cx)?)? == 3 {
                rune_script::mes(
                    cx,
                    &["Without direct sunlight, your cape is unable to harness enough energy to start a fire"],
                )?;
                return Ok(());
            }
            thinkbubble(cx, Some(item))?;
            // Light fire
            rune_script::mes(cx, &["You concentrate the power of the sun to create a fire"])?;
            // Remove logs and add fire scenery.
            let duration: i32 = nn(&config(cx)?)?.scaled_game_ms(cx, 90000)? as i32;
            let fire: GameObject = GameObject::new(cx, player.get_world(cx)?, player.get_location(cx)?, 97, 0, 0)?;
            player.get_world(cx)?.register_game_object(cx, Some(fire))?;
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    SingleEvent::new_with(
                        cx,
                        player.get_world(cx)?,
                        None,
                        duration,
                        "Firecape Fire Removal",
                        Rc::new(FiremakingCapeAnon1 { outer: self.rc(), fire: fire.clone() }),
                    )?
                    .into(),
                ),
            )?;
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::FIREMAKING_CAPE.id());
    }
}
pub struct FiremakingCapeAnon1 {
    outer: Rc<FiremakingCape>,
    fire: GameObject,
}
impl SingleEventHooks for FiremakingCapeAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        this.get_world(cx)?.register_item(
            cx,
            GroundItem::new(
                cx,
                this.get_world(cx)?,
                ItemId::ASHES.id(),
                self.fire.get_x(cx)?,
                self.fire.get_y(cx)?,
                1,
                None,
            )?,
        )?;
        this.get_world(cx)?.unregister_game_object(cx, Some(self.fire))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.custom.misc.FiremakingCape$1"
    }
}
