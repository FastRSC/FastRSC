// Translated from fastrsc/content/plugins/authentic/quests/members/MonksFriend.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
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
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct MonksFriend {
    me: Weak<MonksFriend>,
}
impl MonksFriend {
    pub fn new(cx: &Cx) -> Result<Rc<MonksFriend>> {
        Ok(Rc::new_cyclic(|me| MonksFriend { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MonksFriend> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl QuestInterface for MonksFriend {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::MONKS_FRIEND);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Monk's friend (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.monks_friend.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the monks friend quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.monks_friend.get().reward(cx)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for MonksFriend {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::BROTHER_CEDRIC.id()) || (n.get_id(cx)? == NpcId::BROTHER_OMAD.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::BROTHER_OMAD.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "...yawn...oh, hello...yawn..",
                                "I'm sorry, I'm just so tired..",
                                "I haven't slept in a week",
                                "It's driving me mad",
                            ],
                        )
                        .await?;
                        let first_menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Why can't you sleep, what's wrong?", "sorry, i'm too busy to hear your problems"],
                        )
                        .await?;
                        //do not send over
                        if first_menu == 0 {
                            say(cx, Some(player), Some(n), &["Why can't you sleep, what's wrong?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "It's the brother Androe's son",
                                    "with his constant waaaaaah..waaaaaaaaah",
                                    " Androe said it's natural, but it's just annoying",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I suppose that's what kids do"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "he was fine, up until last week",
                                    "thieves broke in",
                                    "They stole his favourite sleeping blanket",
                                    "now he won't rest until it's returned",
                                    "..and that means neither can I!",
                                ],
                            )
                            .await?;
                            let second_menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Can I help at all?", "I'm sorry to hear that, I hope you find his blanket"],
                            )
                            .await?;
                            //do not send over
                            if second_menu == 0 {
                                say(cx, Some(player), Some(n), &["can I help at all?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "please do, we are peaceful men",
                                        " but you could recover the blanket from the thieves",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["where are they?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "they hide in a secret cave in the forest",
                                        "..it's hidden under a ring of stones",
                                        "please, bring back the blanket",
                                    ],
                                )
                                .await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                            } else if second_menu == 1 {
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["I'm sorry to hear that, I hope you find his blanket"],
                                )
                                .await?;
                            }
                        } else if first_menu == 1 {
                            say(cx, Some(player), Some(n), &["Sorry, I'm too busy to hear your problems"]).await?;
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["Hello "]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["...yawn...oh, hello again...yawn..", "..please tell me you have the blanket"],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLANKET.id())?))?
                            != ((-1) as i64)
                        {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["Yes I returned it from the clutches of the evil thieves"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Really, that's excellent, well done",
                                    "that should cheer up Androe's son",
                                    "and maybe I will be able to get some rest",
                                    "..yawn..i'm off to bed, farewell brave traveller.",
                                ],
                            )
                            .await?;
                            mes(cx, &["well done, you have completed part 1 of the monks friend quest"])?;
                            delay(cx, 3).await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                        } else {
                            say(cx, Some(player), Some(n), &["I'm afraid not"]).await?;
                            npcsay(cx, Some(player), Some(n), &["I need some sleep"]).await?;
                        }
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["Hello, how are you"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["much better now i'm sleeping well", "now I can organise the party"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["what party?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Androe's son's birthday party", "he's going to be one year old"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["that's sweet"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "it's also a great excuse for a drink",
                                "now we just need brother Cedric to return",
                                "with the wine",
                            ],
                        )
                        .await?;
                        let third_menu: i32 =
                            multi(cx, player, Some(n), &["who's brother Cedric?", "enjoy it, i'll see you soon"])
                                .await?;
                        if third_menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Cedric lives here too",
                                    "we sent him out three days ago",
                                    "to collect wine, but he didn't return",
                                    "he most probably got drunk",
                                    "and lost in the forest",
                                    "I don't suppose you could look for him?",
                                    "then we can really party",
                                ],
                            )
                            .await?;
                            let fourth_menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["I've no time for that, sorry", "where should I look?", "can I come?"],
                            )
                            .await?;
                            if fourth_menu == 0 {
                                // NOTHING
                            } else if fourth_menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["oh, he won't be far", "probably out in the forest"],
                                )
                                .await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                            } else if fourth_menu == 2 {
                                npcsay(cx, Some(player), Some(n), &["of course,", "but we need the wine first"])
                                    .await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                            }
                        } else if third_menu == 1 {
                            // NOTHING
                        }
                    }
                    3 | 4 | 5 => {
                        say(cx, Some(player), Some(n), &["Hi there!"]).await?;
                        npcsay(cx, Some(player), Some(n), &["oh my, I need a drink", "where is that brother Cedric"])
                            .await?;
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["Hi Omad, Brother Cedric is on his way"]).await?;
                        npcsay(cx, Some(player), Some(n), &["good,good,good", "now we can party"]).await?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::MONKS_FRIEND)
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I have little to repay you with", "but please, take these runestones"],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::LAW_RUNE.id(), 8)?;
                    }
                    -1 => {
                        npcsay(cx, Some(player), Some(n), &["Dum dee do la la", "Hiccup", "That's good wine"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::BROTHER_CEDRIC.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 => {
                        say(cx, Some(player), Some(n), &["Hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["honey,money,woman,wine.."]).await?;
                        say(cx, Some(player), Some(n), &["Are you ok?"]).await?;
                        npcsay(cx, Some(player), Some(n), &[" yesshh...hic up...beautiful.."]).await?;
                        say(cx, Some(player), Some(n), &["take care old monk"]).await?;
                        npcsay(cx, Some(player), Some(n), &["la..di..da..hic..up.."]).await?;
                        mes(cx, &["The monk has had too much to drink"])?;
                        delay(cx, 3).await?;
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["Brother Cedric are you okay?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["yeesshhh, i'm very, very....", "..drunk..hic..up.."])
                            .await?;
                        say(cx, Some(player), Some(n), &["brother Omad needs the wine..", "..for the party"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                " oh dear, oh dear ",
                                "I knew I had to do something",
                                "pleashhh, find me some water",
                                "once i'm sober i'll help you..",
                                "..take the wine back.",
                            ],
                        )
                        .await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 4)?;
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["Are you okay?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["...hic up..oh my head..", "..I need some water."]).await?;
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["Hello Cedric"]).await?;
                        npcsay(cx, Some(player), Some(n), &["want to help me fix the cart?"]).await?;
                        let cart_menu: i32 =
                            multi(cx, player, Some(n), &["Yes i'd be happy to", "No, not really"]).await?;
                        if cart_menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["i need some wood"]).await?;
                            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LOGS.id())?))?
                                != ((-1) as i64)
                            {
                                say(cx, Some(player), Some(n), &["here you go..", "I've got some wood"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "well done, now i'll fix this cart",
                                        "you head back to Brother Omad",
                                        "Tell him i'm on my way",
                                        "I won't be long",
                                    ],
                                )
                                .await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 6)?;
                            }
                        } else if cart_menu == 1 {
                            // NOTHING
                        }
                    }
                    6 => {
                        say(cx, Some(player), Some(n), &["Hello Cedric"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hi, i'm almost done here", "go tell Omad that I..", "..won't be long"],
                        )
                        .await?;
                    }
                    -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Brother Oman sends you his thanks",
                                "He won't be in a fit state to thank you in person any more",
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for MonksFriend {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::BROTHER_CEDRIC.id());
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::BROTHER_CEDRIC.id() {
                if (player.get_quest_stage(cx, self.get_quest_id(cx)?)? == 4)
                    && (item.get_catalog_id(cx)? == ItemId::BUCKET_OF_WATER.id())
                {
                    thinkbubble(cx, Some(item))?;
                    delay(cx, 2).await?;
                    // The bucket may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
                        return Ok(());
                    }
                    say(cx, Some(player), Some(npc), &["Cedric, here, drink some water"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["oh yes, my head's starting to spin", "gulp...gulp"]).await?;
                    mes(cx, &["Brother Cedric drinks the water"])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), Some(npc), &["aah, that's better"]).await?;
                    mes(cx, &["you throw the excess water over brother Cedric"])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["now i just need to fix...", "..this cart..", "..and we can go party", ".could you help?"],
                    )
                    .await?;
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 5)?;
                    let water_menu: i32 =
                        multi(cx, player, Some(npc), &["No, i've helped enough monks today", "Yes i'd be happy to"])
                            .await?;
                    if water_menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["in that case i'd better drink..", "..more wine. It help's me think."],
                        )
                        .await?;
                    } else if water_menu == 1 {
                        npcsay(cx, Some(player), Some(npc), &["i need some wood"]).await?;
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LOGS.id())?))?
                            != ((-1) as i64)
                        {
                            say(cx, Some(player), Some(npc), &["here you go..", "I've got some wood"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "well done, now i'll fix this cart",
                                    "you head back to Brother Omad",
                                    "Tell him i'm on my way",
                                    "I won't be long",
                                ],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 6)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
