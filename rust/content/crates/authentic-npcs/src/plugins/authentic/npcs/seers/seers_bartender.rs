// Translated from fastrsc/content/plugins/authentic/npcs/seers/SeersBartender.java by tools/content-tools (RustPort); not edited by hand.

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

pub struct SeersBartender {
    me: Weak<SeersBartender>,
}
impl SeersBartender {
    pub fn new(cx: &Cx) -> Result<Rc<SeersBartender>> {
        Ok(Rc::new_cyclic(|me| SeersBartender { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SeersBartender> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn bar_menu_dialog(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["Well we have beer", "Or if you want some food, we have our home made stew and meat pies"],
        )
        .await?;
        let option: i32 = multi(
            cx,
            player,
            Some(n),
            &[
                "Beer please",
                "I'll try the meat pie",
                "Could I have some stew please",
                "I don't really want anything thanks",
            ],
        )
        .await?;
        if option == 0 {
            self.beer_order_dialog(cx, player, n).await?;
        } else if option == 1 {
            npcsay(cx, Some(player), Some(n), &["Ok, that'll be 16 gold"]).await?;
            if ifheld(cx, player, ItemId::COINS.id(), 16)? {
                player.message(cx, Some("You buy a nice hot meat pie"))?;
                give(cx, Some(player), ItemId::MEAT_PIE.id(), 1)?;
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 16)?))?;
            } else {
                say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
            }
        } else if option == 2 {
            npcsay(cx, Some(player), Some(n), &["A bowl of stew, that'll be 20 gold please"]).await?;
            if ifheld(cx, player, ItemId::COINS.id(), 20)? {
                player.message(cx, Some("You buy a bowl of home made stew"))?;
                give(cx, Some(player), ItemId::STEW.id(), 1)?;
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?;
            } else {
                say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
            }
        }
        Ok(())
    }
    pub async fn beer_order_dialog(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["one beer coming up", "Ok, that'll be two coins"]).await?;
        if ifheld(cx, player, ItemId::COINS.id(), 2)? {
            player.message(cx, Some("You buy a pint of beer"))?;
            give(cx, Some(player), ItemId::BEER.id(), 1)?;
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
        } else {
            say(cx, Some(player), Some(n), &["Oh dear. I don't seem to have enough money"]).await?;
        }
        Ok(())
    }
    pub fn drink_ale(&self, cx: &Cx, player: Player) -> Result<()> {
        let skill_ids: Arr<i32> = arr![
            skill::attack(cx)?.id(cx)?,
            skill::defense(cx)?.id(cx)?,
            skill::woodcutting(cx)?.id(cx)?,
            skill::fletching(cx)?.id(cx)?,
            skill::firemaking(cx)?.id(cx)?,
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
impl TalkNpcTrigger for SeersBartender {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARTENDER_SEERS.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Good morning, what would you like?"]).await?;
            let options: List<String> = List::new();
            options.add("What do you have?".to_string());
            options.add("Beer please".to_string());
            if (player.get_cache(cx)?.has_key(cx, Some("barcrawl"))?
                && (!player.get_cache(cx)?.has_key(cx, Some("barfive"))?))
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))?
            {
                options.add("I'm doing Alfred Grimhand's barcrawl".to_string());
            }
            options.add("I don't really want anything thanks".to_string());
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi(cx, player, Some(n), &options.to_array_into(&final_options).to_vec()).await?;
            if option == 2 {
                if (player.get_cache(cx)?.has_key(cx, Some("barcrawl"))?
                    && (!player.get_cache(cx)?.has_key(cx, Some("barfive"))?))
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))?
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Oh you're a barbarian then",
                            "Now which of these was the barrels contained the liverbane ale?",
                            "That'll be 18 coins please",
                        ],
                    )
                    .await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 18)? {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 18)?))?;
                        mes(cx, &["The bartender gives you a glass of liverbane ale"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You gulp it down"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The room seems to be swaying"])?;
                        delay(cx, 3).await?;
                        self.drink_ale(cx, player)?;
                        mes(cx, &["The bartender scrawls his signiture on your card"])?;
                        delay(cx, 3).await?;
                        player.get_cache(cx)?.store(cx, Some("barfive"), true)?;
                    } else {
                        say(cx, Some(player), Some(n), &["Sorry I don't have 18 coins"]).await?;
                    }
                }
            } else if option == 1 {
                self.beer_order_dialog(cx, player, n).await?;
            } else if option == 0 {
                self.bar_menu_dialog(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
