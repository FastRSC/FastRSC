// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/east/BakerMerchant.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BakerMerchant {
    me: Weak<BakerMerchant>,
    pub shop: Field<Shop>,
}
impl BakerMerchant {
    pub fn new(cx: &Cx) -> Result<Rc<BakerMerchant>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            15000,
            100,
            80,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::BREAD.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::CAKE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::CHOCOLATE_SLICE.id(), 8)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| BakerMerchant { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BakerMerchant> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for BakerMerchant {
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
impl OpNpcTrigger for BakerMerchant {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for BakerMerchant {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    Some(player.get_text(cx, "BakerMerchantGoodDay")?),
                    Some("Would you like ze nice freshly baked bread".to_string()),
                    Some("Or perhaps a nice piece of cake".to_string()),
                ],
            )
            .await?;
            let menu: i32 = multi(cx, player, Some(n), &["Lets see what you have", "No thankyou"]).await?;
            if menu == 0 {
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BAKER.id());
    }
}
// WHEN STEALING AND CAUGHT BY A MERCHANT ("Hey thats mine");
// Delay player busy (3000); after stealing and Npc shout out to you.
