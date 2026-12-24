// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestGuildGuard.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestGuildGuard {
    me: Weak<LegendsQuestGuildGuard>,
}
impl LegendsQuestGuildGuard {
    pub const MITHRIL_GATES: i32 = 1079;
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestGuildGuard>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestGuildGuard { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestGuildGuard> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn legends_guard_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::LEGENDS_GUILD_GUARD.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    0 => {
                        /* Not started Legends Quest */
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[Some(player.get_text(cx, "LegendsQuestGuildGuardYesHowCanIHelpYou")?)],
                        )
                        .await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "What is this place?",
                                "How do I get in here?",
                                "Can I speak to someone in charge?",
                                "It's Ok thanks.",
                            ],
                        )
                        .await?;
                        if menu == 0 {
                            Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::WHAT_IS_THIS_PLACE))
                                .await?;
                        } else if menu == 1 {
                            Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::HOW_DO_I_GET_IN_HERE))
                                .await?;
                        } else if menu == 2 {
                            Box::pin(self.legends_guard_dialogue(
                                cx,
                                player,
                                n,
                                LegendsGuard::CAN_I_SPEAK_TO_SOMEONE_IN_CHARGE,
                            ))
                            .await?;
                        } else if menu == 3 {
                            Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::ITS_OK_THANKS)).await?;
                        }
                    }
                    1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 => {
                        player.message(cx, Some("A guard nods at you as you walk past."))?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[Some(player.get_text(cx, "LegendsQuestGuildGuardHopeTheQuestIsGoingWell")?)],
                        )
                        .await?;
                    }
                    11 | -1 => {
                        player.message(cx, Some("The guards Salute you as you walk past."))?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["! ! ! Attention ! ! !", "Legends Guild Member Approaching"],
                        )
                        .await?;
                        self.open_gates(cx, player)?;
                    }
                    _ => {}
                }
            }
            match c_id {
                LegendsGuard::WHAT_IS_THIS_PLACE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            Some(player.get_text(cx, "LegendsQuestGuildGuardThisIsTheLegendsGuild")?),
                            Some("Legendary RuneScape citizens are invited on a quest".to_string()),
                            Some("in order to become members of the guild.".to_string()),
                        ],
                    )
                    .await?;
                    let opt: i32 =
                        multi(cx, player, Some(n), &["Can I go on the quest?", "What kind of quest is it?"]).await?;
                    if opt == 0 {
                        Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::CAN_I_GO_ON_THE_QUEST))
                            .await?;
                    } else if opt == 1 {
                        Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::WHAT_KIND_OF_QUEST_IS_IT))
                            .await?;
                    }
                }
                LegendsGuard::HOW_DO_I_GET_IN_HERE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            Some(player.get_text(cx, "LegendsQuestGuildGuardHowDoIGetInHereWell")?),
                            Some("you'll need to be a legendary citizen of RuneScape.".to_string()),
                            Some("If you want to use the Legends Hall, ".to_string()),
                            Some("you'll be invited to complete a quest.".to_string()),
                            Some("Once you have completed that Quest,".to_string()),
                            Some("you'll be a fully fledged member of the Guild.".to_string()),
                        ],
                    )
                    .await?;
                    let opt2: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["What is this place?", "Can I speak to someone in charge?", "Can I go on the quest?"],
                    )
                    .await?;
                    if opt2 == 0 {
                        Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::WHAT_IS_THIS_PLACE)).await?;
                    } else if opt2 == 1 {
                        Box::pin(self.legends_guard_dialogue(
                            cx,
                            player,
                            n,
                            LegendsGuard::CAN_I_SPEAK_TO_SOMEONE_IN_CHARGE,
                        ))
                        .await?;
                    } else if opt2 == 2 {
                        Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::CAN_I_GO_ON_THE_QUEST))
                            .await?;
                    }
                }
                LegendsGuard::CAN_I_SPEAK_TO_SOMEONE_IN_CHARGE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            Some(player.get_text(cx, "LegendsQuestGuildGuardCanISpeakToSomeoneInChargeWell")?),
                            Some("Radimus Erkle is the Grand Vizier of the Legends Guild.".to_string()),
                            Some("He's a very busy man.".to_string()),
                            Some("And he'll only talk to those people eligible for the quest.".to_string()),
                        ],
                    )
                    .await?;
                    let opt3: i32 =
                        multi(cx, player, Some(n), &["Can I go on the quest?", "What kind of quest is it?"]).await?;
                    if opt3 == 0 {
                        Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::CAN_I_GO_ON_THE_QUEST))
                            .await?;
                    } else if opt3 == 1 {
                        Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::WHAT_KIND_OF_QUEST_IS_IT))
                            .await?;
                    }
                }
                LegendsGuard::ITS_OK_THANKS => {
                    npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "LegendsQuestGuildGuardVeryWell")?)])
                        .await?;
                }
                LegendsGuard::CAN_I_GO_ON_THE_QUEST => {
                    mes(cx, &["The guard gets out a scroll of paper and starts looking through it."])?;
                    delay(cx, 3).await?;
                    if (((((player.get_quest_points(cx)? >= 107)
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)?
                            == (-1)))
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)?
                            == (-1)))
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == (-1)))
                        && (player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                            == (-1)))
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATERFALL_QUEST)?
                            == (-1))
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well, it looks as if you are eligable for the quest.",
                                "Grand Vizier Erkle will give you the details about the quest.",
                                "You can go and talk to him about it if you like?",
                            ],
                        )
                        .await?;
                        let opt4: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Who is Grand Vizier Erkle?",
                                "Yes, I'd like to talk to Grand Vizier Erkle.",
                                "Some other time perhaps.",
                            ],
                        )
                        .await?;
                        if opt4 == 0 {
                            Box::pin(self.legends_guard_dialogue(
                                cx,
                                player,
                                n,
                                LegendsGuard::WHO_IS_GRAND_VIZIER_ERKLE,
                            ))
                            .await?;
                        } else if opt4 == 1 {
                            Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::LIKE_TO_TALK_TO_GVE))
                                .await?;
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I'm very sorry,",
                                "But you need to complete more quests before you qualify.",
                                "You also need to have 107 quest points.",
                            ],
                        )
                        .await?;
                        let deny_menu: i32 =
                            multi(cx, player, Some(n), &["Which quests do I need to complete?", "Ok thanks."]).await?;
                        if deny_menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["You need to complete the..."]).await?;
                            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::HEROS_QUEST)?
                                != (-1)
                            {
                                npcsay(cx, Some(player), Some(n), &["Hero's Quest."]).await?;
                            }
                            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)?
                                != (-1)
                            {
                                npcsay(cx, Some(player), Some(n), &["Family Crest Quest."]).await?;
                            }
                            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                                != (-1)
                            {
                                npcsay(cx, Some(player), Some(n), &["Shilo Village Quest."]).await?;
                            }
                            if player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                                != (-1)
                            {
                                npcsay(cx, Some(player), Some(n), &["Underground Pass Quest."]).await?;
                            }
                            if player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATERFALL_QUEST)?
                                != (-1)
                            {
                                npcsay(cx, Some(player), Some(n), &["Waterfall Quest."]).await?;
                            }
                            if (!player.get_config(cx)?.influence_instead_qp(cx)?)
                                && (player.get_quest_points(cx)? < 107)
                            {
                                npcsay(cx, Some(player), Some(n), &["You also need to have 107 Quest Points as well!"])
                                    .await?;
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "They don't call it the Legends Guild for nothing you know!",
                                    "Best of luck if you intend to become a member!",
                                ],
                            )
                            .await?;
                        } else if deny_menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["That's no problem...", "Best of luck if you intend to become a member!"],
                            )
                            .await?;
                        }
                    }
                }
                LegendsGuard::WHAT_KIND_OF_QUEST_IS_IT => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            Some(player.get_text(cx, "LegendsQuestGuildGuardWellToBeHonestImNotReallySure")?),
                            Some("You'll need to talk to Grand Vizier Erkle to find that out.".to_string()),
                        ],
                    )
                    .await?;
                    let opt4: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Can I go on the quest?", "Thanks for your help."],
                    )
                    .await?;
                    //do not send over
                    if opt4 == 0 {
                        say(cx, Some(player), Some(n), &["Can I go on the quest?"]).await?;
                        Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::CAN_I_GO_ON_THE_QUEST))
                            .await?;
                    } else if opt4 == 1 {
                        say(cx, Some(player), Some(n), &["Thanks for your help"]).await?;
                        npcsay(cx, Some(player), Some(n), &["You're welcome.."]).await?;
                        player.message(cx, Some("The Guard marches off on patrol again."))?;
                    }
                }
                LegendsGuard::WHO_IS_GRAND_VIZIER_ERKLE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "He is the head of the Legends Guild.",
                            "His full name is Radimus Erkle.",
                            "Would you like to talk to him about the quest?",
                        ],
                    )
                    .await?;
                    let opt5: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Yes, I'd like to talk to Grand Vizier Erkle.", "Some other time perhaps."],
                    )
                    .await?;
                    //do not send over
                    if opt5 == 0 {
                        say(cx, Some(player), Some(n), &["Yes, I'd like to talk to Grand Vizier Erkle."]).await?;
                        Box::pin(self.legends_guard_dialogue(cx, player, n, LegendsGuard::LIKE_TO_TALK_TO_GVE)).await?;
                    } else if opt5 == 1 {
                        say(cx, Some(player), Some(n), &["Some other time perhaps"]).await?;
                    }
                }
                LegendsGuard::LIKE_TO_TALK_TO_GVE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ok, very well...", "You need  to go into the building on the left, he's in his study."],
                    )
                    .await?;
                    player.message(cx, Some("The guard unlocks the gate and opens it for you."))?;
                    npcsay(cx, Some(player), Some(n), &["Good Luck!"]).await?;
                    self.open_gates(cx, player)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub fn open_gates(&self, cx: &Cx, player: Player) -> Result<()> {
        let the_gate: Option<GameObject> = nn(&player.get_world(cx)?.get_region_manager(cx)?)?
            .get_region(cx, Some(point::location(cx, 512, 550)?))?
            .get_game_object(cx, point::location(cx, 512, 550)?, player.into())?;
        // If the gate is already open, we don't want to do anything.
        if nn(&the_gate)?.get_id(cx)? == LegendsQuestGuildGuard::MITHRIL_GATES {
            changeloc(cx, the_gate, nn(&config(cx)?)?.game_tick(cx)? * 4, 181)?;
        }
        player.teleport(cx, 513, 549)?;
        Ok(())
    }
}
impl OpLocTrigger for LegendsQuestGuildGuard {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == LegendsQuestGuildGuard::MITHRIL_GATES);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == LegendsQuestGuildGuard::MITHRIL_GATES {
                if command == "open" {
                    if player.get_y(cx)? <= 550 {
                        changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 4, 181)?;
                        player.teleport(cx, 513, 552)?;
                        return Ok(());
                    }
                    let legends_guard: Option<Npc> =
                        ifnearvisnpc(cx, Some(player), NpcId::LEGENDS_GUILD_GUARD.id(), 5)?;
                    match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                        0 => {
                            if legends_guard.is_some() {
                                mes(cx, &["A nearby guard approaches you..."])?;
                                delay(cx, 2).await?;
                                nn(&legends_guard)?.initialize_talk_script(cx, player)?;
                            } else {
                                player.message(cx, Some("The guards is currently busy."))?;
                            }
                        }
                        1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 => {
                            if legends_guard.is_some() {
                                player.message(cx, Some("A guard nods at you as you walk past."))?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    legends_guard,
                                    &[Some(player.get_text(cx, "LegendsQuestGuildGuardHopeTheQuestIsGoingWell")?)],
                                )
                                .await?;
                            }
                            self.open_gates(cx, player)?;
                        }
                        11 | -1 => {
                            if legends_guard.is_some() {
                                player.message(cx, Some("The guards Salute you as you walk past."))?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    legends_guard,
                                    &["! ! ! Attention ! ! !", "Legends Guild Member Approaching"],
                                )
                                .await?;
                            }
                            self.open_gates(cx, player)?;
                        }
                        _ => {}
                    }
                } else if command == "search" {
                    mes(cx, &["The gates to the Legends Guild are made from wrought Mithril."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["A small path leads away up to a very grandiose building."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["To the left is a smaller out building, but it is no less impressive."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["All the buildings are set in wonderfully landscaped gardens."])?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("Two well dressed guards seem to be guarding the gate."))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for LegendsQuestGuildGuard {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::LEGENDS_GUILD_GUARD.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::LEGENDS_GUILD_GUARD.id() {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 0 {
                    mes(cx, &["You approach a nearby guard..."])?;
                    delay(cx, 2).await?;
                }
                self.legends_guard_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
pub struct LegendsGuard {
    me: Weak<LegendsGuard>,
}
impl LegendsGuard {
    pub const WHAT_IS_THIS_PLACE: i32 = 0;
    pub const HOW_DO_I_GET_IN_HERE: i32 = 1;
    pub const CAN_I_SPEAK_TO_SOMEONE_IN_CHARGE: i32 = 2;
    pub const ITS_OK_THANKS: i32 = 3;
    pub const CAN_I_GO_ON_THE_QUEST: i32 = 4;
    pub const WHAT_KIND_OF_QUEST_IS_IT: i32 = 5;
    pub const WHO_IS_GRAND_VIZIER_ERKLE: i32 = 6;
    pub const LIKE_TO_TALK_TO_GVE: i32 = 7;
    pub fn new(cx: &Cx) -> Result<Rc<LegendsGuard>> {
        Ok(Rc::new_cyclic(|me| LegendsGuard { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsGuard> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
