// Translated from fastrsc/content/plugins/authentic/npcs/seers/BrotherGalahad.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BrotherGalahad {
    me: Weak<BrotherGalahad>,
}
impl BrotherGalahad {
    pub fn new(cx: &Cx) -> Result<Rc<BrotherGalahad>> {
        Ok(Rc::new_cyclic(|me| BrotherGalahad { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BrotherGalahad> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn find_it(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "I did not find it through looking",
                "though admidtedly I looked long and hard",
                "Eventually it found me",
            ],
        )
        .await?;
        let m: i32 = multi_player_npc_bool_strs(
            cx,
            player,
            Some(n),
            false,
            &[
                "What are you talking about?",
                "Why did you leave",
                "why didn't you bring the grail with you?",
                "Well I'd better be going then",
            ],
        )
        .await?;
        //do not send over
        if m == 0 {
            say(cx, Some(player), Some(n), &["What are you talking about?"]).await?;
            Box::pin(self.talking_about(cx, player, n)).await?;
        } else if m == 1 {
            say(cx, Some(player), Some(n), &["Why did you leave?"]).await?;
            self.leave(cx, player, n).await?;
        } else if m == 2 {
            say(cx, Some(player), Some(n), &["Why didn't you bring the grail with you?"]).await?;
            self.didnt_bring(cx, player, n).await?;
        } else if m == 3 {
            say(cx, Some(player), Some(n), &["well I'd better be going then"]).await?;
            self.better_be_going(cx, player, n).await?;
        }
        Ok(())
    }
    pub async fn leave(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "apparently the time is getting close",
                "When the world will need Arthur and his knights of the round table again",
                "And that includes me",
                "leaving was tough for me",
                "I took this small cloth from the table as a keepsake",
            ],
        )
        .await?;
        if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::HOLY_TABLE_NAPKIN.id(), None)?)
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? >= 3)
        {
            say(
                cx,
                Some(player),
                Some(n),
                &["I don't suppose I could borrow that?", "it could come in useful on my quest"],
            )
            .await?;
            player.message(cx, Some("Galahad reluctantly passes you a small cloth"))?;
            give(cx, Some(player), ItemId::HOLY_TABLE_NAPKIN.id(), 1)?;
        }
        Ok(())
    }
    pub async fn didnt_bring(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "I'm not sure",
                "Because it seemed to be needed in the grail castle",
                "Half a moment your cup of tea is ready",
            ],
        )
        .await?;
        player.message(cx, Some("Sir Galahad give you a cup of tea"))?;
        give(cx, Some(player), ItemId::CUP_OF_TEA.id(), 1)?;
        Ok(())
    }
    pub async fn talking_about(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["The grail castle", "It's hard to describe with words", "It mostly felt like a dream"],
        )
        .await?;
        let m: i32 = multi_player_npc_bool_strs(
            cx,
            player,
            Some(n),
            false,
            &[
                "So how can I find it?",
                "Why did you leave?",
                "why didn't you bring the grail with you?",
                "Well I'd better be going then",
            ],
        )
        .await?;
        //do not send over
        if m == 0 {
            say(cx, Some(player), Some(n), &["So how can I find it?"]).await?;
            Box::pin(self.find_it(cx, player, n)).await?;
        } else if m == 1 {
            say(cx, Some(player), Some(n), &["Why did you leave?"]).await?;
            self.leave(cx, player, n).await?;
        } else if m == 2 {
            say(cx, Some(player), Some(n), &["Why didn't you bring the grail with you?"]).await?;
            self.didnt_bring(cx, player, n).await?;
        } else if m == 3 {
            say(cx, Some(player), Some(n), &["well I'd better be going then"]).await?;
            self.better_be_going(cx, player, n).await?;
        }
        Ok(())
    }
    pub async fn better_be_going(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["Half a moment your cup of tea is ready"]).await?;
        player.message(cx, Some("Sir Galahad gives you a cup of tea"))?;
        give(cx, Some(player), ItemId::CUP_OF_TEA.id(), 1)?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "If you do come across any particularily difficult obstacles on your quest",
                "Do not hesitate to ask my advice",
                "I know more about the realm of the grail than many",
                "I have a feeling you may need to come back and speak to me anyway",
            ],
        )
        .await?;
        Ok(())
    }
}
impl TalkNpcTrigger for BrotherGalahad {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? == (-1) {
                npcsay(cx, Some(player), Some(n), &["would you like a cup of tea?", "I'll just put the kettle on"])
                    .await?;
                player.message(cx, Some("Brother galahad hangs a kettle over the fire"))?;
                say(cx, Some(player), Some(n), &["I returned the holy grail to camelot"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I'm impressed",
                        "That's something I was never able to do",
                        "Half a moment your cup of tea is ready",
                    ],
                )
                .await?;
                player.message(cx, Some("Sir Galahad gives you a cup of tea"))?;
                give(cx, Some(player), ItemId::CUP_OF_TEA.id(), 1)?;
                return Ok(());
            }
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Welcome to my home",
                    "Its rare for me to have guests",
                    "would you like a cup of tea?",
                    "I'll just put the kettle on",
                ],
            )
            .await?;
            player.message(cx, Some("Brother galahad hangs a kettle over the fire"))?;
            let mut menu_ops: Arr<Option<String>> = arr![
                Some("Are you any relation to Sir Galahad?".to_string()),
                Some("do you get lonely here on your own?".to_string()),
            ];
            // Default Menu
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? >= 3)
                && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::HOLY_TABLE_NAPKIN.id(), None)?)
            {
                menu_ops = arr![
                    Some("Are you any relation to Sir Galahad?".to_string()),
                    Some("I'm on a quest to find the holy grail".to_string()),
                    Some("do you get lonely here on your own?".to_string()),
                    Some("I seek an item from the realm of the fisher king".to_string()),
                ];
            } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? >= 2 {
                menu_ops = arr![
                    Some("Are you any relation to Sir Galahad?".to_string()),
                    Some("I'm on a quest to find the holy grail".to_string()),
                    Some("do you get lonely here on your own?".to_string()),
                ];
            }
            let menu: i32 = multi_player_npc_bool_strs(cx, player, Some(n), false, &menu_ops.to_vec()).await?;
            //Are you any relation to Sir Galahad?
            if menu == 0 {
                say(cx, Some(player), Some(n), &["Are you any relation to Sir Galahad"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I am Sir Galahad",
                        "Though I've given up being a knight for now",
                        "I am now live as a solitary monk",
                        "I prefer to be known as brother rather than sir now",
                        "Half a moment your cup of tea is ready",
                    ],
                )
                .await?;
                player.message(cx, Some("Sir Galahad give you a cup of tea"))?;
                give(cx, Some(player), ItemId::CUP_OF_TEA.id(), 1)?;
            } else {
                //I'm on a quest to find the holy grail
                if (menu == 1) && (menu_ops.len() > 2) {
                    say(cx, Some(player), Some(n), &["I'm on a quest to find the holy grail"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ah the grail yes",
                            "that did fill be with wonder",
                            "Oh, that I could have stayed forever",
                            "The spear, the food, the people",
                        ],
                    )
                    .await?;
                    let sub_menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "So how can I find it?",
                            "What are you talking about?",
                            "Why did you leave",
                            "why didn't you bring the grail with you?",
                        ],
                    )
                    .await?;
                    //do not send over
                    if sub_menu == 0 {
                        say(cx, Some(player), Some(n), &["So how can I find it?"]).await?;
                        self.find_it(cx, player, n).await?;
                    } else if sub_menu == 1 {
                        say(cx, Some(player), Some(n), &["What are you talking about?"]).await?;
                        self.talking_about(cx, player, n).await?;
                    } else if sub_menu == 2 {
                        say(cx, Some(player), Some(n), &["Why did you leave?"]).await?;
                        self.leave(cx, player, n).await?;
                    } else if sub_menu == 3 {
                        say(cx, Some(player), Some(n), &["Why didn't you bring the grail with you?"]).await?;
                        self.didnt_bring(cx, player, n).await?;
                    }
                } else {
                    //do you get lonely here on your own?
                    if (menu == 2) || ((menu == 1) && (menu_ops.len() == 2)) {
                        say(cx, Some(player), Some(n), &["Do you get lonely out here on your own?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Sometimes I do yes",
                                "Still not many people to share my solidarity with",
                                "Most the religious men around here are worshippers od Saradomin",
                                "Half a moment your cup of tea is ready",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("Sir Galahad give you a cup of tea"))?;
                        give(cx, Some(player), ItemId::CUP_OF_TEA.id(), 1)?;
                    } else {
                        //I seek an item from the realm of the fisher king
                        if menu == 3 {
                            say(cx, Some(player), Some(n), &["I seek an item from the realm of the fisher king"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["when i left there", "I took this small cloth from the table as a keepsake"],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["I don't suppose I could borrow that?", "it could come in useful on my quest"],
                            )
                            .await?;
                            player.message(cx, Some("Galahad reluctantly passes you a small cloth"))?;
                            give(cx, Some(player), ItemId::HOLY_TABLE_NAPKIN.id(), 1)?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BROTHER_GALAHAD.id());
    }
}
