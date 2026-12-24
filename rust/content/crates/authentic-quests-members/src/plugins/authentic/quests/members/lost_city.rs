// Translated from fastrsc/content/plugins/authentic/quests/members/LostCity.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::at_quest_stage;
use fastrsc_content_api::api::plugins::functions::at_quest_stages_player_quest_interface_i32s;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::complete_quest;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_quest_stage;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::set_current_level;
use fastrsc_content_api::api::plugins::functions::set_quest_stage;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

/// The static fields of `LostCity` that are no constants, one set per world.
pub struct LostCityStatics {
    pub logger: Field<Logger>,
}
impl Statics for LostCityStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"LostCity".to_string())?;
        Ok(LostCityStatics { logger: Field::new(st_logger) })
    }
}
pub struct LostCity {
    me: Weak<LostCity>,
    /* Objects */
    pub leprochaun_tree: Field<i32>,
    pub entrana_ladder: Field<i32>,
    pub dramen_tree: Field<i32>,
    pub magic_door: Field<i32>,
    pub zanaris_door: Field<i32>,
}
impl LostCity {
    pub fn new(cx: &Cx) -> Result<Rc<LostCity>> {
        #[allow(unused_mut)]
        let mut this_leprochaun_tree: i32 = 237;
        #[allow(unused_mut)]
        let mut this_entrana_ladder: i32 = 244;
        #[allow(unused_mut)]
        let mut this_dramen_tree: i32 = 245;
        #[allow(unused_mut)]
        let mut this_magic_door: i32 = 65;
        #[allow(unused_mut)]
        let mut this_zanaris_door: i32 = 66;
        Ok(Rc::new_cyclic(|me| LostCity {
            me: me.clone(),
            leprochaun_tree: Field::new(this_leprochaun_tree),
            entrana_ladder: Field::new(this_entrana_ladder),
            dramen_tree: Field::new(this_dramen_tree),
            magic_door: Field::new(this_magic_door),
            zanaris_door: Field::new(this_zanaris_door),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LostCity> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    // All recreated/reconstructed
    pub async fn free_player_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        if data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::ADVENTURER_ARCHER.id(),
                NpcId::ADVENTURER_CLERIC.id(),
                NpcId::ADVENTURER_WARRIOR.id(),
                NpcId::ADVENTURER_WIZARD.id(),
            ]),
            n.get_id(cx)?,
        )? {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["hello adventurer", "can't talk here", "meet me in a members world so we can talk"],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn zanaris_menu(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        let next_option: i32 =
            multi(cx, player, Some(n), &["If it's hidden how are you planning to find it", "There's no such thing"])
                .await?;
        if next_option == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Well we don't want to tell others that", "We want all the glory of finding it for ourselves"],
            )
            .await?;
            let after_option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["please tell me", "looks like you don't know either if you're sitting around here"],
            )
            .await?;
            //do not send over
            if after_option == 0 {
                say(cx, Some(player), Some(n), &["Please tell me"]).await?;
                npcsay(cx, Some(player), Some(n), &["No"]).await?;
            } else if after_option == 1 {
                say(cx, Some(player), Some(n), &["looks like you don't know either if you're sitting around here"])
                    .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Of course we know",
                        "We haven't worked out which tree the stupid leprechaun is in yet",
                        "Oops I didn't mean to tell you that",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["So a Leprechaun knows where Zanaris is?"]).await?;
                npcsay(cx, Some(player), Some(n), &["Eerm", "yes"]).await?;
                say(cx, Some(player), Some(n), &["And he's in a tree somewhere around here", "thankyou very much"])
                    .await?;
                set_quest_stage(cx, player, self.rc(), 1)?;
            }
        } else if next_option == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Well when we find which tree the leprechaun is in",
                    "You can eat those words",
                    "Oops I didn't mean to tell you that",
                ],
            )
            .await?;
            say(cx, Some(player), Some(n), &["So a Leprechaun knows where Zanaris is?"]).await?;
            npcsay(cx, Some(player), Some(n), &["Eerm", "yes"]).await?;
            say(cx, Some(player), Some(n), &["And he's in a tree somewhere around here", "thankyou very much"]).await?;
            set_quest_stage(cx, player, self.rc(), 1)?;
        }
        Ok(())
    }
    pub fn get_woodcut_axe(cx: &Cx, player: Player) -> Result<i32> {
        let mut axe_id: i32 = -1;
        for a in formulae::woodcutting_axe_ids(cx)?.to_vec() {
            if nn(&config(cx)?)?.want_equipment_tab(cx)? {
                if player.get_carried_items(cx)?.get_equipment(cx)?.search_equipment_for_item(cx, a)? != (-1) {
                    axe_id = a;
                    break;
                }
            }
            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, a)? > 0 {
                axe_id = a;
                break;
            }
        }
        return Ok(axe_id);
    }
}
impl QuestInterface for LostCity {
    /// Quest stage 1: Talked to adventurer Quest stage 2: Talked to leprechaun
    /// Quest stage 3: Chopped the spirit tree Quest stage 4: Defeated the spirit
    /// tree.
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::LOST_CITY);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Lost City (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.lost_city.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.lost_city.get().reward(cx)?;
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
            player.message(cx, Some("Well done you have completed the Lost City of Zanaris quest"))?;
            Ok(())
        })
    }
}
impl AttackNpcTrigger for LostCity {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move { Ok(()) })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        if (n.get_id(cx)? == NpcId::TREE_SPIRIT.id()) && (!at_quest_stage(cx, player, self.rc(), 3)?) {
            return Ok(true); // We return true here only because we want to block the default attack action.
        }
        return Ok(false);
    }
}
impl KillNpcTrigger for LostCity {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::TREE_SPIRIT.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if at_quest_stage(cx, player, self.rc(), 3)? {
                set_quest_stage(cx, player, self.rc(), 4)?;
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for LostCity {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[Obj::from(self.magic_door.get()), Obj::from(self.zanaris_door.get())],
        )?);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == self.magic_door.get() {
                player.teleport_i32_i32_bool(cx, 109, 245, true)?;
                delay_none(cx).await?;
                player.message(cx, Some("you go through the door and find yourself somewhere else"))?;
            } else if obj.get_id(cx)? == self.zanaris_door.get() {
                if (player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::DRAMEN_STAFF.id())?
                    && at_quest_stages_player_quest_interface_i32s(cx, player, self.rc(), &[4, -1])?)
                    && player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)?
                {
                    mes(cx, &["The world starts to shimmer"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You find yourself in different surroundings"])?;
                    delay(cx, 3).await?;
                    if get_quest_stage(cx, player, self.rc())? != (-1) {
                        teleport(cx, player, 126, 3518)?;
                        complete_quest(cx, player, self.rc()).await?;
                    } else {
                        teleport(cx, player, 126, 3518)?;
                    }
                } else {
                    do_door(cx, obj, player)?;
                    player.message(cx, Some("you go through the door and find yourself in a shed."))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for LostCity {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(self.leprochaun_tree.get()),
                Obj::from(self.entrana_ladder.get()),
                Obj::from(self.dramen_tree.get()),
            ],
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                244 => {
                    let monk: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MONK_OF_ENTRANA_ENTRANA.id(), 10)?;
                    if monk.is_some() {
                        nn(&monk)?.initialize_talk_script(cx, player)?;
                    }
                }
                237 => {
                    if at_quest_stage(cx, player, self.rc(), 0)?
                        || (!player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)?)
                    {
                        player.message(cx, Some("There is nothing in this tree"))?;
                    } else if (get_quest_stage(cx, player, self.rc())? >= 1)
                        && (get_quest_stage(cx, player, self.rc())? <= 3)
                    {
                        let leprechaun: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::LEPRECHAUN.id(), 15)?;
                        if leprechaun.is_some() {
                            player.message(cx, Some("There is nothing in this tree"))?;
                        } else {
                            player.message(cx, Some("A Leprechaun jumps down from the tree and runs off"))?;
                            let lepr: Option<Npc> = addnpc(
                                cx,
                                player.get_world(cx)?,
                                NpcId::LEPRECHAUN.id(),
                                172,
                                661,
                                TimeUnit::SECONDS.to_millis(cx, 180)? as i32,
                            )?;
                            nn(&lepr)?.walk(cx, 173, 661)?;
                            let caught2: Result<()> = async {
                                delay_none(cx).await?;
                                nn(&lepr)?.walk(cx, 177, (661 + data_conversions::random(cx, 0, 10)?) - 5)?;
                                Ok(())
                            }
                            .await;
                            if let Err(e) = caught2 {
                                if e.is(Throwable::Exception) {
                                    cx.statics::<LostCityStatics>()?.logger.get().catching(cx, e.clone())?;
                                } else {
                                    return Err(e);
                                }
                            }
                        }
                    } else {
                        player.message(cx, Some("There is nothing in this tree"))?;
                    }
                }
                245 => {
                    if at_quest_stages_player_quest_interface_i32s(cx, player, self.rc(), &[4, 3, 2, -1])? {
                        if get_current_level(cx, Some(player), skill::woodcutting(cx)?.id(cx)?)? < 36 {
                            mes(cx, &["You are not a high enough woodcutting level to chop down this tree"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You need a woodcutting level of 36"])?;
                            delay(cx, 3).await?;
                            return Ok(());
                        }
                        if LostCity::get_woodcut_axe(cx, player)? == (-1) {
                            player.message(cx, Some("You need an axe to chop down this tree"))?;
                            return Ok(());
                        }
                        if at_quest_stages_player_quest_interface_i32s(cx, player, self.rc(), &[4, -1])? {
                            mes(cx, &["You cut a branch from the Dramen tree"])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::DRAMEN_BRANCH.id(), 1)?;
                            return Ok(());
                        }
                        let spawned_tree_spirit: Option<Npc> =
                            ifnearvisnpc(cx, Some(player), NpcId::TREE_SPIRIT.id(), 15)?;
                        if at_quest_stages_player_quest_interface_i32s(cx, player, self.rc(), &[2])? {
                            set_quest_stage(cx, player, self.rc(), 3)?;
                        }
                        if spawned_tree_spirit.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                spawned_tree_spirit,
                                &[
                                    "Stop",
                                    "I am the spirit of the Dramen Tree",
                                    "You must come through me before touching that tree",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                        // spawns independent on player position
                        let tree_spirit: Option<Npc> =
                            addnpc_world_i32_i32_i32(cx, player.get_world(cx)?, NpcId::TREE_SPIRIT.id(), 412, 3403)?;
                        if tree_spirit.is_none() {
                            return Ok(());
                        }
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            tree_spirit,
                            &[
                                "Stop",
                                "I am the spirit of the Dramen Tree",
                                "You must come through me before touching that tree",
                            ],
                        )
                        .await?;
                    } else {
                        mes(
                            cx,
                            &["the tree seems to have a ominous aura to it", "you do not feel like chopping it down"],
                        )?;
                        delay(cx, 3).await?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for LostCity {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::ADVENTURER_ARCHER.id(),
                NpcId::ADVENTURER_CLERIC.id(),
                NpcId::ADVENTURER_WARRIOR.id(),
                NpcId::ADVENTURER_WIZARD.id(),
                NpcId::LEPRECHAUN.id(),
                NpcId::MONK_OF_ENTRANA_ENTRANA.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_world(cx)?.get_server(cx)?.get_config(cx)?.member_world(cx)? {
                self.free_player_dialogue(cx, player, n).await?;
                return Ok(());
            }
            if n.get_id(cx)? == NpcId::LEPRECHAUN.id() {
                if at_quest_stage(cx, player, self.rc(), 0)? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ay you big elephant",
                            "You have caught me",
                            "What would you be wanting with old Shamus then?",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["I'm not sure"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Well you'll have to catch me again when you are"]).await?;
                    player.message(cx, Some("The leprechaun magically disapeers"))?;
                    n.remove(cx)?;
                } else if at_quest_stage(cx, player, self.rc(), 1)? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ay you big elephant",
                            "You have caught me",
                            "What would you be wanting with old Shamus then?",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["I want to find Zanaris"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Zanaris?", "You need to go in the funny little shed", "in the middle of the swamp"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Oh I thought Zanaris was a city"]).await?;
                    npcsay(cx, Some(player), Some(n), &["It is"]).await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["How does it fit in a shed then?", "I've been in that shed, I didn't see a city"],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        say(cx, Some(player), Some(n), &["How does it fit in a shed then?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Silly person", "The city isn't in the shed", "The shed is a portal to Zanaris"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["So I just walk into the shed and end up in Zanaris?"])
                            .await?;
                    } else if menu == 1 {
                        say(cx, Some(player), Some(n), &["I've been in that shed", "I didn't see a city"]).await?;
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Oh didn't I say?",
                            "You need to be carrying a Dramenwood staff",
                            "Otherwise you do just end up in a shed",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["So where would I get a staff?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Dramenwood staffs are crafted from branches",
                            "These staffs are cut from the Dramen tree",
                            "located somewhere in a cave on the island of Entrana",
                            "I believe the monks of Entrana have recetnly",
                            "Started running a ship from port sarim to Entrana",
                        ],
                    )
                    .await?;
                    set_quest_stage(cx, player, self.rc(), 2)?;
                    player.message(cx, Some("The leprechaun magically disapeers"))?;
                    n.remove(cx)?;
                } else if at_quest_stages_player_quest_interface_i32s(cx, player, self.rc(), &[4, 3, 2, -1])? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Ay you big elephant",
                            "You have caught me",
                            "What would you be wanting with old Shamus then?",
                        ],
                    )
                    .await?;
                    let menu: i32 =
                        multi(cx, player, Some(n), &["I'm not sure", "How do I get to Zanaris again?"]).await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I dunno, what stupid people",
                                "Who go to all the trouble to catch leprechaun's",
                                "When they don't even know what they want",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The leprechaun magically disapeers"))?;
                        n.remove(cx)?;
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You need to enter the shed in the middle of the swamp",
                                "While holding a dramenwood staff",
                                "Made from a branch",
                                "Cut from the dramen tree on the island of Entrana",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The leprechaun magically disapeers"))?;
                        n.remove(cx)?;
                    }
                }
            } else if data_conversions::in_array(
                cx,
                Some(arr![
                    NpcId::ADVENTURER_ARCHER.id(),
                    NpcId::ADVENTURER_CLERIC.id(),
                    NpcId::ADVENTURER_WARRIOR.id(),
                    NpcId::ADVENTURER_WIZARD.id(),
                ]),
                n.get_id(cx)?,
            )? {
                if at_quest_stage(cx, player, self.rc(), 0)? {
                    npcsay(cx, Some(player), Some(n), &["hello traveller"]).await?;
                    let option: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["What are you camped out here for?", "Do you know any good adventures I can go on?"],
                    )
                    .await?;
                    //do not send over
                    if option == 0 {
                        say(cx, Some(player), Some(n), &["What are you camped here for?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["We're looking for Zanaris"]).await?;
                        let sub_option: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Who's Zanaris?", "what's Zanaris?", "What makes you think it's out here"],
                        )
                        .await?;
                        //do not send over
                        if (sub_option == 0) || (sub_option == 2) {
                            if sub_option == 0 {
                                say(cx, Some(player), Some(n), &["Who's Zanaris?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["hehe Zanaris isn't a person", "It's a magical hidden city"],
                                )
                                .await?;
                            } else {
                                say(cx, Some(player), Some(n), &["what makes you think it's out here?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Don't you know the legends?", "Of the magical city, hidden in the swamp"],
                                )
                                .await?;
                            }
                            self.zanaris_menu(cx, player, n).await?;
                        } else if sub_option == 1 {
                            say(cx, Some(player), Some(n), &["what's Zanaris?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I don't think we want other people competing with us to find it"],
                            )
                            .await?;
                            let next_option: i32 =
                                multi(cx, player, Some(n), &["Please tell me", "Oh well never mind"]).await?;
                            if next_option == 0 {
                                npcsay(cx, Some(player), Some(n), &["No"]).await?;
                            }
                        }
                    } else if option == 1 {
                        say(cx, Some(player), Some(n), &["Do you know any good adventures I can go on"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well we're on an adventure now",
                                "Mind you this is our adventure",
                                "We don't want to share it - find your own",
                            ],
                        )
                        .await?;
                        let insist: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Please tell me", "I don't think you've found a good adventure at all"],
                        )
                        .await?;
                        if insist == 0 {
                            npcsay(cx, Some(player), Some(n), &["No"]).await?;
                        } else if insist == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "We're on one of the greatest adventures I'll have you know",
                                    "Searching for Zanaris isn't a walk in the park",
                                ],
                            )
                            .await?;
                            let sub_option: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Who's Zanaris?", "what's Zanaris?", "What makes you think it's out here"],
                            )
                            .await?;
                            //do not send over
                            if (sub_option == 0) || (sub_option == 2) {
                                if sub_option == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["hehe Zanaris isn't a person", "It's a magical hidden city"],
                                    )
                                    .await?;
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Don't you know the legends?", "Of the magical city, hidden in the swamp"],
                                    )
                                    .await?;
                                }
                                self.zanaris_menu(cx, player, n).await?;
                            } else if sub_option == 1 {
                                say(cx, Some(player), Some(n), &["what's Zanaris?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["I don't think we want other people competing with us to find it"],
                                )
                                .await?;
                                let next_option: i32 =
                                    multi(cx, player, Some(n), &["Please tell me", "Oh well never mind"]).await?;
                                if next_option == 0 {
                                    npcsay(cx, Some(player), Some(n), &["No"]).await?;
                                }
                            }
                        }
                    }
                } else if at_quest_stage(cx, player, self.rc(), 1)? {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "So let me get this straight",
                            "I need to search the trees near here for a leprechaun?",
                            "And he will tell me where Zanaris is?",
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["That is what the legends and rumours are,yes"]).await?;
                } else if at_quest_stages_player_quest_interface_i32s(cx, player, self.rc(), &[4, 3, 2, -1])? {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["thankyou for your information", "It has helped me a lot in my quest to find Zanaris"],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["So what have you found out?", "Where is Zanaris?"]).await?;
                    say(cx, Some(player), Some(n), &["I think I will keep that to myself"]).await?;
                }
            } else if n.get_id(cx)? == NpcId::MONK_OF_ENTRANA_ENTRANA.id() {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Be careful going in there",
                        "You are unarmed, and there is much evilness lurking down there",
                        "The evilness seems to block off our contact with our gods",
                        "Our prayers seem to have less effect down there",
                        "Oh also you won't be able to come back this way",
                        "This ladder only goes one way",
                        "The only way out is a portal which leads deep into the wilderness",
                    ],
                )
                .await?;
                let option: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["I don't think I'm strong enough to enter then", "Well that is a risk I will have to take"],
                )
                .await?;
                if option == 1 {
                    player.message(cx, Some("You climb down the ladder"))?;
                    delay(cx, 2).await?;
                    rune_script::changeleveldown(cx)?;
                    if get_current_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)? <= 3 {
                        set_current_level(cx, player, skill::prayer(cx)?.id(cx)?, 1)?;
                    } else if get_current_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)? <= 39 {
                        set_current_level(cx, player, skill::prayer(cx)?.id(cx)?, 2)?;
                    } else {
                        set_current_level(cx, player, skill::prayer(cx)?.id(cx)?, 3)?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for LostCity {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::DRAMEN_BRANCH.id())?);
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DRAMEN_BRANCH.id(), Some(false))? {
                if get_current_level(cx, Some(player), skill::crafting(cx)?.id(cx)?)? < 31 {
                    mes(cx, &["You are not a high enough crafting level to craft this staff"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You need a crafting level of 31"])?;
                    delay(cx, 3).await?;
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DRAMEN_BRANCH.id())?))?;
                mes(cx, &["you carve the branch into a staff"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::DRAMEN_STAFF.id(), 1)?;
            }
            Ok(())
        })
    }
}
