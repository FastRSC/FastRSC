// Translated from fastrsc/content/plugins/authentic/quests/members/shilovillage/ShiloVillageMosolRei.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/*
 * TODO:
 * the messages inside UndeadOnes a mist (possible to damage?)
 */
pub struct ShiloVillageMosolRei {
    me: Weak<ShiloVillageMosolRei>,
}
impl ShiloVillageMosolRei {
    pub fn new(cx: &Cx) -> Result<Rc<ShiloVillageMosolRei>> {
        Ok(Rc::new_cyclic(|me| ShiloVillageMosolRei { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ShiloVillageMosolRei> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn mosel_rei_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::MOSOL.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? {
                    -1 => {
                        say(cx, Some(player), Some(n), &["Greetings!"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hello Effendi,",
                                "We have removed the threat of Rashiliyia and even though",
                                "there are still some random outbreaks of undead activity,",
                                "we are more than able to deal with it.",
                                "You can now enter Shilo village.",
                                "Please follow me...",
                            ],
                        )
                        .await?;
                        let my_menu: i32 = multi_player_strs(
                            cx,
                            player,
                            &["Yes, OK, I'll go into the village!", "I think I'll see it some other time."],
                        )
                        .await?;
                        if my_menu == 0 {
                            player.message(cx, Some("Mosol leads you into the village."))?;
                            player.teleport(cx, 395, 851)?;
                            player.message(cx, Some("@yel@Mosol: Have a nice time!"))?;
                            player.message(
                                cx,
                                Some("Mosol leaves you by the gate and walks back out into the jungle."),
                            )?;
                        } else if my_menu == 1 {
                            player.message(cx, Some("You decide to stay where you are."))?;
                        }
                    }
                    0 => {
                        player.message(cx, Some("Mosol seems to be looking around very cautiously."))?;
                        player.message(cx, Some("He jumps a little when you approach and talk to him."))?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Run! Run for your life!", "Save yourself!", "I'll keep them back as long as I can..."],
                        )
                        .await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Why do I need to run?", "Yeah..Ok, I'm running!", "Who are you?"],
                        )
                        .await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Your very life is in danger!", "Rashiliyia has returned and we are all doomed!"],
                            )
                            .await?;
                            let menu3: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Rashiliyia? Who is she?", "What danger is there around here?"],
                            )
                            .await?;
                            if menu3 == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Rashiliyia? She is the Queen of the dead!",
                                        "She has returned and has bought a plague of undead with her.",
                                        "They now occupy our village and we have them trapped.",
                                        "We warn people like yourself to stay away!",
                                    ],
                                )
                                .await?;
                                let menu4: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &[
                                        "What can we do?",
                                        "Uh, it sounds nasty, just the kind of thing I want to avoid!",
                                    ],
                                )
                                .await?;
                                if menu4 == 0 {
                                    Box::pin(self.mosel_rei_dialogue(cx, player, n, MoselRei::WHAT_CAN_WE_DO)).await?;
                                    /*
                                     * STARTED SHILO VILLAGE QUEST!
                                     */
                                    player.update_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::SHILO_VILLAGE,
                                        1,
                                    )?;
                                } else if menu4 == 1 {
                                    mes(cx, &["Mosol casts a disaproving glance at you"])?;
                                    delay(cx, 3).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Quite right, bwana, please make all haste!",
                                            "Before your spine turns to water as we speak.",
                                        ],
                                    )
                                    .await?;
                                }
                            } else if menu3 == 1 {
                                Box::pin(self.mosel_rei_dialogue(cx, player, n, MoselRei::WHAT_DANGER_IS_THERE))
                                    .await?;
                            }
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["God speed to you my friend!"]).await?;
                        } else if menu == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I am Mosol Rei, a jungle warrior. ",
                                    "I used to live in this village.",
                                    "But it is too dangerous for you to stay around here!",
                                ],
                            )
                            .await?;
                            let menu2: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Mosol Rei, that's a nice name.", "What danger is there around here?"],
                            )
                            .await?;
                            if menu2 == 0 {
                                player.message(cx, Some("Mosol looks at you and shakes his head in bewilderment."))?;
                                npcsay(cx, Some(player), Some(n), &["Thanks! But you really should leave!"]).await?;
                            } else if menu2 == 1 {
                                Box::pin(self.mosel_rei_dialogue(cx, player, n, MoselRei::WHAT_DANGER_IS_THERE))
                                    .await?;
                            }
                        }
                    }
                    1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Oh are you still here?", "The undead seem to be getting stronger!"],
                        )
                        .await?;
                        let option: i32 =
                            multi(cx, player, Some(n), &["Why are the undead here?", "What can we do?"]).await?;
                        if option == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Rashiliyia! The Queen of the dead has risen!",
                                    "She is the mother of the undead creatures that roam this land.",
                                    "But I know nothing of the legend that surounds her",
                                ],
                            )
                            .await?;
                            let sub_opt: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Legend you say?", "I don't think this is something I can help with at the moment!"],
                            )
                            .await?;
                            if sub_opt == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Yes. I said it was a legend that I know nothing about."],
                                )
                                .await?;
                                let sub_opt2: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &[
                                        "Oh, Ok, sorry for bothering you",
                                        "Oh come on, you must know something!",
                                        "Maybe you know someone who does know something?",
                                    ],
                                )
                                .await?;
                                if sub_opt2 == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Ok, perhaps you'd like to be on your way now?"],
                                    )
                                    .await?;
                                } else if sub_opt2 == 1 {
                                    mes(cx, &["Mosol lowers his brows in deep concentration"])?;
                                    delay(cx, 3).await?;
                                    npcsay(cx, Some(player), Some(n), &["Well, let me have a think?"]).await?;
                                    mes(cx, &["He scratches his head."])?;
                                    delay(cx, 3).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Hmmm, there was something I think that might help...",
                                            "No, sorry, it's gone.",
                                        ],
                                    )
                                    .await?;
                                    let sub_opt3: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &[
                                            "Maybe you know someone who does know something?",
                                            "Oh, Ok, sorry for bothering you",
                                        ],
                                    )
                                    .await?;
                                    if sub_opt3 == 0 {
                                        Box::pin(self.mosel_rei_dialogue(
                                            cx,
                                            player,
                                            n,
                                            MoselRei::SOMEONE_WHO_DOES_KNOW,
                                        ))
                                        .await?;
                                    } else if sub_opt3 == 1 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &["Ok, perhaps you'd like to be on your way now?"],
                                        )
                                        .await?;
                                    }
                                } else if sub_opt2 == 2 {
                                    Box::pin(self.mosel_rei_dialogue(cx, player, n, MoselRei::SOMEONE_WHO_DOES_KNOW))
                                        .await?;
                                }
                            } else if sub_opt == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Ok, I understand, you may as well be on your way then."],
                                )
                                .await?;
                            }
                        } else if option == 1 {
                            Box::pin(self.mosel_rei_dialogue(cx, player, n, MoselRei::WHAT_CAN_WE_DO)).await?;
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                MoselRei::WHAT_DANGER_IS_THERE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Can you not see Bwana?", "This whole area is infested with the Living dead."],
                    )
                    .await?;
                }
                MoselRei::WHAT_CAN_WE_DO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "We are doing all that we can just to keep the undead at bay!",
                            "The village is covered in a deadly green mist.",
                            "If you go into the village, a terrible sickness will befall you.",
                            "And the undead creatures are even stonger beyond the gates.",
                            "My guess is that it has something to do with the legend of Rashiliyia.",
                            "But you would need to speak to the Witch Doctor in the Tai Bwo Wannai village.",
                            "To get more details about that.",
                            "I really have to go now and fight these undead!",
                        ],
                    )
                    .await?;
                }
                MoselRei::SOMEONE_WHO_DOES_KNOW => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "My guess is that this has something to do with the legend of Rashiliyia.",
                            "But you need to speak to the Witch Doctor in 'Tai Bwo Wannai' village.",
                            "To get more details about that.",
                            "I really have to go now and fight these undead",
                            "Before they take over the world!",
                        ],
                    )
                    .await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for ShiloVillageMosolRei {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::MOSOL.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::MOSOL.id() {
                self.mosel_rei_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
pub struct MoselRei {
    me: Weak<MoselRei>,
}
impl MoselRei {
    pub const WHAT_DANGER_IS_THERE: i32 = 0;
    pub const WHAT_CAN_WE_DO: i32 = 1;
    pub const SOMEONE_WHO_DOES_KNOW: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<MoselRei>> {
        Ok(Rc::new_cyclic(|me| MoselRei { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MoselRei> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
