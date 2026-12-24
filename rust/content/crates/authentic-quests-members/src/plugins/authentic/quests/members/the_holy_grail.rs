// Translated from fastrsc/content/plugins/authentic/quests/members/TheHolyGrail.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::addobject;
use fastrsc_content_api::api::plugins::functions::at_quest_stage_player_i32_i32;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::set_quest_stage;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct TheHolyGrail {
    me: Weak<TheHolyGrail>,
}
impl TheHolyGrail {
    pub fn new(cx: &Cx) -> Result<Rc<TheHolyGrail>> {
        Ok(Rc::new_cyclic(|me| TheHolyGrail { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TheHolyGrail> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn be_his_heir(&self, cx: &Cx, player: Player, percival: Option<Npc>) -> Result<()> {
        say(cx, Some(player), percival, &["He is dying and wishes you to be his heir"]).await?;
        npcsay(
            cx,
            Some(player),
            percival,
            &["I have been told that before", "I have not been able to find that castle again though"],
        )
        .await?;
        say(cx, Some(player), percival, &["Well I do have the means to get us there - a magic whistle"]).await?;
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAGIC_WHISTLE.id(), Some(false))? {
            mes(cx, &["You give a whistle to Sir Percival"])?;
            delay(cx, 3).await?;
            mes(cx, &["You tell sir Percival what to do with the whistle"])?;
            delay(cx, 3).await?;
            // The whistle may be gone by the end of the wait, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MAGIC_WHISTLE.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            npcsay(cx, Some(player), percival, &["Ok I will see you there then"]).await?;
            player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
        } else {
            say(cx, Some(player), percival, &["I will just go and get you one"]).await?;
        }
        Ok(())
    }
}
impl QuestInterface for TheHolyGrail {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("The Holy Grail (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.the_holy_grail.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the holy grail quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.the_holy_grail.get().reward(cx)?;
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
            Ok(())
        })
    }
}
impl KillNpcTrigger for TheHolyGrail {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BLACK_KNIGHT_TITAN.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::BLACK_KNIGHT_TITAN.id() {
                if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::EXCALIBUR.id())? {
                    player.get_world(cx)?.register_item(
                        cx,
                        GroundItem::new(
                            cx,
                            player.get_world(cx)?,
                            ItemId::BIG_BONES.id(),
                            npc.get_x(cx)?,
                            npc.get_y(cx)?,
                            1,
                            Some(player),
                        )?,
                    )?;
                    npc.remove(cx)?;
                    player.message(cx, Some("Well done you have defeated the black knight titan"))?;
                    player.teleport_i32_i32_bool(cx, 414, 11, false)?;
                } else {
                    // should remove the original black knight, make dialogue if there is some black
                    // titan and add a new one
                    let other_titan: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BLACK_KNIGHT_TITAN.id(), 5)?;
                    if other_titan.is_none() {
                        let new_titan: Option<Npc> = addnpc_world_i32_i32_i32(
                            cx,
                            player.get_world(cx)?,
                            NpcId::BLACK_KNIGHT_TITAN.id(),
                            413,
                            11,
                        )?;
                        npc.remove(cx)?;
                    } else {
                        npc.teleport(cx, 413, 11)?;
                        npc.get_skills(cx)?.set_level(
                            cx,
                            skill::hits(cx)?.id(cx)?,
                            nn(&npc.get_def(cx)?)?.hits(cx)?,
                        )?;
                        npcsay(cx, Some(player), other_titan, &["You can't defeat me little man", "I'm invincible!"])
                            .await?;
                        npc.set_killed(cx, false)?;
                    }
                    player.message(cx, Some("Maybe you need something more to beat the titan"))?;
                }
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for TheHolyGrail {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 117) || (obj.get_id(cx)? == 116));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 117 {
                if ((player.get_quest_stage_quest_interface(cx, self.rc())? >= 1)
                    && at_quest_stage_player_i32_i32(
                        cx,
                        player,
                        fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL,
                        -1,
                    )?)
                    || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                {
                    do_door(cx, obj, player)?;
                } else {
                    player.message(cx, Some("The door won't open"))?;
                }
            }
            if obj.get_id(cx)? == 116 {
                player.message(cx, Some("You go through the door"))?;
                do_door(cx, obj, player)?;
                if (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::MAGIC_WHISTLE.id())? != 2)
                    && ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? >= 3)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)?
                            == (-1)))
                {
                    addobject(cx, ItemId::MAGIC_WHISTLE.id(), 1, 204, 2440, player)?;
                    addobject(cx, ItemId::MAGIC_WHISTLE.id(), 1, 204, 2440, player)?;
                }
            }
            Ok(())
        })
    }
}
impl OpInvTrigger for TheHolyGrail {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(((item.get_catalog_id(cx)? == ItemId::MAGIC_WHISTLE.id())
            || (item.get_catalog_id(cx)? == ItemId::BELL.id()))
            || (item.get_catalog_id(cx)? == ItemId::MAGIC_GOLDEN_FEATHER.id()));
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::MAGIC_WHISTLE.id() {
                if nn(&player.get_location(cx)?)?.in_bounds(cx, 490, 652, 491, 653)? {
                    // SQUARE PLOT
                    if (player.get_quest_stage_quest_interface(cx, self.rc())? == 5)
                        || (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                    {
                        player.teleport_i32_i32_bool(cx, 492, 18, false)?;
                    } else {
                        player.teleport_i32_i32_bool(cx, 396, 18, false)?;
                    }
                } else if nn(&player.get_location(cx)?)?.in_bounds(cx, 388, 4, 427, 40)? {
                    // 1st
                    // ISLAND
                    player.teleport_i32_i32_bool(cx, 490, 651, false)?;
                } else if (nn(&player.get_location(cx)?)?.in_bounds(cx, 484, 4, 523, 40)?
                    || nn(&player.get_location(cx)?)?.in_bounds(cx, 511, 976, 519, 984)?)
                    || nn(&player.get_location(cx)?)?.in_bounds(cx, 511, 1920, 518, 1925)?
                {
                    // 2nd
                    // ISLAND
                    // -
                    // 2nd
                    // floor
                    // -
                    // top
                    // floor
                    // castle.
                    player.teleport_i32_i32_bool(cx, 490, 651, false)?;
                } else {
                    mes(cx, &["The whistle makes no noise"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["It will not work in this location"])?;
                    delay(cx, 3).await?;
                }
            } else if item.get_catalog_id(cx)? == ItemId::BELL.id() {
                player.message(cx, Some("Ting a ling a ling"))?;
                if nn(&player.get_location(cx)?)?.in_bounds(cx, 411, 27, 425, 40)? {
                    if nn(&data_conversions::get_random(cx)?)?.next_boolean(cx)? {
                        let maiden: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MAIDEN.id(), 5)?;
                        if maiden.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                maiden,
                                &["welcome to the grail castle", "you should come inside", "It's cold out there"],
                            )
                            .await?;
                        }
                    }
                    player.message(cx, Some("Somehow you are now inside the castle"))?;
                    player.teleport_i32_i32_bool(cx, 420, 35, false)?;
                }
            } else {
                //Prod sack = 328, 446
                if item.get_catalog_id(cx)? == ItemId::MAGIC_GOLDEN_FEATHER.id() {
                    let x: i32 = nn(&player.get_location(cx)?)?.get_x(cx)?;
                    let y: i32 = nn(&player.get_location(cx)?)?.get_y(cx)?;
                    let s_x: i32 = 328;
                    let s_y: i32 = 446;
                    let p_x: i32 = x - s_x;
                    let p_y: i32 = y - s_y;
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        player.message(cx, Some("nothing interesting happens"))?;
                    } else if (p_y.wrapping_abs() > p_x.wrapping_abs()) && (y <= s_y) {
                        player.message(cx, Some("the feather points south"))?;
                    } else if (p_x.wrapping_abs() > p_y.wrapping_abs()) && (x > s_x) {
                        player.message(cx, Some("the feather points east"))?;
                    } else if x < s_x {
                        player.message(cx, Some("the feather points west"))?;
                    } else if (p_y.wrapping_abs() > p_x.wrapping_abs()) && (y >= s_y) {
                        player.message(cx, Some("the feather points north"))?;
                    } else {
                        // TODO we may or may not need this.
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for TheHolyGrail {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 408);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 408 {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 4 {
                    mes(cx, &["You hear muffled noises from the sack"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("You open the sack"))?;
                    let percival: Option<Npc> = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::SIR_PERCIVAL.id(),
                        328,
                        446,
                        TimeUnit::SECONDS.to_millis(cx, 64)? as i32,
                    )?;
                    npcsay(cx, Some(player), percival, &["Wow thankyou", "I could hardly breathe in there"]).await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        percival,
                        &[
                            "How did you end up in a sack?",
                            "Come with me, I shall make you a king",
                            "Your father wishes to speak to you",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            percival,
                            &[
                                "It's a little embarrassing really",
                                "After going on a long and challenging quest",
                                "to retrieve the boots of arkaneeses",
                                "defeating many powerful enemies on the way",
                                "I fell into a goblin trap",
                                "I've been kept as a slave here for the last 3 months",
                                "a day or so ago, they decided it was a fun game",
                                "To put me in this sack",
                                "Then they forgot about me",
                                "I'm now very hungry and my bones feel very stiff",
                            ],
                        )
                        .await?;
                        let menu2: i32 = multi(
                            cx,
                            player,
                            percival,
                            &["Come with me, I shall make you a king", "Your father wishes to speak to you"],
                        )
                        .await?;
                        if menu2 == 0 {
                            npcsay(cx, Some(player), percival, &["What are you talking about?", "The king of where?"])
                                .await?;
                            say(
                                cx,
                                Some(player),
                                percival,
                                &["Your father is apparently someone called the fisher king"],
                            )
                            .await?;
                            self.be_his_heir(cx, player, percival).await?;
                        } else if menu2 == 1 {
                            npcsay(cx, Some(player), percival, &["My father? you have spoken to him recently?"])
                                .await?;
                            self.be_his_heir(cx, player, percival).await?;
                        }
                    } else if menu == 1 {
                        npcsay(cx, Some(player), percival, &["What are you talking about?", "The king of where?"])
                            .await?;
                        say(cx, Some(player), percival, &["Your father is apparently someone called the fisher king"])
                            .await?;
                        self.be_his_heir(cx, player, percival).await?;
                    } else if menu == 2 {
                        npcsay(cx, Some(player), percival, &["My father? you have spoken to him recently?"]).await?;
                        self.be_his_heir(cx, player, percival).await?;
                    }
                } else {
                    player.message(cx, Some("nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for TheHolyGrail {
    /// playerTalk(p,n, "You feel that the grail shouldn't be moved");
    /// playerTalk(p,n,
    /// "You must complete some task here before you are worthy");
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((i.get_id(cx)? == ItemId::HOLY_GRAIL.id()) && (i.get_x(cx)? == 418)) && (i.get_y(cx)? == 1924) {
                mes(cx, &["You feel that the grail shouldn't be moved"])?;
                delay(cx, 3).await?;
                mes(cx, &["You must complete some task here before you are worthy"])?;
                delay(cx, 3).await?;
            }
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(((i.get_id(cx)? == ItemId::HOLY_GRAIL.id()) && (i.get_x(cx)? == 418)) && (i.get_y(cx)? == 1924));
    }
}
impl TalkNpcTrigger for TheHolyGrail {
    /// NPCS: #275 King Arthur - NPC HANDLED IN MERLINS CRYSTAL QUEST FILE. #287 is Merlin trapped
    /// Merlin should be the one of library (393)
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::MERLIN_LIBRARY.id(),
                NpcId::BLACK_KNIGHT_TITAN.id(),
                NpcId::UNHAPPY_PEASANT.id(),
                NpcId::FISHERMAN.id(),
                NpcId::FISHER_KING.id(),
                NpcId::KING_PERCIVAL.id(),
                NpcId::HAPPY_PEASANT.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::MERLIN_LIBRARY.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? {
                    1 | 2 | 3 => {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hello King Arthur has sent me on a quest for the holy grail",
                                "He thought you could offer some assistance",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah yes the holy grail",
                                "That is a powerful artifact indeed",
                                "Returning it here would help Camelot a lot",
                                "Due to its nature the holy grail is likely to reside in a holy place",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Any suggestions?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I believe there is a holy island somewhere not far away",
                                "I'm not entirely sure",
                                "I spent too long inside that crystal",
                                "Anyway go and talk to someone over there",
                                "I suppose you could also try speaking to Sir Galahad",
                                "He returned from the quest many years after everyone else",
                                "He seems to know something about it",
                                "but he can only speak about those experiences cryptically",
                            ],
                        )
                        .await?;
                        if player.get_quest_stage_quest_interface(cx, self.rc())? == 1 {
                            set_quest_stage(cx, player, self.rc(), 2)?;
                        }
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Thankyou for the advice", "Where can I find Sir Galahad?"],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["Thankyou for the advice"]).await?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["Where can I find Sir Galahad"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Galahad now lives a life of religious contemplation",
                                    "He lives somewhere west of McGrubors Wood",
                                ],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello I'm working on a new spell", "To turn people into hedgehogs"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::BLACK_KNIGHT_TITAN.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I am the black knight titan", "You must pass through me before you can continue in this realm"],
                )
                .await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["Ok, have at ye oh evil knight", "Actually I think I'll run away"])
                        .await?;
                if menu == 0 {
                    delay(cx, 2).await?;
                    n.set_chasing(cx, Some(player))?;
                }
            } else if n.get_id(cx)? == NpcId::UNHAPPY_PEASANT.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Woe is me", "Our crops are all failing", "How shall I feed myself this winter?"],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::FISHERMAN.id() {
                npcsay(cx, Some(player), Some(n), &["Hi - I don't get many visitors here"]).await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["How's the fishing?", "Any idea how to get into the castle?", "Yes well this place is a dump"],
                )
                .await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Not amazing",
                            "Not many fish can live in this gungey stuff",
                            "I remember when this was a pleasant river",
                            "Teaming with every sort of fish",
                        ],
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["why thats easy", "just ring one of the bells outside"])
                        .await?;
                    say(cx, Some(player), Some(n), &["I didn't see any bells"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["You must be blind then", "There's always bells there when I go to the castle"],
                    )
                    .await?;
                    addobject(cx, ItemId::BELL.id(), 1, 421, 30, player)?;
                } else if menu == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "This place used to be very beautiful",
                            "However as our king grows old and weak",
                            "the land seems to be dying too",
                        ],
                    )
                    .await?;
                }
            } else if n.get_id(cx)? == NpcId::FISHER_KING.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Ah you got inside at last",
                        "You spent all that time fumbling around outside",
                        "I thought you'd never make it here",
                    ],
                )
                .await?;
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 3 {
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
                }
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["How did you know what I have been doing?", "I seek the holy grail", "You don't look too well"],
                )
                .await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Oh I can see what is happening in my realm",
                            "I have sent clues to help you get here",
                            "Such as the fisherman",
                            "And the crone",
                        ],
                    )
                    .await?;
                    let mm: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["I seek the holy grail", "You don't look too well", "Do you mind if I have a look around?"],
                    )
                    .await?;
                    if mm == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah excellent, a knight come to seek the holy grail",
                                "Maybe now our land can be restored to it's former glory",
                                "At the moment the grail cannot be removed from the castle",
                                "legend has it a questing knight will one day",
                                "Work out how to restore our land",
                                "then he will claim the grail as his prize",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Any ideas how I can restore the land?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["None at all"]).await?;
                        let m: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["You don't look to well", "Do you mind if I have a look around?"],
                        )
                        .await?;
                        //do not send over
                        if m == 0 {
                            say(cx, Some(player), Some(n), &["You don't look too well"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Nope I don't feel so good either",
                                    "I fear my life is running short",
                                    "Alas my son and heir is not here",
                                    "I am waiting for my son to return to this castle",
                                    "If you could find my son that would be a great weight off my shoulders",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Who is your son?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["He is known as Percival", "I believe he is a knight of the round table"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I shall go and see if I can find him"]).await?;
                        } else if m == 1 {
                            say(cx, Some(player), Some(n), &["Do you mind if I have a look around?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["No not at all, be my guest"]).await?;
                        }
                    } else if mm == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Nope I don't feel so good either",
                                "I fear my life is running short",
                                "Alas my son and heir is not here",
                                "I am waiting for my son to return to this castle",
                                "If you could find my son that would be a great weight off my shoulders",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Who is your son?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["He is known as Percival", "I believe he is a knight of the round table"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["I shall go and see if I can find him"]).await?;
                    } else if mm == 2 {
                        npcsay(cx, Some(player), Some(n), &["No not at all, be my guest"]).await?;
                    }
                } else if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ah excellent, a knight come to seek the holy grail",
                            "Maybe now our land can be restored to it's former glory",
                            "At the moment the grail cannot be removed from the castle",
                            "legend has it a questing knight will one day",
                            "Work out how to restore our land",
                            "then he will claim the grail as his prize",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Any ideas how I can restore the land?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["None at all"]).await?;
                    let m: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["You don't look to well", "Do you mind if I have a look around?"],
                    )
                    .await?;
                    //do not send over
                    if m == 0 {
                        say(cx, Some(player), Some(n), &["You don't look too well"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Nope I don't feel so good either",
                                "I fear my life is running short",
                                "Alas my son and heir is not here",
                                "I am waiting for my son to return to this castle",
                                "If you could find my son that would be a great weight off my shoulders",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Who is your son?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["He is known as Percival", "I believe he is a knight of the round table"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["I shall go and see if I can find him"]).await?;
                    } else if m == 1 {
                        say(cx, Some(player), Some(n), &["Do you mind if I have a look around?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["No not at all, be my guest"]).await?;
                    }
                } else if menu == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Nope I don't feel so good either",
                            "I fear my life is running short",
                            "Alas my son and heir is not here",
                            "I am waiting for my son to return to this castle",
                            "If you could find my son that would be a great weight off my shoulders",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Who is your son?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["He is known as Percival", "I believe he is a knight of the round table"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["I shall go and see if I can find him"]).await?;
                }
            } else if n.get_id(cx)? == NpcId::KING_PERCIVAL.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You missed all the excitement",
                        "I got here and agreed to take over duties as king here",
                        "Then before my eyes the most miraculous changes occured here",
                        "Grass and trees were growing outside before our very eyes",
                        "Thankyou very much for showing me the way home",
                    ],
                )
                .await?;
            } else if n.get_id(cx)? == NpcId::HAPPY_PEASANT.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Oh happy day", "suddenly our crops are growing again", "It'll be a bumper harvest this year"],
                )
                .await?;
            }
            Ok(())
        })
    }
}
