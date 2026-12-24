// Translated from fastrsc/content/plugins/authentic/npcs/falador/FlynnMaces.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FlynnMaces {
    me: Weak<FlynnMaces>,
    pub shop: Field<Shop>,
}
impl FlynnMaces {
    pub fn new(cx: &Cx) -> Result<Rc<FlynnMaces>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            25000,
            100,
            60,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::BRONZE_MACE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::IRON_MACE.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::STEEL_MACE.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_MACE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_MACE.id(), 2)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| FlynnMaces { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FlynnMaces> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for FlynnMaces {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for FlynnMaces {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for FlynnMaces {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FLYNN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Hello do you want to buy or sell any maces?"]).await?;
            let opt: i32 =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &["No thanks", "Well I'll have a look anyway"])
                    .await?;
            //do not send over
            if opt == 0 {
                say(cx, Some(player), Some(n), &["no thanks"]).await?;
            } else if opt == 1 {
                say(cx, Some(player), Some(n), &["Well I'll have a look anyway"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            }
            Ok(())
        })
    }
}
