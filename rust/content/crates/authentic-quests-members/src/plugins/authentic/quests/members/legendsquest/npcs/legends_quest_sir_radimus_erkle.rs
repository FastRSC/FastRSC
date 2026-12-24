// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestSirRadimusErkle.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::constants::skill::Skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::string_util;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;
use fastrsc_content_common::plugins::shared::model::xp_reward::XPReward;

pub struct LegendsQuestSirRadimusErkle {
    me: Weak<LegendsQuestSirRadimusErkle>,
}
impl LegendsQuestSirRadimusErkle {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestSirRadimusErkle>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestSirRadimusErkle { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestSirRadimusErkle> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn radimus_in_guild_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_GUILD.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    11 => {
                        if !player.get_cache(cx)?.has_key(cx, Some("legends_choose_reward"))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Welcome to the Legends Guild Main Hall.",
                                    "We have placed your Totem Pole as pride of place.",
                                    "All members of the Legends Guild will see it as they walk in.",
                                    "They will know that you were the person to bring it back.",
                                    "Congratulations, you're now a fully fledged member.",
                                    "I would like to to offer you some training.",
                                    "Which will increase your experience and abilities ",
                                    "In four areas.",
                                    "Would you like to train now?",
                                ],
                            )
                            .await?;
                            player.get_cache(cx)?.store(cx, Some("legends_choose_reward"), true)?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Hello again...", "Would you like to continue with your training?"],
                            )
                            .await?;
                        }
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Yes, I'll train now.", "No, I've got something else to do at the moment."],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[Some(format!(
                                    "You can choose {} area{} to increase your abilities in.",
                                    self.get_reward_claim_count(cx, player)?,
                                    (if self.get_reward_claim_count(cx, player)? > 1 {
                                        "s".to_string()
                                    } else {
                                        "".to_string()
                                    })
                                ))],
                            )
                            .await?;
                            Box::pin(self.radimus_in_guild_dialogue(cx, player, n, RadimusInGuild::SKILL_MENU_ONE))
                                .await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["No, I've got something else to do at the moment."])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    Some(player.get_text(cx, "LegendsQuestSirRadimusErkleVeryWellYoungOne")?),
                                    Some("Return when you are able, but don't leave it too long.".to_string()),
                                    Some("You'll benefit alot from this training.".to_string()),
                                    Some("Now, do excuse me while, I have other things to attend to.".to_string()),
                                    Some("Do feel free to explore the rest of the building.".to_string()),
                                ],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        if self.do_combat_odyssey(cx, player, n).await? {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(n), &["Hello there! How are you enjoying the Legends Guild?"])
                            .await?;
                        mes_npc_strs(cx, Some(n), &["Radimus looks busy..."])?;
                        delay(cx, 2).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Excuse me a moment won't you.", "Do feel free to explore the rest of the building."],
                        )
                        .await?;
                    }
                    _ => {}
                }
            }
            match c_id {
                RadimusInGuild::SKILL_MENU_ONE => {
                    let menu_one: i32 = multi_player_strs(
                        cx,
                        player,
                        &["* Attack *", "* Defense * ", "* Strength * ", "--- Go to Skill Menu 2 ----"],
                    )
                    .await?;
                    if menu_one == 0 {
                        Box::pin(self.skill_reward(cx, player, n, skill::attack(cx)?)).await?;
                    } else if menu_one == 1 {
                        Box::pin(self.skill_reward(cx, player, n, skill::defense(cx)?)).await?;
                    } else if menu_one == 2 {
                        Box::pin(self.skill_reward(cx, player, n, skill::strength(cx)?)).await?;
                    } else if menu_one == 3 {
                        Box::pin(self.radimus_in_guild_dialogue(cx, player, n, RadimusInGuild::SKILL_MENU_TWO)).await?;
                    }
                }
                RadimusInGuild::SKILL_MENU_TWO => {
                    let menu_two: i32 = multi_player_strs(
                        cx,
                        player,
                        &["* Hits * ", "* Prayer * ", "* Magic *", "--- Go to Skill Menu 3  ----"],
                    )
                    .await?;
                    if menu_two == 0 {
                        Box::pin(self.skill_reward(cx, player, n, skill::hits(cx)?)).await?;
                    } else if menu_two == 1 {
                        Box::pin(self.skill_reward(cx, player, n, skill::prayer(cx)?)).await?;
                    } else if menu_two == 2 {
                        Box::pin(self.skill_reward(cx, player, n, skill::magic(cx)?)).await?;
                    } else if menu_two == 3 {
                        Box::pin(self.radimus_in_guild_dialogue(cx, player, n, RadimusInGuild::SKILL_MENU_THREE))
                            .await?;
                    }
                }
                RadimusInGuild::SKILL_MENU_THREE => {
                    let menu_three: i32 = multi_player_strs(
                        cx,
                        player,
                        &["* Woodcutting * ", "* Crafting * ", "* Smithing * ", "--- Go to Skill Menu 4 ----"],
                    )
                    .await?;
                    if menu_three == 0 {
                        Box::pin(self.skill_reward(cx, player, n, skill::woodcutting(cx)?)).await?;
                    } else if menu_three == 1 {
                        Box::pin(self.skill_reward(cx, player, n, skill::crafting(cx)?)).await?;
                    } else if menu_three == 2 {
                        Box::pin(self.skill_reward(cx, player, n, skill::smithing(cx)?)).await?;
                    } else if menu_three == 3 {
                        Box::pin(self.radimus_in_guild_dialogue(cx, player, n, RadimusInGuild::SKILL_MENU_FOUR))
                            .await?;
                    }
                }
                RadimusInGuild::SKILL_MENU_FOUR => {
                    let menu_four: i32 = multi_player_strs(
                        cx,
                        player,
                        &["* Herblaw *", "* Agility *", "* Thieving *", "--- Go to Skill Menu 1 ----"],
                    )
                    .await?;
                    if menu_four == 0 {
                        Box::pin(self.skill_reward(cx, player, n, skill::herblaw(cx)?)).await?;
                    } else if menu_four == 1 {
                        Box::pin(self.skill_reward(cx, player, n, skill::agility(cx)?)).await?;
                    } else if menu_four == 2 {
                        Box::pin(self.skill_reward(cx, player, n, skill::thieving(cx)?)).await?;
                    } else if menu_four == 3 {
                        Box::pin(self.radimus_in_guild_dialogue(cx, player, n, RadimusInGuild::SKILL_MENU_ONE)).await?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub fn get_reward_claim_count(&self, cx: &Cx, player: Player) -> Result<i32> {
        let mut reward_count: i32 = 4;
        if player.get_cache(cx)?.has_key(cx, Some("legends_reward_claimed"))? {
            reward_count = player.get_cache(cx)?.get_int(cx, "legends_reward_claimed")?;
        }
        return Ok(reward_count);
    }
    pub fn update_reward_claim_count(&self, cx: &Cx, player: Player) -> Result<()> {
        if !player.get_cache(cx)?.has_key(cx, Some("legends_reward_claimed"))? {
            player.get_cache(cx)?.set(cx, "legends_reward_claimed", 3)?;
        } else {
            let left_to_claim: i32 = player.get_cache(cx)?.get_int(cx, "legends_reward_claimed")?;
            player.get_cache(cx)?.set(cx, "legends_reward_claimed", left_to_claim - 1)?;
        }
        Ok(())
    }
    pub async fn skill_reward(&self, cx: &Cx, player: Player, n: Npc, skill: Skill) -> Result<()> {
        let orig_xp_reward: Rc<XPReward> =
            nn(&nn(&cx.statics::<QuestStatics>()?.legends_quest.get().reward(cx)?)?.get_xp_rewards(cx)?)?.get(0)?;
        let xp_reward: Rc<XPReward> = orig_xp_reward.copy_to(cx, skill)?;
        inc_stat(
            cx,
            player,
            nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
            xp_reward.get_base_xp(cx)?,
            xp_reward.get_var_xp(cx)?,
        )?;
        self.update_reward_claim_count(cx, player)?;
        player.message(
            cx,
            Some(&format!(
                "You receive some training and increase experience to your {}.",
                jstr(&string_util::convert_to_title_case(cx, Some(&skill.name(cx)?))?)
            )),
        )?;
        if self.get_reward_claim_count(cx, player)? == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Right, that's all the training I can offer.! ",
                    "Hope you're happy with your new skills.",
                    "Excuse me now won't you ?",
                    "Do feel free to explore the rest of the building.",
                ],
            )
            .await?;
            player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST).await?;
        } else {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[Some(format!(
                    "You can choose {} area{} to increase your abilities in.",
                    self.get_reward_claim_count(cx, player)?,
                    (if self.get_reward_claim_count(cx, player)? > 1 { "s".to_string() } else { "".to_string() })
                ))],
            )
            .await?;
            Box::pin(self.radimus_in_guild_dialogue(cx, player, n, RadimusInGuild::SKILL_MENU_ONE)).await?;
        }
        Ok(())
    }
    pub async fn radimus_in_house_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_HOUSE.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    0 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                Some(player.get_text(cx, "LegendsQuestSirRadimusErkleGoodDayToYou")?),
                                Some("No doubt you are keen to become a member of the Legends Guild ?".to_string()),
                            ],
                        )
                        .await?;
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Yes actually, what's involved?", "Maybe some other time.", "Who are you?"],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            /* START LEGENDS QUEST */
                            say(cx, Some(player), Some(n), &["Yes actually, what's involved ?"]).await?;
                            Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::WHATS_INVOLVED))
                                .await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["Maybe some other time."]).await?;
                            Box::pin(self.radimus_in_house_dialogue(
                                cx,
                                player,
                                n,
                                RadimusInHouse::MAYBE_SOME_OTHER_TIME,
                            ))
                            .await?;
                        } else if menu == 2 {
                            say(cx, Some(player), Some(n), &["Who are you?"]).await?;
                            Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::WHO_ARE_YOU))
                                .await?;
                        }
                    }
                    1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 => {
                        npcsay(cx, Some(player), Some(n), &["Hello there, how is the quest going?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RADIMUS_SCROLLS.id(),
                            Some(false),
                        )? || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RADIMUS_SCROLLS_COMPLETE.id(),
                            Some(false),
                        )? {
                            Box::pin(self.radimus_in_house_dialogue(
                                cx,
                                player,
                                n,
                                RadimusInHouse::SAME_MENU_HAS_SCROLLS,
                            ))
                            .await?;
                        } else {
                            Box::pin(self.radimus_in_house_dialogue(
                                cx,
                                player,
                                n,
                                RadimusInHouse::SAME_MENU_NO_SCROLLS,
                            ))
                            .await?;
                        }
                    }
                    11 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hello again, go through to the main Legends Guild Hall,",
                                "I'll meet you in there. ",
                                "And we can discuss your reward !",
                            ],
                        )
                        .await?;
                    }
                    -1 => {
                        if self.do_combat_odyssey(cx, player, n).await? {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(n), &["Hello there! How are you enjoying the Legends Guild?"])
                            .await?;
                        mes_npc_strs(cx, Some(n), &["Radimus looks busy..."])?;
                        delay(cx, 2).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Excuse me a moment won't you.", "Do feel free to explore the rest of the building."],
                        )
                        .await?;
                    }
                    _ => {}
                }
            }
            match c_id {
                RadimusInHouse::WHATS_INVOLVED => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well, you need to complete a quest for us.",
                            "You need to map an area called the Kharazi Jungle",
                            "It is the unexplored southern part of Karamja Island.",
                            "You also need to befriend a native from the Kharazi tribe",
                            "in order to get a gift or token of friendship.",
                            "We want to display it in the Legends Guild Main hall.",
                            "Are you interested in this quest?",
                        ],
                    )
                    .await?;
                    let quest_menu: i32 =
                        multi(cx, player, Some(n), &["Yes, it sounds great!", "Not just at the moment."]).await?;
                    if quest_menu == 0 {
                        /* START LEGENDS QUEST */
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Excellent!", "Ok, you'll need this starting map of the Kharazi Jungle."],
                        )
                        .await?;
                        player.message(cx, Some("Grand Vizier Erkle gives you some notes and a map."))?;
                        give(cx, Some(player), ItemId::RADIMUS_SCROLLS.id(), 1)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Complete this map when you get to the Kharazi Jungle.",
                                "It's towards the southern most part of Karamja.",
                                "You'll need additional papyrus and charcoal to complete the map.",
                                "There are three different sectors of the Kharazi jungle to map.",
                            ],
                        )
                        .await?;
                        mes(cx, &["Radimus shuffles around the back of his desk."])?;
                        delay(cx, 2).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "It is likely to be very tough going.",
                                "You'll need an axe and a machette to cut through ",
                                "the dense Kharazi jungle,collect a machette from the ",
                                "cupboard before you leave. Bring back some sort of token ",
                                "which we can display in the Guild.",
                                "And very good luck to you !",
                            ],
                        )
                        .await?;
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, 1)?;
                    } else if quest_menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Very well, if you change your mind, please come back and see me."],
                        )
                        .await?;
                    }
                }
                RadimusInHouse::MAYBE_SOME_OTHER_TIME => {
                    npcsay(cx, Some(player), Some(n), &["Ok, as you wish..."]).await?;
                }
                RadimusInHouse::WHO_ARE_YOU => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "My name is Radimus Erkle, I am the Grand Vizier of the Legends Guild.",
                            "Are you interested in becoming a member?",
                        ],
                    )
                    .await?;
                    let opt: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Yes actually, what's involved?", "Maybe some other time."],
                    )
                    .await?;
                    //do not send over
                    if opt == 0 {
                        say(cx, Some(player), Some(n), &["Yes actually, what's involved ?"]).await?;
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::WHATS_INVOLVED)).await?;
                    } else if opt == 1 {
                        say(cx, Some(player), Some(n), &["Maybe some other time."]).await?;
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::MAYBE_SOME_OTHER_TIME))
                            .await?;
                    }
                }
                RadimusInHouse::SAME_MENU_HAS_SCROLLS => {
                    let option: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "It's Ok, but I have forgotten what to do.",
                            "I need another machete.",
                            "I've run out of Charcoal.",
                            "I've run out of Papyrus.",
                            "I've completed the quest.",
                        ],
                    )
                    .await?;
                    if option == 0 {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::FORGOTTEN_WHAT_TO_DO))
                            .await?;
                    } else if option == 1 {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::ANOTHER_MACHETE))
                            .await?;
                    } else if option == 2 {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::CHARCOAL)).await?;
                    } else if option == 3 {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::PAPYRUS)).await?;
                    } else if option == 4 {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::IVE_COMPLETED_QUEST))
                            .await?;
                    }
                }
                RadimusInHouse::SAME_MENU_NO_SCROLLS => {
                    let my_menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "Terrible, I lost my map of the Kharazi Jungle.",
                            "It's Ok, but I have forgotten what to do.",
                            "Great, but I need another machete.",
                            "I've run out of Charcoal.",
                            "I've run out of Papyrus.",
                        ],
                    )
                    .await?;
                    //do not send over
                    if my_menu == 0 {
                        say(cx, Some(player), Some(n), &["Terrible, I lost my map of the Kharazi Jungle."]).await?;
                        Box::pin(self.radimus_in_house_dialogue(
                            cx,
                            player,
                            n,
                            RadimusInHouse::LOST_KHARAZI_JUNGLE_MAP,
                        ))
                        .await?;
                    } else if my_menu == 1 {
                        say(cx, Some(player), Some(n), &["It's Ok, but I have forgotten what to do."]).await?;
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::FORGOTTEN_WHAT_TO_DO))
                            .await?;
                    } else if my_menu == 2 {
                        say(cx, Some(player), Some(n), &["I need another machete."]).await?;
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::ANOTHER_MACHETE))
                            .await?;
                    } else if my_menu == 3 {
                        say(cx, Some(player), Some(n), &["I've run out of Charcoal."]).await?;
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::CHARCOAL)).await?;
                    } else if my_menu == 4 {
                        say(cx, Some(player), Some(n), &["I've run out of Papyrus."]).await?;
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::PAPYRUS)).await?;
                    }
                }
                RadimusInHouse::FORGOTTEN_WHAT_TO_DO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Tut! How forgetful!",
                            "You need to find a way into the Kharazi jungle, ",
                            "Then you need to explore and map that entire area.",
                            "While you're there, you need to make contact with any jungle natives.",
                            "Bring back a tribal gift from the natives",
                            "so that we can display it in the Legends Guild.",
                            "I hope that answers your question!",
                        ],
                    )
                    .await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RADIMUS_SCROLLS.id(), Some(false))?
                        || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RADIMUS_SCROLLS_COMPLETE.id(),
                            Some(false),
                        )?
                    {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_HAS_SCROLLS))
                            .await?;
                    } else {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_NO_SCROLLS))
                            .await?;
                    }
                }
                RadimusInHouse::ANOTHER_MACHETE => {
                    npcsay(cx, Some(player), Some(n), &["Well, just get another one from the cupboard."]).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RADIMUS_SCROLLS.id(), Some(false))?
                        || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RADIMUS_SCROLLS_COMPLETE.id(),
                            Some(false),
                        )?
                    {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_HAS_SCROLLS))
                            .await?;
                    } else {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_NO_SCROLLS))
                            .await?;
                    }
                }
                RadimusInHouse::CHARCOAL => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well, get some more!", "Be proactive and get some more from somewhere."],
                    )
                    .await?;
                    mes(cx, &["Sir Radimus mutters under his breath."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["It's hardly legendary if you fail a quest", "because you can't find some charcoal!"],
                    )
                    .await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RADIMUS_SCROLLS.id(), Some(false))?
                        || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RADIMUS_SCROLLS_COMPLETE.id(),
                            Some(false),
                        )?
                    {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_HAS_SCROLLS))
                            .await?;
                    } else {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_NO_SCROLLS))
                            .await?;
                    }
                }
                RadimusInHouse::PAPYRUS => {
                    npcsay(cx, Some(player), Some(n), &["Well, get some more!", "Be proactive and try to find some!"])
                        .await?;
                    mes(cx, &["Sir Radimus mutters under his breath."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["It's hardly legendary if you fail a quest", "because you can't find some papyrus!"],
                    )
                    .await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RADIMUS_SCROLLS.id(), Some(false))?
                        || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::RADIMUS_SCROLLS_COMPLETE.id(),
                            Some(false),
                        )?
                    {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_HAS_SCROLLS))
                            .await?;
                    } else {
                        Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_NO_SCROLLS))
                            .await?;
                    }
                }
                RadimusInHouse::IVE_COMPLETED_QUEST => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well, if you have, show me the gift the Kharazi people gave you !",
                            "Becoming a legend is more than just fighting you know.",
                            "It also requires some carefull diplomacy and problem solving.",
                            "Also complete the map of Kharazi jungle",
                            "and we will admit you to the Guild.",
                        ],
                    )
                    .await?;
                    Box::pin(self.radimus_in_house_dialogue(cx, player, n, RadimusInHouse::SAME_MENU_HAS_SCROLLS))
                        .await?;
                }
                RadimusInHouse::LOST_KHARAZI_JUNGLE_MAP => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "That is awful, well, luckily I have a copy here.",
                            "But I need to charge you a copy fee of 30 gold pieces.",
                        ],
                    )
                    .await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 30)? {
                        npcsay(cx, Some(player), Some(n), &["Do you agree to pay?"]).await?;
                        let pay: i32 =
                            multi(cx, player, Some(n), &["Yes, I'll pay for it.", "No, I won't pay for it."]).await?;
                        if pay == 0 {
                            player.message(cx, Some("You hand over 30 gold coins."))?;
                            // The coins may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 30)?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            give(cx, Some(player), ItemId::RADIMUS_SCROLLS.id(), 1)?;
                            npcsay(cx, Some(player), Some(n), &["Ok, please don't lose this one.."]).await?;
                        } else if pay == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well, that's your decision, of course... ",
                                    "but you won't be able to complete the quest without it.",
                                    "Excuse, me now won't you, I have other business to attend to.",
                                ],
                            )
                            .await?;
                            Box::pin(self.radimus_in_house_dialogue(
                                cx,
                                player,
                                n,
                                RadimusInHouse::SAME_MENU_NO_SCROLLS,
                            ))
                            .await?;
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["It looks as if you don't have the funds for it at the moment.", "How irritating..."],
                        )
                        .await?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn do_combat_odyssey(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        if nn(&config(cx)?)?.want_combat_odyssey(cx)? {
            if (((CombatOdyssey::get_intro_stage(cx, player)? >= CombatOdyssey::MET_BIGGUM)
                || (CombatOdyssey::get_intro_stage(cx, player)? == CombatOdyssey::IN_PROGRESS))
                && (!nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::BIGGUM_FLODROT.id())?))
                && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BIGGUM_FLODROT.id())?)
            {
                CombatOdyssey::recover_biggum(cx, player).await?;
                return Ok(true);
            }
            if CombatOdyssey::get_intro_stage(cx, player)? != CombatOdyssey::IN_PROGRESS {
                CombatOdyssey::radimus_dialog(cx, player, npc).await?;
                return Ok(true);
            } else {
                let current_tier: i32 = CombatOdyssey::get_current_tier(cx, player)?;
                if ((((((current_tier == 9) || (current_tier == 10)) || (current_tier == 11)) || (current_tier == 12))
                    || (current_tier == 13))
                    && CombatOdyssey::is_tier_completed(cx, player)?)
                    && (!CombatOdyssey::biggum_missing(cx).await?)
                {
                    CombatOdyssey::radimus_dialog(cx, player, npc).await?;
                    return Ok(true);
                }
            }
        }
        return Ok(false);
    }
}
impl QuestInterface for LegendsQuestSirRadimusErkle {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::LEGENDS_QUEST);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Legend's Quest (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.legends_quest.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("@gre@Well done - you have completed the Legends Guild Quest!"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.legends_quest.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            delay(cx, 3).await?;
            /* REMOVE QUEST CACHES **/
            let caches: Arr<String> = arr![
                "gujuo_potion".to_string(),
                "JUNGLE_EAST".to_string(),
                "JUNGLE_MIDDLE".to_string(),
                "JUNGLE_WEST".to_string(),
                "already_cast_holy_spell".to_string(),
                "ran_from_2nd_nezi".to_string(),
                "legends_choose_reward".to_string(),
                "legends_reward_claimed".to_string(),
                "ancient_wall_runes".to_string(),
                "gave_glowing_dagger".to_string(),
                "met_spirit".to_string(),
                "cavernous_opening".to_string(),
                "viyeldi_companions".to_string(),
                "killed_viyeldi".to_string(),
                "legends_wooden_beam".to_string(),
                "rewarded_totem".to_string(),
                "holy_water_neiz".to_string(),
                "crafted_totem_pole".to_string(),
            ];
            for s in caches.to_vec() {
                if player.get_cache(cx)?.has_key(cx, Some(&s))? {
                    player.get_cache(cx)?.remove(cx, Some(&s))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for LegendsQuestSirRadimusErkle {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_HOUSE.id())
            || (n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_GUILD.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_HOUSE.id() {
                self.radimus_in_house_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_GUILD.id() {
                self.radimus_in_guild_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for LegendsQuestSirRadimusErkle {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, item: Item) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_HOUSE.id())
            && (((item.get_catalog_id(cx)? == ItemId::RADIMUS_SCROLLS_COMPLETE.id())
                || (item.get_catalog_id(cx)? == ItemId::GILDED_TOTEM_POLE.id()))
                || (item.get_catalog_id(cx)? == ItemId::TOTEM_POLE.id())));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_HOUSE.id())
                && (item.get_catalog_id(cx)? == ItemId::GILDED_TOTEM_POLE.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 11 {
                    npcsay(cx, Some(player), Some(n), &["Go through to the main Legends Guild and I will join you."])
                        .await?;
                    return Ok(());
                }
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 10 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[Some(player.get_text(cx, "LegendsQuestSirRadimusErkleThisIsTrulyAmazing")?)],
                    )
                    .await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::RADIMUS_SCROLLS_COMPLETE.id(),
                        Some(false),
                    )? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "However, I need you to complete the map of the ,",
                                "Kharazi Jungle before your quest is complete.",
                            ],
                        )
                        .await?;
                    } else {
                        mes_npc_strs(cx, Some(n), &["Radimus Erkle orders some guards to take the totem pole,"])?;
                        delay(cx, 2).await?;
                        mes_npc_strs(cx, Some(n), &["into the main Legends Hall."])?;
                        delay(cx, 2).await?;
                        // The totem pole may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "That will take pride of place in the Legends Guild ",
                                "As a reminder of your quest to gain entry.",
                                "And so that many other great adventurers can admire your bravery.",
                                "Well, it seems that you have completed the tasks I set you.",
                                "That map of the Kharazi jungle will be very helpful in future.",
                                "Congratulations, welcome to the Legends Guild.",
                                "Go through to the main Legends Guild building ",
                                "and I will join you shortly.",
                            ],
                        )
                        .await?;
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::LEGENDS_QUEST,
                            11,
                        )?;
                    }
                } else {
                    player.message(cx, Some("You have not completed this quest - submitting bug abuse."))?;
                }
            } else if (n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_HOUSE.id())
                && (item.get_catalog_id(cx)? == ItemId::TOTEM_POLE.id())
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hmmm, well, it is very impressive.",
                        "Especially since it looks very heavy...",
                        "However, it lacks a certain authenticity,",
                        "my guess is that you made it.",
                        "But I'm not sure why.",
                        "We would like to have a really nice display object",
                        "to put on display in the Legends Guild main hall.",
                        "Do you think you could get something more authentic ?",
                    ],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::SIR_RADIMUS_ERKLE_HOUSE.id())
                && (item.get_catalog_id(cx)? == ItemId::RADIMUS_SCROLLS_COMPLETE.id())
            {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        Some(player.get_text(cx, "LegendsQuestSirRadimusErkleWellDoneVeryWellDone")?),
                        Some("However, you'll probably need it while you search".to_string()),
                        Some("for natives of the Kharazi tribe in the Kharazi jungle.".to_string()),
                        Some("Remember, we want a very special token of friendship from them.".to_string()),
                        Some("To place in the Legends Guild.".to_string()),
                        Some("I'll take the map off your hands once we get the ".to_string()),
                        Some("proof that you have met the natives.".to_string()),
                    ],
                )
                .await?;
            }
            Ok(())
        })
    }
}
pub struct RadimusInHouse {
    me: Weak<RadimusInHouse>,
}
impl RadimusInHouse {
    pub const WHATS_INVOLVED: i32 = 0;
    pub const MAYBE_SOME_OTHER_TIME: i32 = 1;
    pub const WHO_ARE_YOU: i32 = 2;
    pub const SAME_MENU_HAS_SCROLLS: i32 = 3;
    pub const FORGOTTEN_WHAT_TO_DO: i32 = 4;
    pub const ANOTHER_MACHETE: i32 = 5;
    pub const CHARCOAL: i32 = 6;
    pub const PAPYRUS: i32 = 7;
    pub const IVE_COMPLETED_QUEST: i32 = 8;
    pub const SAME_MENU_NO_SCROLLS: i32 = 9;
    pub const LOST_KHARAZI_JUNGLE_MAP: i32 = 10;
    pub fn new(cx: &Cx) -> Result<Rc<RadimusInHouse>> {
        Ok(Rc::new_cyclic(|me| RadimusInHouse { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RadimusInHouse> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct RadimusInGuild {
    me: Weak<RadimusInGuild>,
}
impl RadimusInGuild {
    pub const SKILL_MENU_ONE: i32 = 0;
    pub const SKILL_MENU_TWO: i32 = 1;
    pub const SKILL_MENU_THREE: i32 = 2;
    pub const SKILL_MENU_FOUR: i32 = 3;
    pub fn new(cx: &Cx) -> Result<Rc<RadimusInGuild>> {
        Ok(Rc::new_cyclic(|me| RadimusInGuild { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RadimusInGuild> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
