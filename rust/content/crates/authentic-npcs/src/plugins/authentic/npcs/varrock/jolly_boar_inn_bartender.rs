// Translated from fastrsc/content/plugins/authentic/npcs/varrock/JollyBoarInnBartender.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct JollyBoarInnBartender {
    me: Weak<JollyBoarInnBartender>,
}
impl JollyBoarInnBartender {
    pub fn new(cx: &Cx) -> Result<Rc<JollyBoarInnBartender>> {
        Ok(Rc::new_cyclic(|me| JollyBoarInnBartender { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<JollyBoarInnBartender> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn drink_ale(&self, cx: &Cx, player: Player) -> Result<()> {
        let skill_ids: Arr<i32> = arr![
            skill::attack(cx)?.id(cx)?,
            skill::defense(cx)?.id(cx)?,
            skill::magic(cx)?.id(cx)?,
            skill::crafting(cx)?.id(cx)?,
            skill::mining(cx)?.id(cx)?,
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
        reduction = if max_stat < 15 { 5 } else { if max_stat < 40 { 6 } else { if max_stat < 75 { 7 } else { 8 } } };
        current_stat = player.get_skills(cx)?.get_level(cx, skill_id)?;
        if current_stat <= 8 {
            player.get_skills(cx)?.set_level(cx, skill_id, (current_stat - reduction).max(0))?;
        } else {
            player.get_skills(cx)?.set_level(cx, skill_id, current_stat - reduction)?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for JollyBoarInnBartender {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARTENDER_OUTSIDE_VARROCK.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Yes please?"]).await?;
            let mut options: Arr<Option<String>> = arr![];
            if (player.get_cache(cx)?.has_key(cx, Some("barcrawl"))?
                && (!player.get_cache(cx)?.has_key(cx, Some("barone"))?))
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))?
            {
                options = arr![
                    Some("I'll have a beer please".to_string()),
                    Some("Any hints where I can go adventuring?".to_string()),
                    Some("Heard any good gossip?".to_string()),
                    Some("I'm doing Alfred Grimhand's barcrawl".to_string()),
                ];
            } else {
                options = arr![
                    Some("I'll have a beer please".to_string()),
                    Some("Any hints where I can go adventuring?".to_string()),
                    Some("Heard any good gossip?".to_string()),
                ];
            }
            let reply: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &options.to_vec()).await?; //do not send over
            if reply == 0 {
                say(cx, Some(player), Some(n), &["I'll have a pint of beer please"]).await?;
                npcsay(cx, Some(player), Some(n), &["Ok, that'll be two coins"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 2)? {
                    player.message(cx, Some("You buy a pint of beer"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
                    give(cx, Some(player), ItemId::BEER.id(), 1)?;
                } else {
                    say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
                }
            } else if reply == 1 {
                say(cx, Some(player), Some(n), &["Any hints on where I can go adventuring?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "It's funny you should say that",
                        "An adventurer passed through here, the other day,",
                        "claiming to have found a dungeon full of treasure,",
                        "guarded by vicious skeletal warriors",
                        "He said he found the entrance in a ruined town",
                        "deep in the woods to the west of here, behind the palace",
                        "Now how much faith you put in that story is up to you,",
                        "but it probably wouldn't do any harm to have a look",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Thanks", "I may try that at some point"]).await?;
            } else if reply == 2 {
                say(cx, Some(player), Some(n), &["Heard any good gossip?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I'm not that well up on the gossip out here",
                        "I've heard that the bartender in the Blue Moon Inn has gone a little crazy",
                        "He keeps claiming he is part of something called a computer game",
                        "What that means, I don't know",
                        "That's probably old news by now though",
                    ],
                )
                .await?;
            } else if reply == 3 {
                say(cx, Some(player), Some(n), &["I'm doing Alfred Grimhand's barcrawl"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Ah, there seems to be a fair few doing that one these days",
                        "My supply of Olde Suspiciouse is starting to run low",
                        "It'll cost you 10 coins",
                    ],
                )
                .await?;
                if ifheld(cx, player, ItemId::COINS.id(), 10)? {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 10)?))?;
                    mes(cx, &["You buy a pint of Olde Suspiciouse"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You gulp it down"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Your head is spinning"])?;
                    delay(cx, 3).await?;
                    self.drink_ale(cx, player)?;
                    mes(cx, &["The bartender signs your card"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.store(cx, Some("barone"), true)?;
                    say(cx, Some(player), Some(n), &["Thanksh very mush"]).await?;
                } else {
                    say(cx, Some(player), Some(n), &["I don't have 10 coins right now"]).await?;
                }
            }
            Ok(())
        })
    }
}
