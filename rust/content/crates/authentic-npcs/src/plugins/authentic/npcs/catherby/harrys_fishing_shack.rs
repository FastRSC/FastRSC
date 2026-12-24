// Translated from fastrsc/content/plugins/authentic/npcs/catherby/HarrysFishingShack.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct HarrysFishingShack {
    me: Weak<HarrysFishingShack>,
    pub shop: Field<Shop>,
}
impl HarrysFishingShack {
    pub fn new(cx: &Cx) -> Result<Rc<HarrysFishingShack>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            3000,
            100,
            70,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::NET.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::FISHING_ROD.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::HARPOON.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::LOBSTER_POT.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::FISHING_BAIT.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::BIG_NET.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::RAW_SHRIMP.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_SARDINE.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_HERRING.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_MACKEREL.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_COD.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_ANCHOVIES.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_TUNA.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_LOBSTER.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_BASS.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_SWORDFISH.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_SHARK.id(), 0)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| HarrysFishingShack { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HarrysFishingShack> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for HarrysFishingShack {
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
impl OpNpcTrigger for HarrysFishingShack {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for HarrysFishingShack {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::HARRY.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Welcome you can buy fishing equipment at my store", "We'll also buy fish that you catch off you"],
            )
            .await?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Let's see what you've got then", "Sorry, I'm not interested"],
            )
            .await?;
            if option == 0 {
                say(cx, Some(player), Some(n), &["Let's see what you've got then"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["Sorry,I'm not interested"]).await?;
            }
            Ok(())
        })
    }
}
