// Translated from fastrsc/content/plugins/authentic/quests/free/SheepShearer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct SheepShearer {
    me: Weak<SheepShearer>,
}
impl SheepShearer {
    pub fn new(cx: &Cx) -> Result<Rc<SheepShearer>> {
        Ok(Rc::new_cyclic(|me| SheepShearer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SheepShearer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn fred_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "What are you doing on my land?",
                            "You're not the one who keeps leaving all my gates open?",
                            "And letting out all my sheep?",
                        ],
                    )
                    .await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["I'm looking for a quest", "I'm looking for something to kill", "I'm lost"],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You're after a quest, you say?",
                                "Actually I could do with a bit of help",
                                "My sheep are getting mighty woolly",
                                "If you could shear them",
                                "And while your at it spin the wool for me too",
                                "Yes, that's it. Bring me 20 balls of wool",
                                "And I'm sure I could sort out some sort of payment",
                                "Of course, there's the small matter of the thing",
                            ],
                        )
                        .await?;
                        let choice1: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Yes okay. I can do that",
                                "That doesn't sound a very exciting quest",
                                "What do you mean, the thing?",
                            ],
                        )
                        .await?;
                        if choice1 == 0 {
                            npcsay(cx, Some(player), Some(n), &["Ok I'll see you when you have some wool"]).await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                        } else if choice1 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well what do you expect if you ask a farmer for a quest?",
                                    "Now are you going to help me or not?",
                                ],
                            )
                            .await?;
                            let choice2: i32 =
                                multi(cx, player, Some(n), &["Yes okay. I can do that", "No I'll give it a miss"])
                                    .await?;
                            if choice2 == 0 {
                                npcsay(cx, Some(player), Some(n), &["Ok I'll see you when you have some wool"]).await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                            }
                        } else if choice1 == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I wouldn't worry about it",
                                    "Something ate all the previous shearers",
                                    "They probably got unlucky",
                                    "So are you going to help me?",
                                ],
                            )
                            .await?;
                            let choice2: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["Yes okay. I can do that", "Erm I'm a bit worried about this thing"],
                            )
                            .await?;
                            if choice2 == 0 {
                                npcsay(cx, Some(player), Some(n), &["Ok I'll see you when you have some wool"]).await?;
                                player.get_cache(cx)?.set(cx, "sheep_shearer_wool_count", 0)?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                            } else if choice2 == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "I'm sure it's nothing to worry about",
                                        "It's possible the other shearers aren't dead at all",
                                        "And are just hiding in the woods or something",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["I'm not convinced"]).await?;
                            }
                        }
                    } else if choice == 1 {
                        Box::pin(self.fred_dialogue(cx, player, n, Fred::KILL)).await?;
                    } else if choice == 2 {
                        Box::pin(self.fred_dialogue(cx, player, n, Fred::LOST)).await?;
                    }
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["How are you doing getting those balls of wool?"]).await?;
                    let mut total_wool: i32 = 0;
                    let mut wool_count: i32 =
                        player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::BALL_OF_WOOL.id())?;
                    if player.get_cache(cx)?.has_key(cx, Some("sheep_shearer_wool_count"))? {
                        total_wool = player.get_cache(cx)?.get_int(cx, "sheep_shearer_wool_count")?;
                        if (total_wool + wool_count) > 20 {
                            wool_count = 20 - total_wool;
                            total_wool = 20;
                        } else {
                            total_wool = wool_count + total_wool;
                        }
                    } else {
                        player.get_cache(cx)?.set(cx, "sheep_shearer_wool_count", 0)?;
                        if wool_count > 20 {
                            wool_count = 20;
                            total_wool = 20;
                        } else if wool_count < 0 {
                            wool_count = 0;
                        } else {
                            total_wool = wool_count;
                        }
                    }
                    if wool_count > 0 {
                        say(cx, Some(player), Some(n), &["I have some"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Give em here then"]).await?;
                        {
                            let mut i: i32 = 0;
                            while i < wool_count {
                                // A ball may be gone by this pass, only those given count, a deliberate deviation (design §2, U179).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::BALL_OF_WOOL.id())?))?
                                    == ((-1) as i64)
                                {
                                    total_wool -= wool_count - i;
                                    break;
                                }
                                mes(cx, &["You give Fred a ball of wool"])?;
                                delay(cx, 4).await?;
                                i += 1;
                            }
                        }
                        if total_wool >= 20 {
                            say(cx, Some(player), Some(n), &["Thats all of them"]).await?;
                            npcsay(cx, Some(player), Some(n), &["I guess I'd better pay you then"]).await?;
                            player.message(cx, Some("The farmer hands you some coins"))?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::SHEEP_SHEARER)
                                .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, -1)?;
                            player.get_cache(cx)?.remove(cx, Some("sheep_shearer_wool_count"))?;
                        } else {
                            say(cx, Some(player), Some(n), &["That's all I've got so far"]).await?;
                            player.get_cache(cx)?.set(cx, "sheep_shearer_wool_count", total_wool)?;
                            npcsay(cx, Some(player), Some(n), &["I need more before I can pay you"]).await?;
                            say(cx, Some(player), Some(n), &["Ok I'll work on it"]).await?;
                        }
                    } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WOOL.id(), Some(false))? {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well I've got some wool", "I've not managed to make it into a ball though"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["Well go find a spinning wheel then", "And get spinning"])
                            .await?;
                    } else {
                        say(cx, Some(player), Some(n), &["I haven't got any at the moment"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Ah well at least you haven't been eaten"]).await?;
                    }
                }
                -1 => {
                    npcsay(cx, Some(player), Some(n), &["What are you doing on my land?"]).await?;
                    let choice3: i32 =
                        multi(cx, player, Some(n), &["I'm looking for something to kill", "I'm lost"]).await?;
                    if choice3 == 0 {
                        Box::pin(self.fred_dialogue(cx, player, n, Fred::KILL)).await?;
                    } else if choice3 == 1 {
                        Box::pin(self.fred_dialogue(cx, player, n, Fred::LOST)).await?;
                    }
                }
                _ => {}
            }
        }
        match c_id {
            Fred::KILL => {
                npcsay(cx, Some(player), Some(n), &["What on my land?", "Leave my livestock alone you scoundrel"])
                    .await?;
            }
            Fred::LOST => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "How can you be lost?",
                        "Just follow the road east and south",
                        "You'll end up in Lumbridge fairly quickly",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for SheepShearer {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::SHEEP_SHEARER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Sheep shearer".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.sheep_shearer.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 60)?))?;
            player.message(cx, Some("Well done you have completed the sheep shearer quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.sheep_shearer.get().reward(cx)?;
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
impl TalkNpcTrigger for SheepShearer {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::FRED_THE_FARMER.id() {
                self.fred_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::FRED_THE_FARMER.id());
    }
}
pub struct Fred {
    me: Weak<Fred>,
}
impl Fred {
    pub const KILL: i32 = 0;
    pub const LOST: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<Fred>> {
        Ok(Rc::new_cyclic(|me| Fred { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Fred> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
