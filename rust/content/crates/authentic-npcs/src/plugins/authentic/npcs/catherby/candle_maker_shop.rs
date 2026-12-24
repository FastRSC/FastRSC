// Translated from fastrsc/content/plugins/authentic/npcs/catherby/CandleMakerShop.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct CandleMakerShop {
    me: Weak<CandleMakerShop>,
    pub shop: Field<Shop>,
}
impl CandleMakerShop {
    pub fn new(cx: &Cx) -> Result<Rc<CandleMakerShop>> {
        #[allow(unused_mut)]
        let mut this_shop: Shop =
            Shop::new(cx, false, 1000, 100, 80, 2, &[Item::new_i32_i32(cx, ItemId::UNLIT_CANDLE.id(), 10)?])?;
        Ok(Rc::new_cyclic(|me| CandleMakerShop { me: me.clone(), shop: Field::new(this_shop) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CandleMakerShop> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl AbstractShop for CandleMakerShop {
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
impl OpNpcTrigger for CandleMakerShop {
    fn on_op_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(fastrsc_content_api::api::plugins::abstract_shop::on_op_npc(self, cx, player, n, command))
    }
    fn block_op_npc(&self, cx: &Cx, player: Player, n: Npc, command: String) -> Result<bool> {
        fastrsc_content_api::api::plugins::abstract_shop::block_op_npc(self, cx, player, n, command)
    }
}
impl TalkNpcTrigger for CandleMakerShop {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::CANDLEMAKER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("candlemaker"))? {
                rune_script::npcsay(cx, &["Have you got any wax yet?"]).await?;
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::WAX_BUCKET.id())? {
                    rune_script::say(cx, &["Yes I have some now"]).await?;
                    // The wax may be gone by the end of the line, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WAX_BUCKET.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.message(cx, Some("You exchange the wax with the candle maker for a black candle"))?;
                    rune_script::give(cx, ItemId::UNLIT_BLACK_CANDLE.id(), 1)?;
                    player.get_cache(cx)?.remove(cx, Some("candlemaker"))?;
                } else {
                    //NOTHING HAPPENS
                }
                return Ok(());
            }
            let options: List<String> = List::new();
            rune_script::npcsay(cx, &["Hi would you be interested in some of my fine candles"]).await?;
            let quest_option: String = "Have you got any black candles?".to_string();
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL)? == 3 {
                options.add(quest_option.clone());
            }
            let option_yes: String = "Yes please".to_string();
            options.add(option_yes.clone());
            options.add("No thankyou".to_string());
            let option_cape: String = "No but I am interested in your cape".to_string();
            if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                options.add(option_cape.clone());
            }
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = rune_script::multi(cx, &options.to_array_into(&final_options).to_vec()).await?;
            if option == (-1) {
                return Ok(());
            }
            if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &quest_option) {
                rune_script::npcsay(cx, &["Black candles hmm?", "It's very bad luck to make black candles"]).await?;
                rune_script::say(cx, &["I can pay well for one"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "I still dunno",
                        "Tell you what, I'll supply with you with a black candle",
                        "If you can bring me a bucket full of wax",
                    ],
                )
                .await?;
                player.get_cache(cx)?.store(cx, Some("candlemaker"), true)?;
            } else if fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_yes) {
                player.set_accessing_shop(cx, Some(self.shop.get()))?;
                action_sender::show_shop(cx, Some(player), Some(self.shop.get()))?;
            } else if nn(&config(cx)?)?.want_custom_sprites(cx)?
                && fastrsc_java::string::equals_ignore_case(&options.get(option)?, &option_cape)
            {
                rune_script::npcsay(
                    cx,
                    &["This is a Firemaking cape", "It helps me light fires that stay burning for a very long time"],
                )
                .await?;
                if player.get_skills(cx)?.get_max_stat(cx, skill::firemaking(cx)?.id(cx)?)? >= 99 {
                    rune_script::npcsay(cx, &["Would you like one?", "Only 99,000 coins"]).await?;
                    if rune_script::multi(cx, &["Yes please", "No thankyou"]).await? == 0 {
                        if rune_script::ifheld(cx, ItemId::COINS.id(), 99000)? {
                            rune_script::remove(cx, ItemId::COINS.id(), 99000)?;
                            rune_script::give(cx, ItemId::FIREMAKING_CAPE.id(), 1)?;
                            rune_script::mes(cx, &["You exchange your coins for a Firemaking cape"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::say(cx, &["Thank you!"]).await?;
                            rune_script::npcsay(cx, &["You're welcome", "Come back if you need any candles"]).await?;
                        } else {
                            rune_script::say(
                                cx,
                                &["I'll come back later though", "I don't have enough coins right now"],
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
