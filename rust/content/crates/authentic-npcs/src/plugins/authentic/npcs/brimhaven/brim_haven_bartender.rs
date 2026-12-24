// Translated from fastrsc/content/plugins/authentic/npcs/brimhaven/BrimHavenBartender.java by tools/content-tools (RustPort); not edited by hand.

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
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BrimHavenBartender {
    me: Weak<BrimHavenBartender>,
}
impl BrimHavenBartender {
    pub fn new(cx: &Cx) -> Result<Rc<BrimHavenBartender>> {
        Ok(Rc::new_cyclic(|me| BrimHavenBartender { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BrimHavenBartender> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn drink_ale(&self, cx: &Cx, player: Player) -> Result<()> {
        let skill_ids: Arr<i32> = arr![
            skill::attack(cx)?.id(cx)?,
            skill::defense(cx)?.id(cx)?,
            skill::prayer(cx)?.id(cx)?,
            skill::cooking(cx)?.id(cx)?,
            skill::herblaw(cx)?.id(cx)?,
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
        reduction = if max_stat < 20 { 5 } else { if max_stat < 40 { 6 } else { if max_stat < 70 { 7 } else { 8 } } };
        current_stat = player.get_skills(cx)?.get_level(cx, skill_id)?;
        if current_stat <= 8 {
            player.get_skills(cx)?.set_level(cx, skill_id, (current_stat - reduction).max(0))?;
        } else {
            player.get_skills(cx)?.set_level(cx, skill_id, current_stat - reduction)?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for BrimHavenBartender {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARTENDER_BRIMHAVEN.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Yohoho me hearty what would you like to drink?"]).await?;
            let mut options: Arr<Option<String>>;
            if (player.get_cache(cx)?.has_key(cx, Some("barcrawl"))?
                && (!player.get_cache(cx)?.has_key(cx, Some("barfour"))?))
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))?
            {
                options = arr![
                    Some("Nothing thankyou".to_string()),
                    Some("A pint of Grog please".to_string()),
                    Some("A bottle of rum please".to_string()),
                    Some("I'm doing Alfred Grimhand's barcrawl".to_string()),
                ];
            } else {
                options = arr![
                    Some("Nothing thankyou".to_string()),
                    Some("A pint of Grog please".to_string()),
                    Some("A bottle of rum please".to_string()),
                ];
            }
            let first_menu: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
            if first_menu == 0 { // NOTHING
            } else if first_menu == 1 {
                npcsay(cx, Some(player), Some(n), &["One grog coming right up", "That'll be 3 gold"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 3)? {
                    player.message(cx, Some("You buy a pint of Grog"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 3)?))?;
                    give(cx, Some(player), ItemId::GROG.id(), 1)?;
                } else {
                    say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
                }
            } else if first_menu == 2 {
                npcsay(cx, Some(player), Some(n), &["That'll be 27 gold"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 27)? {
                    player.message(cx, Some("You buy a bottle of rum"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 27)?))?;
                    give(cx, Some(player), ItemId::KARAMJA_RUM.id(), 1)?;
                } else {
                    say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
                }
            } else if first_menu == 3 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Haha time to be breaking out the old supergrog", "That'll be 15 coins please"],
                )
                .await?;
                if ifheld(cx, player, ItemId::COINS.id(), 15)? {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 15)?))?;
                    mes(cx, &["The bartender serves you a glass of strange thick dark liquid"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You wince and drink it"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You stagger backwards"])?;
                    delay(cx, 3).await?;
                    self.drink_ale(cx, player)?;
                    mes(cx, &["You think you see 2 bartenders signing 2 barcrawl cards"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.store(cx, Some("barfour"), true)?;
                } else {
                    say(cx, Some(player), Some(n), &["Sorry I don't have 15 coins"]).await?;
                }
            }
            Ok(())
        })
    }
}
