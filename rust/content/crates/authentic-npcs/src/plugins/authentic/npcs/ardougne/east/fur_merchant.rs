// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/east/FurMerchant.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FurMerchant {
    me: Weak<FurMerchant>,
    pub shop: Field<Shop>,
}
impl FurMerchant {
    pub fn new(cx: &Cx) -> Result<Rc<FurMerchant>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            15000,
            120,
            95,
            2,
            &[Item::new_i32_i32(cx, ItemId::FUR.id(), 3)?, Item::new_i32_i32(cx, ItemId::GREY_WOLF_FUR.id(), 3)?],
        )?;
        Ok(Rc::new_cyclic(|me| FurMerchant { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FurMerchant> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for FurMerchant {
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
impl OpNpcTrigger for FurMerchant {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for FurMerchant {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("furStolen"))?
                && ((player.get_world(cx)?.wall_time(cx)? / 1000)
                    < (player.get_cache(cx)?.get_long(cx, "furStolen")? + 1200))
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Do you really think I'm going to buy something",
                        "That you have just stolen from me",
                        "guards guards",
                    ],
                )
                .await?;
                let mut attacker: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::KNIGHT.id(), 5)?; // Knight first
                if attacker.is_none() {
                    attacker = ifnearvisnpc(cx, Some(player), NpcId::GUARD_ARDOUGNE.id(), 5)?; // Guard second
                }
                if attacker.is_some() {
                    nn(&attacker)?.set_chasing(cx, Some(player))?;
                }
            } else {
                npcsay(cx, Some(player), Some(n), &["would you like to do some fur trading?"]).await?;
                let menu: i32 =
                    multi_player_npc_bool_strs(cx, player, Some(n), false, &["yes please", "No thank you"]).await?;
                if menu == 0 {
                    say(cx, Some(player), Some(n), &["Yes please"]).await?;
                    player.set_accessing_shop(cx, Some(self.shop.get()))?;
                    action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                } else if menu == 1 {
                    say(cx, Some(player), Some(n), &["No thank you"]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FUR_TRADER.id());
    }
}
// WHEN STEALING AND CAUGHT BY A MERCHANT ("Hey thats mine");
// Delay player busy (3000); after stealing and Npc shout out to you.
