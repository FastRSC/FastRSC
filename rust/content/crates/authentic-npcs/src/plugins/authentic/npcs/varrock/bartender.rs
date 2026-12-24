// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Bartender.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Bartender {
    me: Weak<Bartender>,
}
impl Bartender {
    pub fn new(cx: &Cx) -> Result<Rc<Bartender>> {
        Ok(Rc::new_cyclic(|me| Bartender { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Bartender> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn drink_ale(&self, cx: &Cx, player: Player) -> Result<()> {
        let skill_ids: Arr<i32> = arr![
            skill::attack(cx)?.id(cx)?,
            skill::defense(cx)?.id(cx)?,
            skill::strength(cx)?.id(cx)?,
            skill::smithing(cx)?.id(cx)?,
        ];
        for i in 0..skill_ids.len() {
            self.set_ale_effect(cx, player, skill_ids.get(i)?)?;
        }
        Ok(())
    }
    pub fn set_ale_effect(&self, cx: &Cx, player: Player, skill_id: i32) -> Result<()> {
        let mut reduction: i32 = 0;
        let mut current_stat: i32 = 0;
        let mut max_stat: i32 = 0;
        max_stat = player.get_skills(cx)?.get_max_stat(cx, skill_id)?;
        //estimated
        reduction = if max_stat < 15 {
            5
        } else {
            if max_stat < 40 { 6 } else { if max_stat < 70 { 7 } else { if max_stat < 85 { 8 } else { 9 } } }
        };
        current_stat = player.get_skills(cx)?.get_level(cx, skill_id)?;
        if current_stat <= 9 {
            player.get_skills(cx)?.set_level(cx, skill_id, (current_stat - reduction).max(0))?;
        } else {
            player.get_skills(cx)?.set_level(cx, skill_id, current_stat - reduction)?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Bartender {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARTENDER_VARROCK.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["What can I do yer for?"]).await?;
            let mut options: Arr<Option<String>> = arr![];
            if (player.get_cache(cx)?.has_key(cx, Some("barcrawl"))?
                && (!player.get_cache(cx)?.has_key(cx, Some("bartwo"))?))
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))?
            {
                options = arr![
                    Some("A glass of your finest ale please".to_string()),
                    Some("Can you recommend anywhere an adventurer might make his fortune?".to_string()),
                    Some("Do you know where I can get some good equipment?".to_string()),
                    Some("I'm doing Alfred Grimhand's barcrawl".to_string()),
                ];
            } else {
                options = arr![
                    Some("A glass of your finest ale please".to_string()),
                    Some("Can you recommend anywhere an adventurer might make his fortune?".to_string()),
                    Some("Do you know where I can get some good equipment?".to_string()),
                ];
            }
            let mut reply: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
            if reply == 0 {
                npcsay(cx, Some(player), Some(n), &["No problemo", "That'll be 2 coins"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 2)? {
                    player.message(cx, Some("You buy a pint of beer"))?;
                    give(cx, Some(player), ItemId::BEER.id(), 1)?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
                } else {
                    say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
                }
            } else if reply == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Ooh I don't know if I should be giving away information", "Makes the computer game too easy"],
                )
                .await?;
                reply = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["Oh ah well", "Computer game? What are you talking about?", "Just a small clue?"],
                )
                .await?;
                //do not send over
                if reply == 0 {
                    say(cx, Some(player), Some(n), &["Oh ah well"]).await?;
                } else if reply == 1 {
                    say(cx, Some(player), Some(n), &["Computer game?", "What are you talking about?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["This world around us..", "is all a computer game..", "called Runescape"],
                    )
                    .await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Nope, still don't understand what you are talking about", "What's a computer?"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["It's a sort of magic box thing,", "which can do all sorts of different things"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["I give up", "You're obviously completely mad!"]).await?;
                } else if reply == 2 {
                    say(cx, Some(player), Some(n), &["Just a small clue?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Go and talk to the bartender at the Jolly Boar Inn",
                            "He doesn't seem to mind giving away clues",
                        ],
                    )
                    .await?;
                }
            } else if reply == 2 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, there's the sword shop across the road,",
                        "or there's also all sorts of shops up around the market",
                    ],
                )
                .await?;
            } else if reply == 3 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Oh no not another of you guys",
                        "These barbarian barcrawls cause too much damage to my bar",
                        "You're going to have to pay 50 gold for the Uncle Humphrey's gutrot",
                    ],
                )
                .await?;
                if ifheld(cx, player, ItemId::COINS.id(), 50)? {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 50)?))?;
                    player.message(cx, Some("You buy some gutrot"))?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("You drink the gutrot"))?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("your insides feel terrible"))?;
                    self.drink_ale(cx, player)?;
                    player.damage(cx, nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 2)? + 1)?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("The bartender signs your card"))?;
                    player.get_cache(cx)?.store(cx, Some("bartwo"), true)?;
                    say(cx, Some(player), Some(n), &["Blearrgh"]).await?;
                } else {
                    say(cx, Some(player), Some(n), &["I don't have 50 coins"]).await?;
                }
            }
            Ok(())
        })
    }
}
