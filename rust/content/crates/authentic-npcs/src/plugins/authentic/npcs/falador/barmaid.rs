// Translated from fastrsc/content/plugins/authentic/npcs/falador/Barmaid.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Barmaid {
    me: Weak<Barmaid>,
    pub not_enough_money: Field<String>,
}
impl Barmaid {
    pub fn new(cx: &Cx) -> Result<Rc<Barmaid>> {
        #[allow(unused_mut)]
        let mut this_not_enough_money: String = "Oh dear. I don't seem to have enough money".to_string();
        Ok(Rc::new_cyclic(|me| Barmaid { me: me.clone(), not_enough_money: Field::new(this_not_enough_money) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Barmaid> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn normal_ales(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["Hi, what ales are you serving?"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["Well you can either have a nice Asgarnian Ale or a Wizards Mind Bomb", "Or a Dwarven Stout"],
        )
        .await?;
        let options: Arr<Option<String>> = arr![
            Some("One Asgarnian Ale please".to_string()),
            Some("I'll try the mind bomb".to_string()),
            Some("Can I have a Dwarven Stout?".to_string()),
            Some("I don't feel like any of those".to_string()),
        ];
        let option: i32 = multi(cx, player, Some(n), &options.to_vec()).await?;
        match option {
            0 => {
                npcsay(cx, Some(player), Some(n), &["That'll be two gold"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 2)? {
                    player.message(cx, Some("You buy an Asgarnian Ale"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::ASGARNIAN_ALE.id())?))?;
                } else {
                    say(cx, Some(player), Some(n), &[Some(self.not_enough_money.get())]).await?;
                }
            }
            1 => {
                npcsay(cx, Some(player), Some(n), &["That'll be two gold"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 2)? {
                    player.message(cx, Some("You buy a pint of Wizard's Mind Bomb"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::WIZARDS_MIND_BOMB.id())?))?;
                } else {
                    say(cx, Some(player), Some(n), &[Some(self.not_enough_money.get())]).await?;
                }
            }
            2 => {
                npcsay(cx, Some(player), Some(n), &["That'll be three gold"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 3)? {
                    player.message(cx, Some("You buy a pint of Dwarven Stout"))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 3)?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARVEN_STOUT.id(), 1)?))?;
                } else {
                    say(cx, Some(player), Some(n), &[Some(self.not_enough_money.get())]).await?;
                }
            }
            3 => {}
            _ => {}
        }
        Ok(())
    }
    pub fn drink_ale(&self, cx: &Cx, player: Player) -> Result<()> {
        let skill_ids: Arr<i32> = arr![
            skill::attack(cx)?.id(cx)?,
            skill::defense(cx)?.id(cx)?,
            skill::ranged(cx)?.id(cx)?,
            skill::fishing(cx)?.id(cx)?,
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
        reduction = if max_stat < 15 { 5 } else { if max_stat < 45 { 6 } else { if max_stat < 75 { 7 } else { 8 } } };
        current_stat = player.get_skills(cx)?.get_level(cx, skill_id)?;
        if current_stat <= 8 {
            player.get_skills(cx)?.set_level(cx, skill_id, (current_stat - reduction).max(0))?;
        } else {
            player.get_skills(cx)?.set_level(cx, skill_id, current_stat - reduction)?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Barmaid {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARMAID.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (player.get_cache(cx)?.has_key(cx, Some("barcrawl"))?
                && (!player.get_cache(cx)?.has_key(cx, Some("barthree"))?))
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))?
            {
                let bar_crawl_opt: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["Hi what ales are you serving", "I'm doing Alfred Grimhand's barcrawl"],
                )
                .await?;
                //do not send over
                if bar_crawl_opt == 0 {
                    self.normal_ales(cx, player, n).await?;
                } else if bar_crawl_opt == 1 {
                    say(cx, Some(player), Some(n), &["I'm doing Alfred Grimhand's barcrawl"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hehe this'll be fun",
                            "You'll be after our off the menu hand of death cocktail then",
                            "Lots of expensive parts to the cocktail though",
                            "So it will cost you 70 coins",
                        ],
                    )
                    .await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 70)? {
                        mes(cx, &["You buy a hand of death cocktail"])?;
                        delay(cx, 3).await?;
                        // The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 70)?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        mes(cx, &["You drink the cocktail"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You stumble around the room"])?;
                        delay(cx, 3).await?;
                        self.drink_ale(cx, player)?;
                        player.damage(cx, nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 2)? + 1)?;
                        mes(cx, &["The barmaid giggles"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The barmaid signs your card"])?;
                        delay(cx, 3).await?;
                        player.get_cache(cx)?.store(cx, Some("barthree"), true)?;
                    } else {
                        say(cx, Some(player), Some(n), &["I don't have that much money on me"]).await?;
                    }
                }
            } else {
                self.normal_ales(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
