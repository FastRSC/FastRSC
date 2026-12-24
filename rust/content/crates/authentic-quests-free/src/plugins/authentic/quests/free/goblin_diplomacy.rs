// Translated from fastrsc/content/plugins/authentic/quests/free/GoblinDiplomacy.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::content::minigame::combatodyssey::tier::Tier;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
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
use fastrsc_content_common::plugins::custom::minigames::combat_odyssey::CombatOdyssey;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct GoblinDiplomacy {
    me: Weak<GoblinDiplomacy>,
}
impl GoblinDiplomacy {
    pub fn new(cx: &Cx) -> Result<Rc<GoblinDiplomacy>> {
        Ok(Rc::new_cyclic(|me| GoblinDiplomacy { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GoblinDiplomacy> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl QuestInterface for GoblinDiplomacy {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::GOBLIN_DIPLOMACY);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Goblin diplomacy".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.goblin_diplomacy.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_config(cx)?.influence_instead_qp(cx)? {
                player.message(cx, Some("Well done you have completed the goblin quest"))?;
            } else {
                player.message(cx, Some("Well done you have completed the goblin diplomacy quest"))?;
            }
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.goblin_diplomacy.get().reward(cx)?;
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
            player.message(cx, Some("general wartface gives you a gold bar as thanks"))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new_i32_i32(cx, ItemId::GOLD_BAR.id(), 1)?))?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for GoblinDiplomacy {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let other_goblin: Option<Npc> = if n.get_id(cx)? == NpcId::GENERAL_WARTFACE.id() {
                player.get_world(cx)?.get_npc(cx, NpcId::GENERAL_BENTNOZE.id(), 314, 330, 441, 457)?
            } else {
                player.get_world(cx)?.get_npc(cx, NpcId::GENERAL_WARTFACE.id(), 321, 445, 326, 449)?
            };
            if (n.get_id(cx)? == NpcId::GENERAL_WARTFACE.id()) || (n.get_id(cx)? == NpcId::GENERAL_BENTNOZE.id()) {
                // a deliberate deviation (design §2, U221): Wartface leads whichever general is clicked, as the recordings
                // show.
                let wartface: Option<Npc> =
                    if n.get_id(cx)? == NpcId::GENERAL_WARTFACE.id() { Some(n) } else { other_goblin };
                let bentnoze: Option<Npc> =
                    if n.get_id(cx)? == NpcId::GENERAL_WARTFACE.id() { other_goblin } else { Some(n) };
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                    npcsay(cx, Some(player), wartface, &["green armour best"]).await?;
                    npcsay(cx, Some(player), bentnoze, &["No no Red every time"]).await?;
                    npcsay(cx, Some(player), wartface, &["go away human, we busy"]).await?;
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 1 {
                    npcsay(cx, Some(player), wartface, &["green armour best"]).await?;
                    npcsay(cx, Some(player), bentnoze, &["No no Red every time"]).await?;
                    npcsay(cx, Some(player), wartface, &["go away human, we busy"]).await?;
                    let option: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "Why are you arguing about the colour of your armour?",
                            "Wouldn't you prefer peace?",
                            "Do you want me to pick an armour colour for you?",
                        ],
                    )
                    .await?;
                    //do not send over
                    match option {
                        0 => {
                            // yes
                            say(cx, Some(player), Some(n), &["Why are you arguing about the colour of your armour?"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                wartface,
                                &[
                                    "We decide to celebrate goblin new century",
                                    "By changing the colour of our armour",
                                    "Light blue get boring after a bit",
                                    "And we want change",
                                    "Problem is they want different change to us",
                                ],
                            )
                            .await?;
                        }
                        1 => {
                            // No
                            say(cx, Some(player), Some(n), &["Wouldn't you prefer peace"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                wartface,
                                &["Yeah peace is good as long as it is peace wearing Green armour"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                bentnoze,
                                &["But green to much like skin!", "Nearly make you look naked!"],
                            )
                            .await?;
                        }
                        2 => {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Do you want me to pick an armour colour for you?",
                                    "different to either green or red",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                wartface,
                                &[
                                    "Hmm me dunno what that'd look like",
                                    "You'd have to bring me some, so us could decide",
                                ],
                            )
                            .await?;
                            npcsay(cx, Some(player), bentnoze, &["Yep bring us orange armour"]).await?;
                            npcsay(cx, Some(player), wartface, &["Yep orange might be good"]).await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                        }
                        _ => {}
                    }
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 2 {
                    npcsay(cx, Some(player), wartface, &["Oh it you"]).await?;
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::ORANGE_GOBLIN_ARMOUR.id())? {
                        say(cx, Some(player), Some(n), &["I have some orange armour"]).await?;
                        mes(cx, &["You give some goblin armour to the goblins"])?;
                        delay(cx, 3).await?;
                        // The armour may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::ORANGE_GOBLIN_ARMOUR.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), wartface, &["No I don't like that much"]).await?;
                        npcsay(cx, Some(player), bentnoze, &["It clashes with my skin colour"]).await?;
                        npcsay(cx, Some(player), wartface, &["Try bringing us dark blue armour"]).await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                    } else {
                        npcsay(cx, Some(player), wartface, &["Have you got some orange goblin armour yet?"]).await?;
                        say(cx, Some(player), Some(n), &["Err no"]).await?;
                        npcsay(cx, Some(player), wartface, &["Come back when you have some"]).await?;
                    }
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 3 {
                    npcsay(cx, Some(player), wartface, &["Oh it you"]).await?;
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BLUE_GOBLIN_ARMOUR.id())? {
                        say(cx, Some(player), Some(n), &["I have some dark blue armour"]).await?;
                        mes(cx, &["You give some goblin armour to the goblins"])?;
                        delay(cx, 3).await?;
                        // The armour may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BLUE_GOBLIN_ARMOUR.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), wartface, &["Doesn't seem quite right"]).await?;
                        npcsay(cx, Some(player), bentnoze, &["maybe if it was a bit lighter"]).await?;
                        npcsay(cx, Some(player), wartface, &["Yeah try light blue"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I thought that was the amour you were changing from",
                                "But never mind, anything is worth a try",
                            ],
                        )
                        .await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 4)?;
                    } else {
                        npcsay(cx, Some(player), wartface, &["Have you got some Dark Blue goblin armour yet?"]).await?;
                        say(cx, Some(player), Some(n), &["Err no"]).await?;
                        npcsay(cx, Some(player), wartface, &["Come back when you have some"]).await?;
                    }
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 4 {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::GOBLIN_ARMOUR.id())? {
                        say(cx, Some(player), Some(n), &["Ok I've got light blue armour"]).await?;
                        mes(cx, &["You give some goblin armour to the goblins"])?;
                        delay(cx, 3).await?;
                        // The armour may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GOBLIN_ARMOUR.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), wartface, &["That is rather nice"]).await?;
                        npcsay(cx, Some(player), bentnoze, &["Yes I could see myself wearing somethin' like that"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            wartface,
                            &["It' a deal then", "Light blue it is", "Thank you for sorting our argument"],
                        )
                        .await?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::GOBLIN_DIPLOMACY)
                            .await?;
                    } else {
                        npcsay(cx, Some(player), wartface, &["Have you got some Light Blue goblin armour yet?"])
                            .await?;
                        say(cx, Some(player), Some(n), &["Err no"]).await?;
                        npcsay(cx, Some(player), wartface, &["Come back when you have some"]).await?;
                    }
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    // COMPLETED
                    if nn(&config(cx)?)?.want_combat_odyssey(cx)? {
                        if CombatOdyssey::get_intro_stage(cx, player)? == CombatOdyssey::MET_BIGGUM {
                            if CombatOdyssey::biggum_missing(cx).await? {
                                return Ok(());
                            }
                            let new_tier: i32 = 0;
                            CombatOdyssey::biggum_say(
                                cx,
                                player,
                                arr![
                                    Some("Generals of lowland village!".to_string()),
                                    Some("Big dumb human is on big long killing spree for Radimus".to_string()),
                                    Some("What kills to do?".to_string()),
                                ],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["Ha! Dis gon be gud"]).await?;
                            npcsay(cx, Some(player), other_goblin, &["Shut up warty and give tasks"]).await?;
                            npcsay(cx, Some(player), Some(n), &["You shut up and give tasks!"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                other_goblin,
                                &["Flodrot pay attention cause humans not too bright"],
                            )
                            .await?;
                            CombatOdyssey::biggum_say(
                                cx,
                                player,
                                arr![Some("Yes yes, give things to kill".to_string()),],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &nn(&nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?)?
                                    .get_tasks_and_counts(cx)?
                                    .to_vec(),
                            )
                            .await?;
                            npcsay(cx, Some(player), other_goblin, &["Human can ask Flodrot what to kill first"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["Come back to us when done with these"]).await?;
                            CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                            return Ok(());
                        } else if CombatOdyssey::get_current_tier(cx, player)? == 0 {
                            if CombatOdyssey::is_tier_completed(cx, player)? {
                                if CombatOdyssey::biggum_missing(cx).await? {
                                    return Ok(());
                                }
                                let new_tier: i32 = 1;
                                // We do this first since the rewards are associated with the next tier.
                                CombatOdyssey::assign_new_tier(cx, player, new_tier)?;
                                npcsay(cx, Some(player), other_goblin, &["Well done human"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Here is little help for final task we give"])
                                    .await?;
                                CombatOdyssey::give_rewards(cx, player, n).await?;
                                npcsay(cx, Some(player), other_goblin, &["Last thing to kill is"]).await?;
                                let tier: Option<Tier> =
                                    nn(&player.get_world(cx)?.get_combat_odyssey(cx)?)?.get_tier(cx, new_tier)?;
                                npcsay(cx, Some(player), other_goblin, &nn(&tier)?.get_tasks_and_counts(cx)?.to_vec())
                                    .await?;
                                npcsay(cx, Some(player), Some(n), &["Go talk with Thormac the sorcerer when done"])
                                    .await?;
                            } else {
                                npcsay(cx, Some(player), Some(n), &["Talk to Flodrot, he know what to kill"]).await?;
                            }
                            return Ok(());
                        }
                    }
                    if (nn(&config(cx)?)?.want_combat_odyssey(cx)?
                        && (CombatOdyssey::get_current_tier(cx, player)? > 0))
                        || ((CombatOdyssey::get_intro_stage(cx, player)? == CombatOdyssey::NOT_STARTED)
                            && (CombatOdyssey::get_prestige(cx, Some(player))? > 0))
                    {
                        npcsay(cx, Some(player), wartface, &["Now you've solved our argument and killed thousands we gotta think of something else to do", ]).await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            wartface,
                            &["Now you've solved our argument we gotta think of something else to do"],
                        )
                        .await?;
                    }
                    npcsay(cx, Some(player), bentnoze, &["Yep, we bored now"]).await?;
                }
            } else if n.get_id(cx)? == NpcId::GOBLIN_RED_ARMOUR_LVL13.id() {
                npcsay(cx, Some(player), Some(n), &["Red Armour best"]).await?;
                let gobopt: i32 = multi(cx, player, Some(n), &["Err Ok", "Why is red best?"]).await?;
                if gobopt == 1 {
                    npcsay(cx, Some(player), Some(n), &["Cos General Bentnoze says so", "And he bigger than me"])
                        .await?;
                }
            } else if n.get_id(cx)? == NpcId::GOBLIN_GREEN_ARMOUR_LVL13.id() {
                npcsay(cx, Some(player), Some(n), &["green Armour best"]).await?;
                let gobopt: i32 = multi(cx, player, Some(n), &["Err Ok", "Why is green best?"]).await?;
                if gobopt == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I forgot now", "but General Wartface says it is", "So it must be"],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((((n.get_id(cx)? == NpcId::GENERAL_WARTFACE.id())
            || (n.get_id(cx)? == NpcId::GENERAL_BENTNOZE.id()))
            || (n.get_id(cx)? == NpcId::GOBLIN_RED_ARMOUR_LVL13.id()))
            || (n.get_id(cx)? == NpcId::GOBLIN_GREEN_ARMOUR_LVL13.id()));
    }
}
