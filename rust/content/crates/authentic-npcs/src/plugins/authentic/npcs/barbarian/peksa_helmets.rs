// Translated from fastrsc/content/plugins/authentic/npcs/barbarian/PeksaHelmets.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct PeksaHelmets {
    me: Weak<PeksaHelmets>,
    pub shop: Field<Shop>,
}
impl PeksaHelmets {
    pub fn new(cx: &Cx) -> Result<Rc<PeksaHelmets>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            25000,
            100,
            60,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::MEDIUM_BRONZE_HELMET.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::MEDIUM_IRON_HELMET.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::MEDIUM_STEEL_HELMET.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::MEDIUM_MITHRIL_HELMET.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::MEDIUM_ADAMANTITE_HELMET.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::LARGE_BRONZE_HELMET.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::LARGE_IRON_HELMET.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::LARGE_STEEL_HELMET.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::LARGE_MITHRIL_HELMET.id(), 1)?,
                Item::new_i32_i32(cx, ItemId::LARGE_ADAMANTITE_HELMET.id(), 1)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| PeksaHelmets { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PeksaHelmets> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for PeksaHelmets {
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
impl OpNpcTrigger for PeksaHelmets {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for PeksaHelmets {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::PEKSA.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Are you interested in buying or selling a helmet?"]).await?;
            let option: i32 = multi(cx, player, Some(n), &["I could be, yes", "No, I'll pass on that"]).await?;
            if option == 0 {
                npcsay(cx, Some(player), Some(n), &["Well look at all these great helmets!"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                npcsay(cx, Some(player), Some(n), &["Well come back if you change your mind"]).await?;
            }
            Ok(())
        })
    }
}
