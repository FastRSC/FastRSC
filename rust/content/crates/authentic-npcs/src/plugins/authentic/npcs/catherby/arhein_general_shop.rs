// Translated from fastrsc/content/plugins/authentic/npcs/catherby/ArheinGeneralShop.java by tools/content-tools (RustPort); not edited by hand.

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
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ArheinGeneralShop {
    me: Weak<ArheinGeneralShop>,
    pub shop: Field<Shop>,
}
impl ArheinGeneralShop {
    pub fn new(cx: &Cx) -> Result<Rc<ArheinGeneralShop>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            true,
            15000,
            130,
            40,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::BUCKET.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_PICKAXE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::BOWL.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::CAKE_TIN.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::TINDERBOX.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::CHISEL.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::HAMMER.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::ROPE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::POT.id(), 2)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| ArheinGeneralShop { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ArheinGeneralShop> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn ship_branch_dialogue(&self, cx: &Cx, player: Player, n: Npc, mut option: i32) -> Result<()> {
        if option == 0 {
            say(cx, Some(player), Some(n), &["Do you deliver to the fort just down the coast?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Yes I do have orders to deliver there from time to time",
                    "I think I may have some bits and pieces for them",
                    "when I leave here next actually",
                ],
            )
            .await?;
            option = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Can you drop me off on the way down please", "Aren't you worried about supplying evil knights?"],
            )
            .await?;
            //do not send over
            if option == 0 {
                say(cx, Some(player), Some(n), &["can you drop me off on the way down please"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I don't think Sir Mordred would like that",
                        "He wants as few outsiders visiting as possible",
                        "I wouldn't want to lose his buisness",
                    ],
                )
                .await?;
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["Aren't you worried about supplying evil knights"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hey you gotta take business where you can find it these days",
                        "Besides if I didn't supply them, someone else would",
                    ],
                )
                .await?;
            }
        } else if option == 1 {
            say(cx, Some(player), Some(n), &["Where do you deliver to?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Oh various places up and down the coast", "Mostly Karamja and Port Sarim"],
            )
            .await?;
            option = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["I don't suppose I could get a lift anywhere?", "Well good luck with your buisness"],
            )
            .await?;
            //do not send over
            if option == 0 {
                say(cx, Some(player), Some(n), &["I don't suppose I could get a lift anywhere?"]).await?;
                npcsay(cx, Some(player), Some(n), &["I'm not quite ready to sail yet"]).await?;
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["Well good luck with your business"]).await?;
            }
        } else if option == 2 {
            say(cx, Some(player), Some(n), &["Are you rich then?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Business is going reasonably well",
                    "I wouldn't say I was the richest of merchants ever",
                    "But I'm doing reasonably well",
                ],
            )
            .await?;
        }
        Ok(())
    }
}
impl AbstractShop for ArheinGeneralShop {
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
impl OpNpcTrigger for ArheinGeneralShop {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for ArheinGeneralShop {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::ARHEIN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Hello would you like to trade"]).await?;
            let mut option: i32 = multi(cx, player, Some(n), &["Yes ok", "No thankyou", "Is that your ship?"]).await?;
            if option == 0 {
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 2 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes I use it to make deliver my goods up and down the coast",
                        "These crates here are all ready for my next trip",
                    ],
                )
                .await?;
                let mut menu_options: Arr<Option<String>> =
                    arr![Some("Where do you deliver too?".to_string()), Some("Are you rich then?".to_string()),];
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL)? == 2 {
                    menu_options = arr![
                        Some("Do you deliver to the fort just down the coast?".to_string()),
                        Some("Where do you deliver too?".to_string()),
                        Some("Are you rich then?".to_string()),
                    ];
                    option = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu_options.to_vec()).await?;
                    self.ship_branch_dialogue(cx, player, n, option).await?;
                } else {
                    option = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu_options.to_vec()).await?;
                    if option >= 0 {
                        self.ship_branch_dialogue(cx, player, n, option + 1).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
