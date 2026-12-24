// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/east/DoctorOrbon.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DoctorOrbon {
    me: Weak<DoctorOrbon>,
}
impl DoctorOrbon {
    pub fn new(cx: &Cx) -> Result<Rc<DoctorOrbon>> {
        Ok(Rc::new_cyclic(|me| DoctorOrbon { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DoctorOrbon> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn hits_cape(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        rune_script::npcsay(
            cx,
            &[
                "certainly",
                "this cape is worn by those who have reached 99 hits",
                "being a doctor, i have of course done so",
            ],
        )
        .await?;
        if player.get_skills(cx)?.get_max_stat(cx, skill::hits(cx)?.id(cx)?)? >= 99 {
            rune_script::npcsay(
                cx,
                &[
                    "it looks like you have also achieved 99 hits",
                    "are you a doctor too? which medical school did you go to?",
                ],
            )
            .await?;
            rune_script::say(cx, &["i didn't go to medical school", "i got 99 hits by killing things"]).await?;
            rune_script::npcsay(
                cx,
                &[
                    "oh...",
                    "i see...",
                    "well, however you met the requirements is of no concern to me",
                    "would you like to buy a hits cape for 99,000 coins?",
                ],
            )
            .await?;
            if rune_script::multi(cx, &["yes please", "no thankyou"]).await? == 0 {
                if rune_script::ifheld(cx, ItemId::COINS.id(), 99000)? {
                    rune_script::remove(cx, ItemId::COINS.id(), 99000)?;
                    rune_script::mes(cx, &["You hand your coins to Doctor Orbon"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["He hands you a Hits cape"])?;
                    rune_script::give(cx, ItemId::HITS_CAPE.id(), 1)?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["this cape will help you take more nourishment from the food you eat"])
                        .await?;
                    rune_script::say(cx, &["great! this will help me kill things better!"]).await?;
                    rune_script::mes(cx, &["Doctor Orburn looks distressed"])?;
                } else {
                    rune_script::say(cx, &["oh wait", "i don't have enough coins on me"]).await?;
                    rune_script::npcsay(cx, &["that's ok, i'll be here", "have fun killing things"]).await?;
                }
            } else {
                rune_script::npcsay(
                    cx,
                    &["alright well, if you change your mind i'll be here", "have fun killing things"],
                )
                .await?;
            }
        } else {
            rune_script::npcsay(cx, &["maybe one day you will be able to wear such a cape"]).await?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for DoctorOrbon {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::DOCTOR_ORBON.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? != NpcId::DOCTOR_ORBON.id() {
                return Ok(());
            }
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHEEP_HERDER)? == (-1) {
                rune_script::npcsay(
                    cx,
                    &[
                        "well hello again",
                        "i was so relieved when i heard you disposed of the plagued sheep",
                        "Now the town is safe",
                    ],
                )
                .await?;
                if nn(&config(cx)?)?.want_custom_sprites(cx)?
                    && (rune_script::multi(cx, &["can you tell me about your cape?", "i'm happy to help"]).await? == 0)
                {
                    self.hits_cape(cx, player, npc).await?;
                }
                return Ok(());
            }
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHEEP_HERDER)? == 2 {
                rune_script::say(cx, &["hello again"]).await?;
                rune_script::npcsay(cx, &["have you managed to get rid of those sheep?"]).await?;
                rune_script::say(cx, &["not yet"]).await?;
                rune_script::npcsay(cx, &["you must hurry", "they could have the whole town infected in days"]).await?;
                if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PROTECTIVE_TROUSERS.id(), None)?)
                    || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PROTECTIVE_JACKET.id(), None)?)
                {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I see you don't have your protective clothing with you",
                            "Would you like to buy some more?",
                            "Same price as before",
                        ],
                    )
                    .await?;
                    let more_menu: i32 =
                        rune_script::multi_bool_strs(cx, false, &["No i don't need any more", "Ok i'll take it"])
                            .await?;
                    //do not send over
                    if more_menu == 0 {
                        // NOTHING
                        rune_script::say(cx, &["No I don't need any more"]).await?;
                    } else if more_menu == 1 {
                        rune_script::say(cx, &["ok i'll take it"]).await?;
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 100)?))?
                            != ((-1) as i64)
                        {
                            rune_script::mes(cx, &["you give doctor orbon 100 coins"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["doctor orbon gives you a protective suit"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::give(cx, ItemId::PROTECTIVE_TROUSERS.id(), 1)?;
                            rune_script::give(cx, ItemId::PROTECTIVE_JACKET.id(), 1)?;
                            rune_script::npcsay(cx, &["these will keep you safe from the plague"]).await?;
                        } else {
                            rune_script::say(cx, &["oops, I don't have enough money"]).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "that's ok, but don't go near those sheep",
                                    "if you can find the money i'll be waiting here",
                                ],
                            )
                            .await?;
                        }
                    }
                }
                return Ok(());
            }
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHEEP_HERDER)? == 1 {
                rune_script::say(
                    cx,
                    &[
                        "hi doctor",
                        "I need to aquire some protective clothing",
                        "so i can recapture some escaped sheep who have the plague",
                    ],
                )
                .await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "I'm afraid i only have one suit",
                        "Which i made to keep myself safe from infected patients",
                        "I could sell it to you",
                        "then i could make myself another",
                        "hmmm..i'll need at least 100 gold coins",
                    ],
                )
                .await?;
                let menu: i32 =
                    rune_script::multi_bool_strs(cx, false, &["Sorry doc, that's too much", "Ok i'll take it"]).await?;
                //do not send over
                if menu == 0 {
                    // NOTHING
                    rune_script::say(cx, &["sorry doc, that's too much"]).await?;
                } else if menu == 1 {
                    rune_script::say(cx, &["ok i'll take it"]).await?;
                    if player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 100)?))?
                        != ((-1) as i64)
                    {
                        rune_script::mes(cx, &["you give doctor orbon 100 coins"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["doctor orbon gives you a protective suit"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::give(cx, ItemId::PROTECTIVE_TROUSERS.id(), 1)?;
                        rune_script::give(cx, ItemId::PROTECTIVE_JACKET.id(), 1)?;
                        rune_script::npcsay(cx, &["these will keep you safe from the plague"]).await?;
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHEEP_HERDER, 2)?;
                    } else {
                        rune_script::say(cx, &["oops, I don't have enough money"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "that's ok, but don't go near those sheep",
                                "if you can find the money i'll be waiting here",
                            ],
                        )
                        .await?;
                    }
                }
                return Ok(());
            }
            rune_script::say(cx, &["hello"]).await?;
            rune_script::npcsay(cx, &["how do you feel?", "no heavy flu or the shivers?"]).await?;
            rune_script::say(cx, &["no, i'm fine"]).await?;
            rune_script::npcsay(
                cx,
                &["how about nightmares?", "have you had any problems with really scary nightmares?"],
            )
            .await?;
            rune_script::say(cx, &["no, not since i was young"]).await?;
            rune_script::npcsay(
                cx,
                &["good good", "have to be carefull nowadays", "the plague spreads faster than a common cold"],
            )
            .await?;
            // Set up dialog choices
            let options: List<String> = List::new();
            options.add("The plague? tell me more".to_string());
            options.add("Ok i'll be careful".to_string());
            if nn(&config(cx)?)?.want_custom_sprites(cx)? {
                options.add("can you tell me about your cape?".to_string());
            }
            let m: i32 = rune_script::multi_bool_strs(cx, false, &options.to_array().to_vec()).await?; //do not send over
            if m == 0 {
                rune_script::say(cx, &["the plague? tell me more"]).await?;
                rune_script::npcsay(cx, &["the virus came from the west and is deadly"]).await?;
                rune_script::say(cx, &["what are the symtoms?"]).await?;
                rune_script::npcsay(
                    cx,
                    &[
                        "watch out for abnormal nightmares and strong flu symtoms",
                        "when you find a thick black liquid dripping from your nose and eyes",
                        "then no one can save you",
                    ],
                )
                .await?;
            } else if m == 1 {
                rune_script::say(cx, &["ok I'll be careful"]).await?;
                rune_script::npcsay(cx, &["you do that traveller"]).await?;
            } else if nn(&config(cx)?)?.want_custom_sprites(cx)? && (m == 2) {
                rune_script::say(cx, &["can you tell me about your cape?"]).await?;
                self.hits_cape(cx, player, npc).await?;
            }
            Ok(())
        })
    }
}
