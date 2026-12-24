// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassKoftik.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct UndergroundPassKoftik {
    me: Weak<UndergroundPassKoftik>,
}
impl UndergroundPassKoftik {
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassKoftik>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassKoftik { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassKoftik> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// fast dialogues
    pub async fn koftik_enter_cave_dialogue(cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        say(cx, Some(player), n, &["hello there, are you the kings scout?"]).await?;
        npcsay(
            cx,
            Some(player),
            n,
            &[
                "that i am brave adventurer",
                "King lathas informed me that you need to cross these mountains",
                "i'm afraid you'll have to go through the ancient underground pass",
            ],
        )
        .await?;
        say(cx, Some(player), n, &["That's ok, i've travelled through many a cave in my time"]).await?;
        npcsay(
            cx,
            Some(player),
            n,
            &[
                "these caves are different..they're filled with the spirit of Zamorak",
                "You can feel it as you wind your way round the stalactites..",
                "an icy chill that penetrate's the very fabric of your being",
                "not so many travellers come down here these days...",
                "...but there are some who are still foolhardy enough",
            ],
        )
        .await?;
        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS, 2)?;
        let menu: i32 = multi(cx, player, n, &["i'll take my chances", "tell me more"]).await?;
        if menu == 0 {
            npcsay(cx, Some(player), n, &["ok traveller, i'll catch up with you by the bridge"]).await?;
        } else if menu == 1 {
            npcsay(
                cx,
                Some(player),
                n,
                &[
                    "I remember seeing one such warrior. Going by the name of Randas...",
                    "..he stood tall and proud like an elven king...",
                    "..that same pride made him vulnerable to Zamorak's calls...",
                    "..Randas' worthy desire to be a great and mighty warrior...",
                    "..also made him corruptible to Zamorak's promises of glory",
                    "..Zamorak showed him a way to achieve his goals, by appealing...",
                    "..to that most base and dark nature that resides in all of us",
                ],
            )
            .await?;
            say(cx, Some(player), n, &["what happened to him?"]).await?;
            npcsay(cx, Some(player), n, &["no one knows"]).await?;
        }
        Ok(())
    }
}
impl QuestInterface for UndergroundPassKoftik {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Underground pass (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.underground_pass.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.underground_pass.get().reward(cx)?;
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
            player.message(cx, Some("you have completed the underground pass quest"))?;
            player.get_cache(cx)?.set(cx, "Iban blast_casts", 25)?;
            player.get_cache(cx)?.remove(cx, Some("advised_koftik"))?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for UndergroundPassKoftik {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::KOFTIK_ARDOUGNE.id()),
                Obj::from(NpcId::KOFTIK_CAVE1.id()),
                Obj::from(NpcId::KOFTIK_CAVE2.id()),
                Obj::from(NpcId::KOFTIK_CAVE3.id()),
                Obj::from(NpcId::KOFTIK_CAVE4.id()),
                Obj::from(NpcId::KOFTIK_RECOVERED.id()),
            ],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KOFTIK_ARDOUGNE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        player.message(cx, Some("koftik doesn't seem interested in talking"))?;
                    }
                    1 => {
                        UndergroundPassKoftik::koftik_enter_cave_dialogue(cx, player, Some(n)).await?;
                    }
                    2 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "i know it's scary in there",
                                "but you'll have to go in alone",
                                "i'll catch up as soon as i can",
                            ],
                        )
                        .await?;
                    }
                    3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello koftik"]).await?;
                        if (((player.get_cache(cx)?.has_key(cx, Some("orb_of_light1"))?
                            && player.get_cache(cx)?.has_key(cx, Some("orb_of_light2"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("orb_of_light3"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("orb_of_light4"))?)
                            || (player.get_quest_stage_quest_interface(cx, self.rc())? == 4)
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["it scares me in there", "the voices, don't you hear them?"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["you'll be ok koftik"]).await?;
                            return Ok(());
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["once your over the bridge keep going...", "..straight ahead, i'll meet you further up"],
                        )
                        .await?;
                    }
                    // nothing interesting on stage 5,6,7
                    5 | 6 | 7 => {
                        player.message(cx, Some("koftik doesn't seem interested in talking"))?;
                    }
                    8 => {
                        say(cx, Some(player), Some(n), &["thanks for getting me out koftik"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["always a pleasure squire", "have you informed the king about iban?"],
                        )
                        .await?;
                        let menu: i32 = multi(cx, player, Some(n), &["no, not yet", "yes, i've told him"]).await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "traveller this is no time to linger",
                                    "the king must know that ibans dead",
                                    "this is a truly historical moment for ardounge",
                                ],
                            )
                            .await?;
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["good to hear, the sooner we find king Tyras..", "the better"],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello koftik"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello adventurer, how's things?"]).await?;
                        say(cx, Some(player), Some(n), &["not bad, yourself?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["im good, just keeping an eye out"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::KOFTIK_CAVE1.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    2 => {
                        say(cx, Some(player), Some(n), &["koftik, how can we cross the bridge?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["i'm not sure, seems as if others were here before us though"],
                        )
                        .await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DAMP_CLOTH.id(), None)? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["i found this cloth amongst the charred remains of arrows"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["charred arrows?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["they must have been trying to burn something"])
                                .await?;
                            say(cx, Some(player), Some(n), &["or someone!"]).await?;
                            give(cx, Some(player), ItemId::DAMP_CLOTH.id(), 1)?;
                        }
                        say(cx, Some(player), Some(n), &["interesting, we better keep our eyes open"]).await?;
                        npcsay(cx, Some(player), Some(n), &["There also seems to the remains of a diary"]).await?;
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["not to worry, probably just kid litter", "what does it say?"],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["not to worry, probably just litter"]).await?;
                            npcsay(cx, Some(player), Some(n), &["well..maybe?"]).await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["what does it say?"]).await?;
                            mes(cx, &["@red@it seems to be written by the adventurer Randas, it reads..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@red@It began as a whisper in my ears. Dismissing the sounds..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@red@..as the whistling of the wind, I steeled myself against..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@red@..these forces and continued on my way"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@red@But the whispers became moans..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@red@at once fearsome and enticing like the call of some beautiful siren"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@red@Join us! The voices cried, Join us!"])?;
                            delay(cx, 3).await?;
                            mes(
                                cx,
                                &["@red@Your greatness lies within you, but only Zamorak can unlock your potential.."],
                            )?;
                            delay(cx, 3).await?;
                            say(cx, Some(player), Some(n), &["it sounds like randas was losing it"]).await?;
                        }
                    }
                    3 | 4 | 5 | 6 | 7 | -1 => {
                        say(cx, Some(player), Some(n), &["hi koftik"]).await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DAMP_CLOTH.id(), None)? {
                            give(cx, Some(player), ItemId::DAMP_CLOTH.id(), 1)?;
                            player.message(cx, Some("koftik gives you a damp cloth"))?;
                        }
                    }
                    8 => {
                        say(cx, Some(player), Some(n), &["thanks for getting me out koftik"]).await?;
                        npcsay(cx, Some(player), Some(n), &["always a pleasure squire"]).await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DAMP_CLOTH.id(), None)? {
                            give(cx, Some(player), ItemId::DAMP_CLOTH.id(), 1)?;
                            player.message(cx, Some("koftik gives you a damp cloth"))?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::KOFTIK_CAVE2.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello koftik"]).await?;
                        npcsay(cx, Some(player), Some(n), &["how are you bearing adventurer?"]).await?;
                        say(cx, Some(player), Some(n), &["i'm still alive, and you?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["cold, i can feel it in my blood, so cold"]).await?;
                        player.message(cx, Some("koftik seems to be poorly"))?;
                        say(cx, Some(player), Some(n), &["where do we go now koftik?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "straight on again, more winding passages",
                                "more lethal traps, more blood and more pain",
                                "blood..pain.. hee hee,  more blood.. hee hee",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["are you sure you're ok?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["erm..yes..i'll be fine, just go ahead i'll catch up"])
                            .await?;
                    }
                    //nothing interesting happens on stage 5,6,7
                    5 | 6 | 7 => {
                        player.message(cx, Some("koftik doesn't seem interested in talking"))?;
                    }
                    8 => {
                        say(cx, Some(player), Some(n), &["thanks for getting me out koftik"]).await?;
                        npcsay(cx, Some(player), Some(n), &["always a pleasure squire"]).await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello koftik"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello adventurer, how's things?"]).await?;
                        say(cx, Some(player), Some(n), &["not bad, yourself?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["im good, just keeping an eye out"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::KOFTIK_CAVE3.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    3 | 4 => {
                        say(cx, Some(player), Some(n), &["hello koftik"]).await?;
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 4 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "are you ok?, i heard a rumble further down the cavern",
                                    "i thought the whole place was going to cave in",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["im fine"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i assumed you were dead, or worse"]).await?;
                            say(cx, Some(player), Some(n), &["i've managed to survive so far"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the passsage ahead's blocked ,but you should be able to get through",
                                    "i'll follow behind",
                                    "aaaaaarrgghhh",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's the voices, can't you hear them",
                                    "they wont leave me be",
                                    "i feel him calling to me",
                                ],
                            )
                            .await?;
                        } else {
                            npcsay(cx, Some(player), Some(n), &["keep back foul beast of the nigh.. ,wait, it's you!"])
                                .await?;
                            say(cx, Some(player), Some(n), &["as far as i know"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i assumed you were dead, or worse"]).await?;
                            say(cx, Some(player), Some(n), &["i've managed to survive so far"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "the passsage ahead's blocked ,but you should be able to get through",
                                    "i'll follow behind",
                                    "aaaaaarrgghhh",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "it's the voices, can't you hear them?",
                                    "they wont leave be",
                                    "i feel him calling to me",
                                ],
                            )
                            .await?;
                        }
                    }
                    //nothing interesting happens on stage 5,6,7
                    5 | 6 | 7 => {
                        player.message(cx, Some("koftik doesn't seem interested in talking"))?;
                    }
                    8 => {
                        say(cx, Some(player), Some(n), &["thanks for getting me out koftik"]).await?;
                        npcsay(cx, Some(player), Some(n), &["always a pleasure squire"]).await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello koftik"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello adventurer, how's things?"]).await?;
                        say(cx, Some(player), Some(n), &["not bad, yourself?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["im good, just keeping an eye out"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::KOFTIK_CAVE4.id() {
                player.message(cx, Some("The Koftik does not appear interested in talking"))?;
            } else if n.get_id(cx)? == NpcId::KOFTIK_RECOVERED.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    8 => {
                        npcsay(cx, Some(player), Some(n), &["traveller, where am i?, i can't remeber a thing"]).await?;
                        say(cx, Some(player), Some(n), &["we were losing you to ibans influence"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["what?..of corse, the voices", "but they've stopped, what happened?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["ibans dead, i destroyed him"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "you've done well, now we must inform the king",
                                "he'll have to send in some high mages to...",
                                "reserrect the well of voyage",
                                "follow me, i'll lead you out",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["at last!, i've had enough of caves"]).await?;
                        mes(cx, &["koftik leads you back up through the winding caverns"])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 714, 581)?;
                        player.message(cx, Some("and back to the cave entrance"))?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
/*
 * Note: King Lathas (Quest starer) is located in the Biohazard quest template
 **/
