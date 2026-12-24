// Translated from fastrsc/content/plugins/custom/quests/members/RuneMysteries.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::constants::quest::Quest;
use crate::plugins::shared::constants::quest::QuestStatics;
use crate::plugins::shared::model::quest_reward::QuestReward;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct RuneMysteries {
    me: Weak<RuneMysteries>,
}
impl RuneMysteries {
    pub fn new(cx: &Cx) -> Result<Rc<RuneMysteries>> {
        Ok(Rc::new_cyclic(|me| RuneMysteries { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RuneMysteries> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn duke_dialog(cx: &Cx, quest_state: i32, player: Player, n: Npc) -> Result<()> {
        match quest_state {
            -1 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["All is well for me", "Thanks again for your help with the talisman"],
                )
                .await?;
            }
            0 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, it's not really a quest, but",
                        "I recently discovered this strange talisman.",
                        "It's not like anything I have seen before",
                        "Would you take it to the head wizard",
                        "in the basement of the Wizards' Tower for me?",
                        "It should not take you very long at all",
                        "and I would be awfully grateful",
                    ],
                )
                .await?;
                let menu: Arr<Option<String>> =
                    arr![Some("Sure, I have some spare time".to_string()), Some("No thanks".to_string()),];
                // Dragon Slayer
                let choice: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu.to_vec()).await?;
                if choice == 0 {
                    say(cx, Some(player), Some(n), &["Sure, I have some spare time"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Thank you very much, stranger",
                            "I am sure the head wizard will reward you",
                            "for such an interesting find",
                        ],
                    )
                    .await?;
                    if player.get_carried_items(cx)?.get_inventory(cx)?.get_free_slots(cx)? > 0 {
                        mes(cx, &["The Duke hands you a talisman."])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::AIR_TALISMAN.id(), 1)?;
                        player.set_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES, 1)?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["Make some room in your inventory", "and see me again"])
                            .await?;
                    }
                }
            }
            1 => {
                say(cx, Some(player), Some(n), &["What was I supposed to do again?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Take the air talisman to the head wizard", "in the basement of Wizards' Tower"],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn sedridor_dialog(cx: &Cx, player: Player, n: Npc, mut choice: i32) -> Result<()> {
        match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? {
            -1 => {
                npcsay(cx, Some(player), Some(n), &["Senventior disthine molenko!"]).await?;
                player.get_cache(cx)?.set(cx, "essence_entrance", 1)?;
                player.teleport(cx, 695, 22)?;
            }
            0 | 1 => {
                match choice {
                    1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "That is, indeed, a good question.",
                                "Here in the cellar of the Wizards' Tower",
                                "you find the remains of the old Wizards' Tower,",
                                "destroyed by fire many years past by the",
                                "treachery of the Zamorakians.",
                                "Many mysteries were lost, which we are",
                                "trying to rediscover. By building this",
                                "tower on the remains of the old, we seek",
                                "to show the world our dedication to the",
                                "mysteries of magic. I am here sifting",
                                "through fragments for knowledge of artefacts of our past.",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Have you found anything useful?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah, that would be telling, adventurer.",
                                "Anything I have found I cannot speak freely of,",
                                "for fear of the treachery we have",
                                "already seen once in the past.",
                            ],
                        )
                        .await?;
                        choice = multi(
                            cx,
                            player,
                            Some(n),
                            &["Okay, well I'll leave you to it.", "What do you mean, 'treachery'?"],
                        )
                        .await?;
                        if choice == 0 {
                            return Ok(());
                        } else if choice == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "It is a long story. Many years ago, this Wizards' Tower",
                                    "was a focus of great learning, where mages studied together",
                                    "to learn the secrets behind the runes that allow us",
                                    "to use magic. Who makes them? Where do they come from?",
                                    "How many types are there? What spells can they produce?",
                                    "All of these questions and more are unknown to us,",
                                    "but were once known by our ancestors. Legends tell us",
                                    "that in the past, mages could fashion runes almost at will.",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["But they cannot anymore?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "No, unfortunately not. Many years past, the wizards",
                                    "of Zamorak, the god of chaos, burned this tower to the ground.",
                                    "and all who were inside. To this day, we do not know why",
                                    "they did this terrible thing, but all of our research",
                                    "and our greatest magical minds were destroyed in one",
                                    "fell swoop. This is why I spend my time searching through",
                                    "the few remains of the glorious old tower. I hope to",
                                    "find something that will tell us more of the mysteries of",
                                    "the runes that we use daily, dwindling in supply",
                                    "with each use. I hope we may once again create our own",
                                    "runes, and the Wizards' Tower will return to its",
                                    "former position of glory!",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Right, I'll leave you to it."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[Some(format!("Goodbye, {}", player.get_username(cx)?))],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["How did you know my name?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Well, I AM the head wizard."]).await?;
                            return Ok(());
                        }
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(n), &["That's me, but why would you be doing that?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "The Duke of Lumbridge sent me to find...er, you..",
                                "I have a weird talisman that the Duke found.",
                                "He said the head wizard would be interested in it.",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Did he now? Well, that IS interesting.",
                                "Hand it over, then, adventurer - let me see what",
                                "all the hubbub is about. Just some crude amulet, I'll wager.",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Okay, here you go."]).await?;
                        if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::AIR_TALISMAN.id())? {
                            say(cx, Some(player), Some(n), &["Oh, I seem to have lost the talisman."]).await?;
                            npcsay(cx, Some(player), Some(n), &["Pity. If you happen to find it, bring it to me."])
                                .await?;
                            return Ok(());
                        }
                        mes(cx, &["You give the talisman to the wizard."])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                Some("Wow! This is incredible! Th-this talisman you brought me...".to_string()),
                                Some("it is the last piece of the puzzle. Finally! the legacy of our".to_string()),
                                Some("ancestors will return to us once more! I need time to".to_string()),
                                Some(format!("study this, {}, can you please perform", player.get_username(cx)?)),
                                Some("one task while I study this talisman? In the mighty city".to_string()),
                                Some("of Varrock, located north-east of here, there is".to_string()),
                                Some("a certain shop that sells magical runes. I have, in this".to_string()),
                                Some("package, all of the research I have done relating to runes".to_string()),
                                Some("but I require somebody to take them to a shopkeeper who".to_string()),
                                Some("can offer me his insights. Do this thing for me,".to_string()),
                                Some("bring back what he gives you, and if my suspicions are".to_string()),
                                Some("correct, I will let you in on one of the greatest".to_string()),
                                Some("secrets this world has ever known. It is a secret".to_string()),
                                Some("so powerful that it destroyed the original Wizards' Tower".to_string()),
                                Some(format!("many centuries ago! Do this thing for me, {}", player.get_username(cx)?)),
                                Some("and you will be rewarded.".to_string()),
                            ],
                        )
                        .await?;
                        let choice2: i32 = multi_player_strs(cx, player, &["Yes, certainly", "No, I'm busy."]).await?;
                        if choice2 == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Take this package to Varrock, the large city",
                                    "north of Lumbrdige. Aubury's rune shop is in the",
                                    "south-east quarter. He will give you a special item -",
                                    "bring it back to me and I will show you the mystery of runes.",
                                ],
                            )
                            .await?;
                            // The talisman may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::AIR_TALISMAN.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            mes(cx, &["The head wizard gives you a research package."])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::RESEARCH_PACKAGE.id(), 1)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[Some(format!("Best of luck with your quest, {}", player.get_username(cx)?))],
                            )
                            .await?;
                            player.set_quest_stage(
                                cx,
                                fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES,
                                2,
                            )?;
                        }
                    }
                    _ => {}
                }
            }
            2 => {
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RESEARCH_PACKAGE.id())? {
                    say(cx, Some(player), Some(n), &["I lost the research package"]).await?;
                    npcsay(cx, Some(player), Some(n), &["My my... I think I can pack up another one."]).await?;
                    if player.get_carried_items(cx)?.get_inventory(cx)?.get_free_slots(cx)? > 0 {
                        mes(cx, &["The head wizard gives you a research package."])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), Some(n), &["Be more careful this time"]).await?;
                        give(cx, Some(player), ItemId::RESEARCH_PACKAGE.id(), 1)?;
                    } else {
                        mes(
                            cx,
                            &["The head wizard tried to give you a research package, but your inventory was full."],
                        )?;
                        delay(cx, 3).await?;
                    }
                } else {
                    say(cx, Some(player), Some(n), &["What was I supposed to do with this package again?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Deliver it to Aubury's rune shop in Varrock please."]).await?;
                }
            }
            3 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        Some(format!("Ah, {}. How goes your quest?", player.get_username(cx)?)),
                        Some("Have you delivered the research package to my friend yet?".to_string()),
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Yes, I have. He gave me some research notes to pass on to you."])
                    .await?;
                npcsay(cx, Some(player), Some(n), &["May I have them?"]).await?;
                if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RESEARCH_NOTES.id())? {
                    say(cx, Some(player), Some(n), &["Er... I seem to have lost them."]).await?;
                    npcsay(cx, Some(player), Some(n), &["Sigh... go find them and return to me."]).await?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["Sure. I have them here."]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You have been nothing but helpful, adventurer.",
                        "In return, I can let you in on the secret of our research.",
                        "Many centuries ago, the wizards of the Wizards' Tower",
                        "learn the secret of creating runes, which allowed them",
                        "to cast magic very easily. But, when the tower was burnt",
                        "down, the secret of creating runes was lost with it...",
                        "Or so I thought. Some months ago, while searching these",
                        "ruins for information, I came upon a scroll that",
                        "made reference to a magical rock, deep in the ice fields",
                        "of the north. this rock was called the 'rune stone'",
                        "by those magicians who studied its powers.",
                        "Apparently, by simply breaking a chunk from it,",
                        "a rune could be fashioned and taken to certain",
                        "magical altars that were scattered across the land.",
                        "Now, this is an interesting little piece of history",
                        "but not much use to us since we do not have",
                        "access to this rune stone or these altars.",
                        "This is where you and Aubury come in.",
                        "A little while ago, Aubury discovered a parchment",
                        "detailing a teleportation spell that he had never",
                        "come across before. When cast, it took him",
                        "to a strange rock, yet it felt strangely",
                        "familiar. As I'm sure you have guessed, he had",
                        "discovered a spell to the mythical rune stone.",
                        "As soon as he told me of this, I saw the importance",
                        "of the find. For if we could find the altars",
                        "spoken of in the ancient texts, we would once",
                        "more be able to create runes as",
                        "our ancestors had done.",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["I'm still not sure how I fit into this little story of yours."])
                    .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You haven't guessed? The talisman you brought me",
                        "is a key to the elemental altar of air! When you hold",
                        "it, it directs you to the entrance of the long",
                        "forgotten Air Altar. By bringing pieces of the",
                        "rune stone to the Air Altar, you will be able",
                        "to fashion your own air runes. That's not all!",
                        "By finding other talismans similiar to this one,",
                        "you will eventually be able to craft every rune",
                        "that is available in this world, just as our",
                        "ancestors did. I cannot stress enough what a",
                        "find this is! Now, due to the risks involved",
                        "in letting this mighty power fall into the",
                        "wrong hands, I will try to keep the teleport",
                        "spell to the rune stone a closely guarded",
                        "secret. This means that, if any evil power",
                        "should discover the talismans required",
                        "to enter the elemental temples, we should be",
                        "able to prevent their access to the rune",
                        "stone. I know not where the altars are",
                        "located, nor do I know where the talismans",
                        "have been scattered, but I now return your",
                        "air talisman. Find the Air Altar and you will be able",
                        "to craft your blank runes into air runes at will.",
                        "Any time you wish to visit the rune stone,",
                        "speak to me or Aubury and we will open a",
                        "portal to that mystical place.",
                    ],
                )
                .await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["So, only you and Aubury know the teleport", "spell to the rune stone?"],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "No, there are others. When you speak",
                        "to them, they will know you and grant you access to",
                        "that place when asked. Use the air talisman to",
                        "locate the Air Altar and use any further talismans",
                        "you find to locate the other altars.",
                        "Now, my research notes, please?",
                    ],
                )
                .await?;
                // The notes may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RESEARCH_NOTES.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                mes(cx, &["You hand Sedridor the research notes."])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::AIR_TALISMAN.id(), 1)?;
                player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn aubury_dialog(cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? == 2 {
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RESEARCH_PACKAGE.id())? {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I've been sent here with a package for you.",
                        "It's from Sedridor, the head wizard at the Wizards' Tower.",
                    ],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["Really? Surely he can't have...", "Please... let me have it."])
                    .await?;
                mes(cx, &["You have Aubury the research package."])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "My gratitude, adventurer, for bringing me this research package.",
                        "Combined with the information I have already collated",
                        "regarding rune stones, I think we have finally",
                        "unlocked the power to... No..",
                        "I'm getting ahead of myself. Take this summary",
                        "of my research back to Sedridor in the basement of the",
                        "Wizards' Tower. He will know whether or not",
                        "to let you in on our little secret.",
                    ],
                )
                .await?;
                // The package may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RESEARCH_PACKAGE.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                give(cx, Some(player), ItemId::RESEARCH_NOTES.id(), 1)?;
                player.set_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES, 3)?;
                mes(cx, &["Aubury gives you his research notes."])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Now, I'm sure I can spare a couple of runes for",
                        "such a worthy cause as these notes.",
                        "Do you want me to teleport you back?",
                    ],
                )
                .await?;
                let choice: i32 = multi_player_strs(cx, player, &["Yes, please.", "No, thank you."]).await?;
                if choice == 0 {
                    player.teleport_i32_i32_bool(cx, 217, 685, true)?;
                }
            } else {
                say(cx, Some(player), Some(n), &["I had a package for you... But I lost it"]).await?;
                npcsay(cx, Some(player), Some(n), &["See if you can find another one and return to me"]).await?;
            }
        } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? == 3 {
            if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RESEARCH_NOTES.id())? {
                say(cx, Some(player), Some(n), &["I lost your research notes..."]).await?;
                npcsay(cx, Some(player), Some(n), &["I see. Here, I have another copy."]).await?;
                if player.get_carried_items(cx)?.get_inventory(cx)?.get_free_slots(cx)? > 0 {
                    mes(cx, &["Aubury hands you his research notes."])?;
                    delay(cx, 3).await?;
                    give(cx, Some(player), ItemId::RESEARCH_NOTES.id(), 1)?;
                } else {
                    mes(cx, &["Aubury tried to give you notes, but your inventory is full."])?;
                    delay(cx, 3).await?;
                }
            } else {
                say(cx, Some(player), Some(n), &["What am I to do with these notes?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Take them to Sedridor in the Wizards' Tower."]).await?;
            }
        } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES)? == (-1) {
            npcsay(cx, Some(player), Some(n), &["Senventior disthine molenko!"]).await?;
            player.get_cache(cx)?.set(cx, "essence_entrance", 0)?;
            player.teleport(cx, 695, 22)?;
        }
        Ok(())
    }
}
impl QuestInterface for RuneMysteries {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::RUNE_MYSTERIES);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Rune mysteries (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.rune_mysteries.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the rune mysteries quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.rune_mysteries.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            player.message(cx, Some("You now have access to the Runecraft skill!"))?;
            Ok(())
        })
    }
}
