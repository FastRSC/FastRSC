// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Curator.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::army_of_obscurity::ArmyOfObscurity;

pub struct Curator {
    me: Weak<Curator>,
}
impl Curator {
    pub fn new(cx: &Cx) -> Result<Rc<Curator>> {
        Ok(Rc::new_cyclic(|me| Curator { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Curator> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Curator {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::CURATOR.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Welcome to the museum of Varrock"]).await?;
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BROKEN_SHIELD_ARRAV_1.id())?
                && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BROKEN_SHIELD_ARRAV_2.id())?
            {
                // curator authentically does not check if you already have a certificate in your inventory before triggering this
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 5 {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["I have retrieved the shield of Arrav and I would like to claim my reward"],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["The shield of Arrav?", "Let me see that"]).await?;
                    mes(cx, &["The curator peers at the shield"])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "This is incredible",
                            "That shield has been missing for about twenty five years",
                            "Well give me the shield",
                            "And I'll write you out a certificate",
                            "Saying you have returned the shield",
                            "So you can claim your reward from the king",
                        ],
                    )
                    .await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Can I have two certificates?",
                            "I needed significant help from a friend to get the shield",
                            "We'll split the reward",
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["Oh ok"]).await?;
                    mes(cx, &["You hand over the shield parts"])?;
                    delay(cx, 3).await?;
                    // The shield halves may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                    if (!ifheld(cx, player, ItemId::BROKEN_SHIELD_ARRAV_1.id(), 1)?)
                        || (!ifheld(cx, player, ItemId::BROKEN_SHIELD_ARRAV_2.id(), 1)?)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::BROKEN_SHIELD_ARRAV_1.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::BROKEN_SHIELD_ARRAV_2.id())?))?;
                    mes(cx, &["The curator writes out two certificates"])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::CERTIFICATE.id(), 1)?;
                    give(cx, Some(player), ItemId::CERTIFICATE.id(), 1)?;
                    npcsay(cx, Some(player), Some(n), &["Take these to the king", "And he'll pay you both handsomely"])
                        .await?;
                    return Ok(());
                }
            } else if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BROKEN_SHIELD_ARRAV_1.id())?
                || player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BROKEN_SHIELD_ARRAV_2.id())?
            {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 5)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? < 0)
                {
                    // possible this triggers always, but confirmed that it does occur authentically after the quest is complete. (state < 0)
                    say(cx, Some(player), Some(n), &["I have half the shield of Arrav here", "Can I get a reward"])
                        .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well it might be worth a small reward", "The entire shield would me worth much much more"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Ok I'll hang onto it", "And see if I can find the other half"])
                        .await?;
                    return Ok(());
                }
            }
            let options: List<String> = List::new();
            options.add("Have you any interesting news?".to_string());
            options.add("Do you know where I could find any treasure?".to_string());
            // Halloween 2024
            if nn(&config(cx)?)?.army_of_obscurity(cx)? {
                if ArmyOfObscurity::get_stage(cx, player)? == ArmyOfObscurity::STAGE_OFF_TO_MUSEUM {
                    options.add("Do you have any ancient amulets lying around?".to_string());
                } else if (((ArmyOfObscurity::get_stage(cx, player)? == ArmyOfObscurity::STAGE_COMPLETED)
                    || (ArmyOfObscurity::get_stage(cx, player)? >= ArmyOfObscurity::STAGE_OBTAINED_AMULET))
                    && (!ifheld(cx, player, ItemId::ZOMBITE_AMULET.id(), 1)?))
                    && (!player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::ZOMBITE_AMULET.id())?)
                {
                    options.add("I've lost the amulet you gave me".to_string());
                }
            }
            let option: i32 = multi(cx, player, Some(n), &options.to_array().to_vec()).await?;
            if option == 0 {
                npcsay(cx, Some(player), Some(n), &["No, I'm only interested in old stuff"]).await?;
            } else if option == 1 {
                npcsay(cx, Some(player), Some(n), &["This museum is full of treasures"]).await?;
                say(cx, Some(player), Some(n), &["No, I meant treasures for me"]).await?;
                npcsay(cx, Some(player), Some(n), &["Any treasures this museum knows about", "It aquires"]).await?;
            } else if nn(&config(cx)?)?.army_of_obscurity(cx)? && (option == 2) {
                if ArmyOfObscurity::get_stage(cx, player)? == ArmyOfObscurity::STAGE_OFF_TO_MUSEUM {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ancient amulets you say?",
                            "Typically no",
                            "But a strange man tried to put an amulet in one of my display cases",
                            "He insisted that it was ancient and valuable",
                            "I confiscated the amulet and had him forcefully removed",
                            "I can't have such hysterics in my museum",
                            "The amulet looks neither ancient nor valuable though",
                            "You can have it if you want",
                        ],
                    )
                    .await?;
                    mes(cx, &["The museum curator hands you the amulet"])?;
                    delay(cx, 5).await?;
                    give(cx, Some(player), ItemId::ZOMBITE_AMULET.id(), 1)?;
                    ArmyOfObscurity::set_stage(cx, player, ArmyOfObscurity::STAGE_OBTAINED_AMULET)?;
                } else if ArmyOfObscurity::get_stage(cx, player)? >= ArmyOfObscurity::STAGE_OBTAINED_AMULET {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Luckily for you",
                            "It seems like trinkets have a way of finding their way back to me",
                            "Try to be more careful from now on",
                        ],
                    )
                    .await?;
                    mes(cx, &["The museum curator hands you the amulet"])?;
                    delay(cx, 5).await?;
                    give(cx, Some(player), ItemId::ZOMBITE_AMULET.id(), 1)?;
                } else if ArmyOfObscurity::get_stage(cx, player)? == ArmyOfObscurity::STAGE_COMPLETED {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Luckily for you",
                            "I found it smuggled into one of my display cases...",
                            "Are you sure you weren't the one that put it there?",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["no, it wasn't me"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I hope it doesn't keep coming back then", "Please try to be more careful from now on"],
                    )
                    .await?;
                    mes(cx, &["The museum curator hands you the amulet"])?;
                    delay(cx, 5).await?;
                    give(cx, Some(player), ItemId::ZOMBITE_AMULET.id(), 1)?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for Curator {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, item: Item) -> Result<bool> {
        if (n.get_id(cx)? == NpcId::CURATOR.id())
            && ((((item.get_catalog_id(cx)? == ItemId::UNSTAMPED_LETTER_OF_RECOMMENDATION.id())
                || (item.get_catalog_id(cx)? == ItemId::LEVEL_1_CERTIFICATE.id()))
                || (item.get_catalog_id(cx)? == ItemId::LEVEL_2_CERTIFICATE.id()))
                || (item.get_catalog_id(cx)? == ItemId::LEVEL_3_CERTIFICATE.id()))
        {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::CURATOR.id() {
                if item.get_catalog_id(cx)? == ItemId::UNSTAMPED_LETTER_OF_RECOMMENDATION.id() {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["I have been given this by the examiner at the digsite", "Can you stamp this for me ?"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "What have we here ?",
                            "A letter of recommendation indeed",
                            "Normally I wouldn't do this",
                            "But in this instance I don't see why not",
                            "There you go, good luck student...",
                        ],
                    )
                    .await?;
                    // The letter may be gone by the end of the dialogue, a deliberate deviation (design §2, U179).
                    if player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::UNSTAMPED_LETTER_OF_RECOMMENDATION.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    give(cx, Some(player), ItemId::STAMPED_LETTER_OF_RECOMMENDATION.id(), 1)?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Be sure to come back and show me your certificates", "I would like to see how you get on"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Okay, I will, thanks, see you later"]).await?;
                } else if item.get_catalog_id(cx)? == ItemId::STAMPED_LETTER_OF_RECOMMENDATION.id() {
                    npcsay(cx, Some(player), Some(n), &["No, I don't want it back, thankyou"]).await?;
                } else if item.get_catalog_id(cx)? == ItemId::LEVEL_1_CERTIFICATE.id() {
                    say(cx, Some(player), Some(n), &["Look what I have been awarded"]).await?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::LEVEL_1_CERTIFICATE.id())?))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well that's great, well done",
                            "I'll take that for safekeeping",
                            "Come and tell me when you are the next level",
                        ],
                    )
                    .await?;
                } else if item.get_catalog_id(cx)? == ItemId::LEVEL_2_CERTIFICATE.id() {
                    say(cx, Some(player), Some(n), &["Look, I am level 2 now..."]).await?;
                    npcsay(cx, Some(player), Some(n), &["Excellent work!"]).await?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::LEVEL_2_CERTIFICATE.id())?))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I'll take that for safekeeping", "Remember to come and see me when you have graduated"],
                    )
                    .await?;
                } else if item.get_catalog_id(cx)? == ItemId::LEVEL_3_CERTIFICATE.id() {
                    say(cx, Some(player), Some(n), &["Look at this certificate, curator..."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well well, a level 3 graduate!",
                            "I'll keep your certificate safe for you",
                            "I feel I must reward you for your work...",
                            "What would you prefer, something to eat or drink ?",
                        ],
                    )
                    .await?;
                    let menu: i32 =
                        multi(cx, player, Some(n), &["Something to eat please", "Something to drink please"]).await?;
                    if menu == 0 {
                        // The certificate may be gone by the end of the menu, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::LEVEL_3_CERTIFICATE.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(n), &["Very good, come and eat this cake I baked"]).await?;
                        say(cx, Some(player), Some(n), &["Yum, thanks!"]).await?;
                        give(cx, Some(player), ItemId::CHOCOLATE_CAKE.id(), 1)?;
                    } else if menu == 1 {
                        // The certificate may be gone by the end of the menu, a deliberate deviation (design §2, U179).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::LEVEL_3_CERTIFICATE.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(n), &["Certainly, have this..."]).await?;
                        give(cx, Some(player), ItemId::FRUIT_BLAST.id(), 1)?;
                        say(cx, Some(player), Some(n), &["A cocktail ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["It's a new recipie from the gnome kingdom", "You'll like it I'm sure"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Cheers!"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Cheers!"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
