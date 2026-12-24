// Translated from fastrsc/content/plugins/authentic/npcs/hemenster/FishingGuildShop.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct FishingGuildShop {
    me: Weak<FishingGuildShop>,
    pub shop: Field<Shop>,
}
impl FishingGuildShop {
    pub fn new(cx: &Cx) -> Result<Rc<FishingGuildShop>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            15000,
            100,
            70,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::FISHING_BAIT.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::FEATHER.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::RAW_COD.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_MACKEREL.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_BASS.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_TUNA.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_LOBSTER.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_SWORDFISH.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::COD.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::MACKEREL.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::BASS.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::TUNA.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::LOBSTER.id(), 0)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| FishingGuildShop { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FishingGuildShop> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for FishingGuildShop {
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
impl OpNpcTrigger for FishingGuildShop {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for FishingGuildShop {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SHOPKEEPER_FISHING_GUILD.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Would you like to buy some fishing equipment", "Or sell some fish"])
                .await?;
            let option: i32 = multi(cx, player, Some(n), &["Yes please", "No thankyou"]).await?;
            if option == 0 {
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            }
            Ok(())
        })
    }
}
