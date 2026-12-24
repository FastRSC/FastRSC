// Translated from fastrsc/content/plugins/authentic/npcs/catherby/HicktonArcheryShop.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct HicktonArcheryShop {
    me: Weak<HicktonArcheryShop>,
    pub shop: Field<Shop>,
}
impl HicktonArcheryShop {
    pub fn new(cx: &Cx) -> Result<Rc<HicktonArcheryShop>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            10000,
            100,
            80,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::CROSSBOW_BOLTS.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_ARROWS.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::IRON_ARROWS.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::STEEL_ARROWS.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_ARROWS.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_ARROWS.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RUNE_ARROWS.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_ARROW_HEADS.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::IRON_ARROW_HEADS.id(), 180)?,
                Item::new_i32_i32(cx, ItemId::STEEL_ARROW_HEADS.id(), 160)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_ARROW_HEADS.id(), 140)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_ARROW_HEADS.id(), 120)?,
                Item::new_i32_i32(cx, ItemId::RUNE_ARROW_HEADS.id(), 100)?,
                Item::new_i32_i32(cx, ItemId::SHORTBOW.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::LONGBOW.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::CROSSBOW.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::OAK_SHORTBOW.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::OAK_LONGBOW.id(), 4)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| HicktonArcheryShop { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<HicktonArcheryShop> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for HicktonArcheryShop {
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
impl OpNpcTrigger for HicktonArcheryShop {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for HicktonArcheryShop {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::HICKTON.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Welcome to Hickton's Archery Store", "Do you want to see my wares?"])
                .await?;
            let choices: List<String> = List::new();
            choices.add("Yes please".to_string());
            choices.add("No, I prefer to bash things close up".to_string());
            if nn(&config(cx)?)?.want_custom_quests(cx)?
                && (get_max_level(cx, Some(player), skill::fletching(cx)?.id(cx)?)? >= 99)
            {
                choices.add("Fletching Skillcape".to_string());
            }
            let option: i32 =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &choices.to_array().to_vec()).await?; //do not send over
            if option == 0 {
                say(cx, Some(player), Some(n), &["Yes Please"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["No, I prefer to bash things close up"]).await?;
            } else if option == 2 {
                if nn(&config(cx)?)?.want_custom_sprites(cx)?
                    && (get_max_level(cx, Some(player), skill::fletching(cx)?.id(cx)?)? >= 99)
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I see you've carved your way to the top",
                            "i can offer you a cape",
                            "made for those who excel in fletching",
                            "the cost is 99,000 coins",
                        ],
                    )
                    .await?;
                    let choice2: i32 =
                        multi_player_npc_bool_strs(cx, player, Some(n), true, &["I'll buy one", "Not at the moment"])
                            .await?;
                    if choice2 == 0 {
                        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COINS.id())?
                            >= 99000
                        {
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 99000)?))?
                                > ((-1) as i64)
                            {
                                give(cx, Some(player), ItemId::FLETCHING_CAPE.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "while wearing this cape",
                                        "fletching arrows, bolts and darts",
                                        "may give you extras",
                                    ],
                                )
                                .await?;
                            }
                        } else {
                            npcsay(cx, Some(player), Some(n), &["come back with the money anytime"]).await?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
