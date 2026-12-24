// Translated from fastrsc/content/plugins/authentic/npcs/portsarim/Bartender.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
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
}
impl TalkNpcTrigger for Bartender {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BARTENDER_PORTSARIM.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let options: List<String> = List::new();
            options.add("Could i buy a beer please?".to_string());
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GOBLIN_DIPLOMACY)? == 0 {
                options.add("Not very busy in here today is it?".to_string());
            } else {
                options.add("Have you heard any more rumours in here?".to_string());
            }
            if (player.get_cache(cx)?.has_key(cx, Some("barcrawl"))?
                && (!player.get_cache(cx)?.has_key(cx, Some("barsix"))?))
                && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BARCRAWL_CARD.id(), Some(false))?
            {
                options.add("I'm doing Alfred Grimhand's barcrawl".to_string());
            }
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi(cx, player, Some(n), &options.to_array_into(&final_options).to_vec()).await?;
            if option == 0 {
                npcsay(cx, Some(player), Some(n), &["Sure that will be 2 gold coins please"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 2)? {
                    say(cx, Some(player), Some(n), &["Ok here you go thanks"]).await?;
                    // The coins may be gone by the end of the line, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    player.message(cx, Some("you buy a pint of beer"))?;
                    give(cx, Some(player), ItemId::BEER.id(), 1)?;
                } else {
                    player.message(cx, Some("You dont have enough coins for the beer"))?;
                }
            } else if option == 1 {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GOBLIN_DIPLOMACY)? == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "No it was earlier",
                            "There was a guy in here saying the goblins up by the mountain are arguing again",
                            "Of all things about the colour of their armour.",
                            "Knowing the goblins, it could easily turn into a full blown war",
                            "Which wouldn't be good",
                            "Goblin wars make such a mess of the countryside",
                        ],
                    )
                    .await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well if I have time I'll see if I can go and knock some sense into them"],
                    )
                    .await?;
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::GOBLIN_DIPLOMACY, 1)?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["No it hasn't been very busy lately"]).await?;
                }
            } else if option == 2 {
                npcsay(cx, Some(player), Some(n), &["Are you sure you look a bit skinny for that"]).await?;
                say(cx, Some(player), Some(n), &["Just give me whatever drink I need to drink here"]).await?;
                npcsay(cx, Some(player), Some(n), &["Ok one black skull ale coming up, 8 coins please"]).await?;
                if ifheld(cx, player, ItemId::COINS.id(), 8)? {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 8)?))?;
                    mes(cx, &["You buy a black skull ale"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You drink your black skull ale"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Your vision blurs"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The bartender signs your card"])?;
                    delay(cx, 3).await?;
                    player.get_cache(cx)?.store(cx, Some("barsix"), true)?;
                    say(cx, Some(player), Some(n), &["hiccup", "hiccup"]).await?;
                } else {
                    say(cx, Some(player), Some(n), &["I don't have 8 coins with me"]).await?;
                }
            }
            Ok(())
        })
    }
}
