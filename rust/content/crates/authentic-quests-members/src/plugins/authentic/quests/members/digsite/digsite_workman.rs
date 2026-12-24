// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteWorkman.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DigsiteWorkman {
    me: Weak<DigsiteWorkman>,
}
impl DigsiteWorkman {
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteWorkman>> {
        Ok(Rc::new_cyclic(|me| DigsiteWorkman { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteWorkman> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn can_i_buy_it(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["Ooo no, I need it!"]).await?;
        Ok(())
    }
    pub async fn my_key(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["You don't think im going to fall for that do you ?", "Get lost!"]).await?;
        Ok(())
    }
}
impl TalkNpcTrigger for DigsiteWorkman {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::WORKMAN.id()) || (n.get_id(cx)? == NpcId::WORKMAN_UNDERGROUND.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::WORKMAN.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? {
                    -1 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Ah it's the great archaeologist!", "Congratulations on your discovery"],
                        )
                        .await?;
                    }
                    0 | 1 | 2 | 3 | 4 | 5 | 6 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Good day, what can I do for you ?"]).await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["What do you do here ?", "I'm not sure...", "Can I dig around here ?"],
                        )
                        .await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I am involved in various stages of the dig",
                                    "From the initial investigation to the installation of the mine shafts",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Oh okay, thanks"]).await?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["Well, let me know when you are"]).await?;
                        } else if menu == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You can only use the site you have the appropriate exam level for"],
                            )
                            .await?;
                            let sub_menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Appropriate exam level ?", "I am already skilled in digging"],
                            )
                            .await?;
                            if sub_menu == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Yes, only persons with the correct certificate of earth sciences can dig here",
                                        "A level 1 certificate will let you dig in a level 1 site and so on...",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["Oh, okay I understand"]).await?;
                            } else if sub_menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Well that's nice for you...",
                                        "You can't dig around here without a certificate though",
                                    ],
                                )
                                .await?;
                            }
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::WORKMAN_UNDERGROUND.id() {
                say(cx, Some(player), Some(n), &["Hello"]).await?;
                npcsay(cx, Some(player), Some(n), &["Well well...", "I have a visitor", "What are you doing here ?"])
                    .await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I have been invited to research here",
                        "I am not sure really",
                        "I'm here to get rich rich rich!",
                    ],
                )
                .await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Indeed you must be someone special to be allowed down here..."],
                    )
                    .await?;
                    let opt1: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Do you know where to find a specimen jar ?", "Do you know where to find a chest key"],
                    )
                    .await?;
                    if opt1 == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hmmm, let me think...", "Nope, can't help you there i'm afraid"],
                        )
                        .await?;
                    } else if opt1 == 1 {
                        npcsay(cx, Some(player), Some(n), &["Yes I might have one..."]).await?;
                        let opt2: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["I don't suppose I could use it ?", "Can I buy it from you ?", "Hey that's my key!"],
                        )
                        .await?;
                        if opt2 == 0 {
                            npcsay(cx, Some(player), Some(n), &["Aww, but I need it..."]).await?;
                            let opt3: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Please", "Can I buy it from you ?", "Hey that's my key!"],
                            )
                            .await?;
                            if opt3 == 0 {
                                npcsay(cx, Some(player), Some(n), &["I am not sure about this..."]).await?;
                                let opt4: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Aww...go on", "Can I buy it from you ?", "Hey that's my key!"],
                                )
                                .await?;
                                if opt4 == 0 {
                                    npcsay(cx, Some(player), Some(n), &["Hmmm...well I don't know"]).await?;
                                    let opt5: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["Pretty please!", "Can I buy it from you ?", "Hey that's my key!"],
                                    )
                                    .await?;
                                    if opt5 == 0 {
                                        npcsay(cx, Some(player), Some(n), &["You are trying to change my mind"])
                                            .await?;
                                        say(cx, Some(player), Some(n), &["Of course!"]).await?;
                                        let opt6: i32 = multi(
                                            cx,
                                            player,
                                            Some(n),
                                            &[
                                                "Pretty please with sugar on top!",
                                                "Can I buy it from you ?",
                                                "Hey that's my key!",
                                            ],
                                        )
                                        .await?;
                                        if opt6 == 0 {
                                            give(cx, Some(player), ItemId::DIGSITE_CHEST_KEY.id(), 1)?;
                                            npcsay(
                                                cx,
                                                Some(player),
                                                Some(n),
                                                &[
                                                    "All right, all right!",
                                                    "Stop begging I can't stand it.",
                                                    "Here's the key...take care of it",
                                                ],
                                            )
                                            .await?;
                                            say(cx, Some(player), Some(n), &["Thanks"]).await?;
                                        } else if opt6 == 1 {
                                            self.can_i_buy_it(cx, player, n).await?;
                                        } else if opt6 == 2 {
                                            self.my_key(cx, player, n).await?;
                                        }
                                    } else if opt5 == 1 {
                                        self.can_i_buy_it(cx, player, n).await?;
                                    } else if opt5 == 2 {
                                        self.my_key(cx, player, n).await?;
                                    }
                                } else if opt4 == 1 {
                                    self.can_i_buy_it(cx, player, n).await?;
                                } else if opt4 == 2 {
                                    self.my_key(cx, player, n).await?;
                                }
                            } else if opt3 == 1 {
                                self.can_i_buy_it(cx, player, n).await?;
                            } else if opt3 == 2 {
                                self.my_key(cx, player, n).await?;
                            }
                        } else if opt2 == 1 {
                            self.can_i_buy_it(cx, player, n).await?;
                        } else if opt2 == 2 {
                            self.my_key(cx, player, n).await?;
                        }
                    }
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["A miner without a clue - how funny"]).await?;
                } else if menu == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Oh, well don't forget that wealth and riches isn't everything..."],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for DigsiteWorkman {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, item: Item) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::WORKMAN.id()) && (item.get_catalog_id(cx)? == ItemId::DIGSITE_SCROLL.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::WORKMAN.id()) && (item.get_catalog_id(cx)? == ItemId::DIGSITE_SCROLL.id()) {
                say(cx, Some(player), Some(n), &["Here, have a look at this..."]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I give permission...blah de blah etc....",
                        "Okay that's all in order, you may use the mineshafts now",
                        "I'll hang onto this scroll shall I ?",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Thanks"]).await?;
                // The scroll may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DIGSITE_SCROLL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                if (!player.get_cache(cx)?.has_key(cx, Some("digsite_winshaft"))?)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? == 5)
                {
                    player.get_cache(cx)?.store(cx, Some("digsite_winshaft"), true)?;
                }
            }
            Ok(())
        })
    }
}
