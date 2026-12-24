// Translated from fastrsc/content/plugins/authentic/npcs/alkharid/SilkTrader.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SilkTrader {
    me: Weak<SilkTrader>,
}
impl SilkTrader {
    pub fn new(cx: &Cx) -> Result<Rc<SilkTrader>> {
        Ok(Rc::new_cyclic(|me| SilkTrader { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SilkTrader> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for SilkTrader {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SILK_TRADER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut options: Arr<Option<String>>;
            npcsay(cx, Some(player), Some(n), &["Do you want to buy any fine silks?"]).await?;
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? <= 2)
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? >= 5)
            {
                options = arr![Some("How much are they?".to_string()), Some("No. Silk doesn't suit me".to_string()),];
            } else {
                options = arr![
                    Some("How much are they?".to_string()),
                    Some("No. Silk doesn't suit me".to_string()),
                    Some("I'm in search of a man named adam fitzharmon".to_string()),
                ];
            }
            let option1: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
            if option1 == 0 {
                npcsay(cx, Some(player), Some(n), &["3 Coins"]).await?;
                let mut can_haggle: bool = true;
                if player.get_config(cx)?.influence_instead_qp(cx)?
                    && (player.get_skills(cx)?.get_level(cx, skill::influence(cx)?.id(cx)?)? < 5)
                {
                    can_haggle = false;
                }
                let silk_options: List<String> = List::new();
                silk_options.add("No. That's too much for me".to_string());
                silk_options.add("OK, that sounds good".to_string());
                let final_silk_options: Arr<Option<String>> = Arr::filled(silk_options.size(), None)?;
                let option2: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &silk_options.to_array_into(&final_silk_options).to_vec(),
                )
                .await?; //do not send over
                if option2 == 0 {
                    say(cx, Some(player), Some(n), &["No. That's too much for me"]).await?;
                    if !can_haggle {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "That's as low as I go",
                                "I'm not selling it for any less",
                                "You'll probably go and sell it in Varrock for a profit anyway",
                            ],
                        )
                        .await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Two coins and that's as low as I'll go",
                                "I'm not selling it for any less",
                                "You'll probably go and sell it in Varrock for a profit anyway",
                            ],
                        )
                        .await?;
                        let option3: i32 =
                            multi(cx, player, Some(n), &["Two coins sounds good", "No, really. I don't want it"])
                                .await?;
                        if option3 == 0 {
                            player.message(cx, Some("You buy some silk for 2 coins"))?;
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?
                                > ((-1) as i64)
                            {
                                give(cx, Some(player), ItemId::SILK.id(), 1)?;
                            } else {
                                say(cx, Some(player), Some(n), &["Oh dear. I don't have enough money"]).await?;
                            }
                        } else if option3 == 1 {
                            npcsay(cx, Some(player), Some(n), &["OK, but that's the best price you're going to get"])
                                .await?;
                        }
                    }
                } else if option2 == 1 {
                    say(cx, Some(player), Some(n), &["Ok, that sounds good"]).await?;
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 3)?))?
                        > ((-1) as i64)
                    {
                        give(cx, Some(player), ItemId::SILK.id(), 1)?;
                        player.message(cx, Some("You buy some silk for 3 coins"))?;
                    } else {
                        say(cx, Some(player), Some(n), &["Oh dear. I don't have enough money"]).await?;
                    }
                }
            } else if option1 == 2 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I haven't seen him",
                        "I'm sure if he's been to Al Kharid recently",
                        "Someone around here will have seen him though",
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
}
