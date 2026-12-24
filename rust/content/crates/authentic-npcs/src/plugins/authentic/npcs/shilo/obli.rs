// Translated from fastrsc/content/plugins/authentic/npcs/shilo/Obli.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct Obli {
    me: Weak<Obli>,
    pub shop: Field<Shop>,
}
impl Obli {
    pub fn new(cx: &Cx) -> Result<Rc<Obli>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            true,
            15000,
            150,
            50,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::TINDERBOX.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::EMPTY_VIAL.id(), 20)?,
                Item::new_i32_i32(cx, ItemId::PESTLE_AND_MORTAR.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::POT.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_AXE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_PICKAXE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::IRON_AXE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::LEATHER_ARMOUR.id(), 12)?,
                Item::new_i32_i32(cx, ItemId::LEATHER_GLOVES.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::BOOTS.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::COOKEDMEAT.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BREAD.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_BAR.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::SPADE.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::UNLIT_CANDLE.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::UNLIT_TORCH.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::CHISEL.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::HAMMER.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::PAPYRUS.id(), 50)?,
                Item::new_i32_i32(cx, ItemId::A_LUMP_OF_CHARCOAL.id(), 50)?,
                Item::new_i32_i32(cx, ItemId::SLEEPING_BAG.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::MACHETTE.id(), 50)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| Obli { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Obli> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for Obli {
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
impl OpNpcTrigger for Obli {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for Obli {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::OBLI.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Welcome to Obli's General Store Bwana!", "Would you like to see my items?"],
                )
                .await?;
                let menu: i32 = multi(cx, player, Some(n), &["Yes please!", "No, but thanks for the offer."]).await?;
                if menu == 0 {
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["That's fine and thanks for your interest."]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::OBLI.id());
    }
}
