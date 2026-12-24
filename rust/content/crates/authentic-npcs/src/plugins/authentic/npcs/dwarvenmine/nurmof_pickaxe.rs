// Translated from fastrsc/content/plugins/authentic/npcs/dwarvenmine/NurmofPickaxe.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct NurmofPickaxe {
    me: Weak<NurmofPickaxe>,
    pub shop: Field<Shop>,
}
impl NurmofPickaxe {
    pub fn new(cx: &Cx) -> Result<Rc<NurmofPickaxe>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            25000,
            100,
            60,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::BRONZE_PICKAXE.id(), 6)?,
                Item::new_i32_i32(cx, ItemId::IRON_PICKAXE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::STEEL_PICKAXE.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_PICKAXE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::ADAMANTITE_PICKAXE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::RUNE_PICKAXE.id(), 1)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| NurmofPickaxe { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<NurmofPickaxe> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for NurmofPickaxe {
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
impl OpNpcTrigger for NurmofPickaxe {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for NurmofPickaxe {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::NURMOF.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["greetings welcome to my pickaxe shop", "Do you want to buy my premium quality pickaxes"],
            )
            .await?;
            let options: List<String> = List::new();
            options.add("Yes please".to_string());
            options.add("No thankyou".to_string());
            options.add("Are your pickaxes better than other pickaxes then?".to_string());
            if nn(&config(cx)?)?.want_custom_quests(cx)?
                && (get_max_level(cx, Some(player), skill::mining(cx)?.id(cx)?)? >= 99)
            {
                options.add("Mining Skillcape".to_string());
            }
            let option: i32 =
                multi_player_npc_bool_strs(cx, player, Some(n), false, &options.to_array().to_vec()).await?; //do not send over
            if option == 0 {
                say(cx, Some(player), Some(n), &["Yes please"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["No thankyou\""]).await?;
            } else if option == 2 {
                say(cx, Some(player), Some(n), &["Are your pickaxes better than other pickaxes then?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Of course they are",
                        "My pickaxes are made of higher grade metal than your ordinary bronze pickaxes",
                        "Allowing you to have multiple swings at a rock until you get the ore from it",
                    ],
                )
                .await?;
            } else if nn(&config(cx)?)?.want_custom_sprites(cx)? && (option == 3) {
                if get_max_level(cx, Some(player), skill::mining(cx)?.id(cx)?)? >= 99 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "it's clear you are a miner",
                            "i can offer you cape",
                            "made for those who excel in the skill",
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
                                give(cx, Some(player), ItemId::MINING_CAPE.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "wearing this cape while mining",
                                        "will sometimes let you find more ore",
                                        "wear it with pride",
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
