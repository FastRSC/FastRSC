// Translated from fastrsc/content/plugins/authentic/npcs/varrock/LowesArchery.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct LowesArchery {
    me: Weak<LowesArchery>,
    pub shop: Field<Shop>,
}
impl LowesArchery {
    pub fn new(cx: &Cx) -> Result<Rc<LowesArchery>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop = Shop::new(
            cx,
            false,
            3000,
            100,
            55,
            1,
            &[
                Item::new_i32_i32(cx, ItemId::BRONZE_ARROWS.id(), 200)?,
                Item::new_i32_i32(cx, ItemId::CROSSBOW_BOLTS.id(), 150)?,
                Item::new_i32_i32(cx, ItemId::SHORTBOW.id(), 4)?,
                Item::new_i32_i32(cx, ItemId::LONGBOW.id(), 2)?,
                Item::new_i32_i32(cx, ItemId::CROSSBOW.id(), 2)?,
            ],
        )?;
        Ok(Rc::new_cyclic(|me| LowesArchery { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LowesArchery> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for LowesArchery {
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
impl OpNpcTrigger for LowesArchery {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for LowesArchery {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((!player.get_config(cx)?.want_openpk_points(cx)?) && (npc.get_id(cx)? == NpcId::LOWE.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::npcsay(cx, &["Welcome to Lowe's Archery Store", "Do you want to see my wares?"]).await?;
            let options: List<String> = List::new();
            options.add("Yes please".to_string());
            options.add("No, I prefer to bash things close up".to_string());
            if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                options.add("I'd actually like to see what you're ware-ing!".to_string());
            }
            let option: i32 = rune_script::multi_bool_strs(cx, false, &options.to_array().to_vec()).await?;
            if option == 0 {
                rune_script::say(cx, &["Yes Please"]).await?;
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if option == 1 {
                rune_script::say(cx, &["No, I prefer to bash things close up"]).await?;
            } else if nn(&config(cx)?)?.want_custom_sprites(cx)? && (option == 2) {
                rune_script::say(cx, &["I'd actually like to see what you're ware-ing!"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "Haha good one",
                        "This is my Ranged cape",
                        "I've seen other skilled individuals with similar-looking capes",
                        "So I thought I'd make one to show off what I'm good at!",
                    ],
                )
                .await?;
                if player.get_skills(cx)?.get_max_stat(cx, skill::ranged(cx)?.id(cx)?)? >= 99 {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Hey, it looks like you're actually pretty good at archery yourself",
                            "I can make you a cape like this one if you'd like",
                            "It'd only cost 99,000 coins for materials and labor",
                            "You aren't just buying the cape either...",
                            "...this cape actually helps improve your archery.",
                            "It can help you shoot two arrows at once!",
                        ],
                    )
                    .await?;
                    if rune_script::multi(cx, &["Wow I'd love one", "I think I'm alright, thankyou"]).await? == 0 {
                        if rune_script::ifheld(cx, ItemId::COINS.id(), 99000)? {
                            rune_script::remove(cx, ItemId::COINS.id(), 99000)?;
                            rune_script::mes(cx, &["You exchange 99,000 coins for a Ranged cape"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::give(cx, ItemId::RANGED_CAPE.id(), 1)?;
                            rune_script::npcsay(cx, &["I wish you well, adventurer!"]).await?;
                        } else {
                            rune_script::say(cx, &["But I don't have the money right now"]).await?;
                            rune_script::npcsay(
                                cx,
                                &["Well, if you manage to scrape together the change I'll be here"],
                            )
                            .await?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
