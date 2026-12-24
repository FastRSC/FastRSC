// Translated from fastrsc/content/plugins/authentic/npcs/lumbridge/BobsAxes.java by tools/content-tools (RustPort); not edited by hand.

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
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_npc_trigger::OpNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BobsAxes {
    me: Weak<BobsAxes>,
    pub shop: Field<Shop>,
}
impl BobsAxes {
    pub fn new(cx: &Cx) -> Result<Rc<BobsAxes>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            15000,
            100,
            60,
            2,
            &[
                Item::new_i32_i32(cx, ItemId::BRONZE_PICKAXE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::BRONZE_AXE.id(), 10)?,
                Item::new_i32_i32(cx, ItemId::IRON_AXE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::STEEL_AXE.id(), 3)?,
                Item::new_i32_i32(cx, ItemId::IRON_BATTLE_AXE.id(), 5)?,
                Item::new_i32_i32(cx, ItemId::STEEL_BATTLE_AXE.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::MITHRIL_BATTLE_AXE.id(), 1)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| BobsAxes { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BobsAxes> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for BobsAxes {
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
impl OpNpcTrigger for BobsAxes {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for BobsAxes {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::BOB.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::npcsay(cx, &["Hello. How can I help you?"]).await?;
            let options: List<String> = List::new();
            options.add("Give me a quest!".to_string());
            options.add("Have you anything to sell?".to_string());
            if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                options.add("Give me a cape like yours!".to_string());
            }
            let option: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
            'sw1: {
                match option {
                    0 => {
                        rune_script::npcsay(cx, &["Get yer own!"]).await?;
                    }
                    1 => {
                        rune_script::npcsay(cx, &["Yes, I buy and sell axes, take your pick! (or axe)"]).await?;
                        player.set_accessing_shop(cx, Some(self.shop.get()))?;
                        action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
                    }
                    2 => {
                        if !nn(&config(cx)?)?.want_custom_sprites(cx)? {
                            break 'sw1;
                        }
                        rune_script::npcsay(cx, &["Get yer own!"]).await?;
                        if player.get_skills(cx)?.get_max_stat(cx, skill::woodcutting(cx)?.id(cx)?)? >= 99 {
                            rune_script::say(cx, &["I'm trying to!"]).await?;
                            rune_script::npcsay(
                                cx,
                                &["Oh", "Well it'll cost ya 99,000 coins", "Nothing is free after all"],
                            )
                            .await?;
                            if rune_script::multi(cx, &["Alright", "No way"]).await? == 0 {
                                rune_script::mes(cx, &["Bob holds out his hand for the coins"])?;
                                rune_script::delay(cx, 3).await?;
                                if rune_script::ifheld(cx, ItemId::COINS.id(), 99000)? {
                                    rune_script::remove(cx, ItemId::COINS.id(), 99000)?;
                                    rune_script::mes(cx, &["You hand Bob the coins"])?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::mes(cx, &["Bob hands you a woodcutting cape"])?;
                                    rune_script::give(cx, ItemId::WOODCUTTING_CAPE.id(), 1)?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::npcsay(
                                        cx,
                                        &[
                                            "Oh yeah",
                                            "I guess I should tell ya what it does",
                                            "This cape'll help you woodcut better",
                                            "You'll be able to get more logs from trees",
                                        ],
                                    )
                                    .await?;
                                } else {
                                    rune_script::npcsay(cx, &["Well?"]).await?;
                                    rune_script::say(cx, &["Uh, it looks like I don't actually have the money"])
                                        .await?;
                                    rune_script::npcsay(
                                        cx,
                                        &["What are ya tryin' to do, con me?", "Come back when you've got the coins"],
                                    )
                                    .await?;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
