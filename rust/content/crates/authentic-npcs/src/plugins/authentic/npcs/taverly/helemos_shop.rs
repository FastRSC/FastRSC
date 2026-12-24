// Translated from fastrsc/content/plugins/authentic/npcs/taverly/HelemosShop.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct HelemosShop {
    me: Weak<HelemosShop>,
    pub shop: Field<Shop>,
}
impl HelemosShop {
    pub fn new(cx: &Cx) -> Result<Rc<HelemosShop>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop =
            Shop::new(cx, false, 60000, 100, 55, 3, &[Item::new_i32_i32(cx, ItemId::DRAGON_AXE.id(), 1)?])?;
        Ok(Rc::new_cyclic(|me| HelemosShop { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HelemosShop> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for HelemosShop {
    fn get_shops(&self, cx: &Cx, world: Option<World>) -> Result<Option<Arr<Option<Shop>>>> {
        return Ok(Some(arr![Some(self.shop.get()),]));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn get_shop(&self, cx: &Cx) -> Result<Option<Shop>> {
        return Ok(Some(self.shop.get()));
    }
}
impl OpNpcTrigger for HelemosShop {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for HelemosShop {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::HELEMOS.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Welcome to the hero's guild"]).await?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["So do you sell anything here?", "So what can I do here?"],
            )
            .await?;
            //do not send over
            if option == 0 {
                say(cx, Some(player), Some(n), &["So do you sell anything here?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Why yes we do run an exclusive shop for our members"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["so what can I do here?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Look around there are all sorts of things to keep our members entertained"],
                )
                .await?;
            }
            Ok(())
        })
    }
}
