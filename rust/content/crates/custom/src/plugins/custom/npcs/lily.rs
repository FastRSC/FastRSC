// Translated from fastrsc/content/plugins/custom/npcs/Lily.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_bone_to_pick::ABoneToPick;

pub struct Lily {
    me: Weak<Lily>,
}
impl Lily {
    pub fn new(cx: &Cx) -> Result<Rc<Lily>> {
        Ok(Rc::new_cyclic(|me| Lily { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Lily> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Lily {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::npcsay(cx, &["Hello my lovely!", "How can I help you?"]).await?;
            let options: List<String> = List::new();
            options.add("What are you doing here?".to_string());
            options.add("Could you tell me about harvesting?".to_string());
            if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                // This should always be true if harvesting is active
                options.add("I like your cape!".to_string());
            }
            if nn(&config(cx)?)?.a_bone_to_pick(cx)? {
                let stage: i32 = ABoneToPick::get_stage(cx, player)?;
                if stage == ABoneToPick::COMPLETED {
                    options.add("The skeletons have been dealt with".to_string());
                } else if stage <= ABoneToPick::HECKLED_THRICE {
                    options.add("Have two skeletons been bothering you?".to_string());
                } else if stage == ABoneToPick::SPOKE_TO_LILY {
                    options.add("Where am I supposed to go?".to_string());
                } else if stage == ABoneToPick::HEARD_AMAZING_SONG {
                    options.add("The skeletons will not leave".to_string());
                }
            }
            let option: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
            match option {
                0 => {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I'm just out here enjoying nature!",
                            "I love being with all the plants and animals...",
                            "...and smelling the fresh air!",
                            "I also love helping new adventurers learn harvesting!",
                            "So if you have any questions, don't hesitate to ask!",
                        ],
                    )
                    .await?;
                }
                1 => {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Oh harvesting is my favorite skill!",
                            "You might get your hands dirty...",
                            "...but I just wear gloves for that!",
                            "Did you have a specific question in mind?",
                        ],
                    )
                    .await?;
                    let sub_option: i32 = rune_script::multi(
                        cx,
                        &[
                            "How do I get started?",
                            "What do I get from harvesting?",
                            "Do I need any tools for harvesting?",
                            "Actually nevermind",
                        ],
                    )
                    .await?;
                    match sub_option {
                        0 => {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "I'm so excited that you want to get started with harvesting!",
                                    "You can get started right away!",
                                    "See these potatoes here?",
                                    "Just click on it to start harvesting some yummy potatoes!",
                                    "After a while, you'll get good enough to start harvesting other things!",
                                ],
                            )
                            .await?;
                            if nn(&config(cx)?)?.want_skill_menus(cx)? {
                                rune_script::npcsay(cx, &["You can check the skill guide by clicking on the Harvesting skill in your skills menu", "The skill guide will show you what you can harvest at different levels!", ]).await?;
                            }
                            rune_script::npcsay(cx, &["You also might want to talk to the dear gardeners that hang out around the castles", "They are so helpful and are always willing to answer questions!", "They can also sell you useful tools to help your harvesting be more efficient!", ]).await?;
                        }
                        1 => {
                            rune_script::npcsay(cx, &["Why a feeling of self-fulfillment of course!", "And of course you get to keep whatever you harvest!", "You can harvest yummy fruits and vegetables, wonderful herbs, and other assorted plants!", "If you get good enough, I might even let you have a cape like mine!", ]).await?;
                            rune_script::mes(cx, &["Lily smiles and winks at you"])?;
                            rune_script::delay(cx, 3).await?;
                        }
                        2 => {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Not really",
                                    "If you don't mind getting your hands dirty, you can harvest almost anything!",
                                    "However tools will always help your harvest be more bountiful!",
                                    "If you're looking for tools...",
                                    "...you can buy them from the gardeners that like to wander around the castles",
                                    "They're very sweet and are always willing to help out!",
                                ],
                            )
                            .await?;
                        }
                        _ => {}
                    }
                }
                2 => {
                    rune_script::mes(cx, &["Lily beams at you"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Aren't you a sweetheart!",
                            "This is my Harvesting cape!",
                            "I make them for adventurers that have shown a big interest in harvesting!",
                            "I'd love to make you one!",
                        ],
                    )
                    .await?;
                    if player.get_skills(cx)?.get_max_stat(cx, skill::harvesting(cx)?.id(cx)?)? >= 99 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "I'd give it to you for free, but the materials can be kind of expensive",
                                "So I will have to ask for 99,000 coins in return",
                                "Would you like a cape?",
                            ],
                        )
                        .await?;
                        if rune_script::multi(cx, &["I'd love one!", "No thankyou"]).await? == 0 {
                            if rune_script::ifheld(cx, ItemId::COINS.id(), 99000)? {
                                rune_script::mes(cx, &["You give 99,000 coins to Lily"])?;
                                rune_script::remove(cx, ItemId::COINS.id(), 99000)?;
                                rune_script::delay(cx, 3).await?;
                                rune_script::mes(cx, &["Lily gives you a Harvesting cape"])?;
                                rune_script::give(cx, ItemId::HARVESTING_CAPE.id(), 1)?;
                                rune_script::delay(cx, 3).await?;
                                rune_script::npcsay(
                                    cx,
                                    &[
                                        "I made this cape extra special for you!",
                                        "In fact, if you harvest while wearing this cape...",
                                        "...you will have a chance of receiving double the yield!",
                                        "I hope you have a wonderful day!",
                                    ],
                                )
                                .await?;
                                rune_script::mes(cx, &["Lily waves goodbye"])?;
                                rune_script::delay(cx, 3).await?;
                            } else {
                                rune_script::say(cx, &["But I don't have enough coins right now"]).await?;
                                rune_script::npcsay(
                                    cx,
                                    &["That's okay!", "You can come back anytime!", "I'll be here!"],
                                )
                                .await?;
                            }
                        }
                    } else {
                        rune_script::npcsay(cx, &["Just keep working at Harvesting!", "One day you'll get there!"])
                            .await?;
                    }
                }
                3 => {
                    if !nn(&config(cx)?)?.a_bone_to_pick(cx)? {
                        return Ok(());
                    }
                    ABoneToPick::lily_dialogue(cx, player, npc).await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::LILY.id());
    }
}
