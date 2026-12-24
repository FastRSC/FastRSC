// Translated from fastrsc/content/plugins/authentic/npcs/portsarim/GerrantsFishingGear.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::shop::Shop;
use fastrsc_content_api::api::model::world::world::World;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::abstract_shop::AbstractShop;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GerrantsFishingGear {
    me: Weak<GerrantsFishingGear>,
    pub shop: Field<Shop>,
}
impl GerrantsFishingGear {
    pub fn new(cx: &Cx) -> Result<Rc<GerrantsFishingGear>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            12000,
            100,
            70,
            3,
            &[
                Item::new_i32_i32(cx, ItemId::NET.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::FISHING_ROD.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::FLY_FISHING_ROD.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::HARPOON.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::LOBSTER_POT.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::FISHING_BAIT.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::FEATHER.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::RAW_SHRIMP.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_SARDINE.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_HERRING.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_ANCHOVIES.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_TROUT.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_PIKE.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_SALMON.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_TUNA.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_LOBSTER.id(), 0)?,
                Item::new_i32_i32(cx, ItemId::RAW_SWORDFISH.id(), 0)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| GerrantsFishingGear { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GerrantsFishingGear> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for GerrantsFishingGear {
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
impl OpNpcTrigger for GerrantsFishingGear {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for GerrantsFishingGear {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GERRANT.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Welcome you can buy any fishing equipment at my store", "We'll also buy anything you catch off you"],
            )
            .await?;
            let mut options: Arr<Option<String>>;
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)? >= 1)
                && player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)?
            {
                options = arr![
                    Some("Let's see what you've got then".to_string()),
                    Some("Sorry, I'm not interested".to_string()),
                    Some("I want to find out how to catch a lava eel".to_string()),
                ];
            } else {
                options = arr![
                    Some("Let's see what you've got then".to_string()),
                    Some("Sorry, I'm not interested".to_string()),
                ];
            }
            let option: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &options.to_vec()).await?;
            if option == 0 {
                say(cx, Some(player), Some(n), &["Let's see what you've got then"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                say(cx, Some(player), Some(n), &["Sorry,I'm not interested"]).await?;
            } else if option == 2 {
                say(cx, Some(player), Some(n), &["I want to find out how to catch a lava eel"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Lava eels eh?",
                        "That's a tricky one that is",
                        "I wouldn't even know where find them myself",
                        "Probably in some lava somewhere",
                        "You'll also need a lava proof fishing line",
                        "The method for this would be take an ordinary fishing rod",
                        "And cover it with fire proof blamish oil",
                    ],
                )
                .await?;
                // check no Blaimish snail slime, oil and rod to re-issue
                if ((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLAMISH_SNAIL_SLIME.id(), None)?)
                    && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLAMISH_OIL.id(), None)?))
                    && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OILY_FISHING_ROD.id(), None)?)
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Now I may have a jar of Blamish snail slime", "I wonder where I put it"],
                    )
                    .await?;
                    player.message(cx, Some("Gerrant searches about a bit"))?;
                    npcsay(cx, Some(player), Some(n), &["Aha here it is"]).await?;
                    player.message(cx, Some("Gerrant passes you a small jar"))?;
                    give(cx, Some(player), ItemId::BLAMISH_SNAIL_SLIME.id(), 1)?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["You'll need to mix this with some of the Harralander herb and water"],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
