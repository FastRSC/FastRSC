// Translated from fastrsc/content/plugins/authentic/quests/free/VampireSlayer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::close_cupboard;
use fastrsc_content_api::api::plugins::functions::close_generic_object;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_cupboard;
use fastrsc_content_api::api::plugins::functions::open_generic_object;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct VampireSlayer {
    me: Weak<VampireSlayer>,
}
impl VampireSlayer {
    pub const COUNT_DRAYNOR_COFFIN_OPEN: i32 = 136;
    pub const COUNT_DRAYNOR_COFFIN_CLOSED: i32 = 135;
    pub const GARLIC_CUPBOARD_OPEN: i32 = 141;
    pub const GARLIC_CUPBOARD_CLOSED: i32 = 140;
    pub fn new(cx: &Cx) -> Result<Rc<VampireSlayer>> {
        Ok(Rc::new_cyclic(|me| VampireSlayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<VampireSlayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn morgan_dialogue(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 => {
                npcsay(cx, Some(player), Some(npc), &["Please please help us, bold hero"]).await?;
                say(cx, Some(player), Some(npc), &["What's the problem?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Our little village has been dreadfully ravaged by an evil vampire",
                        "There's hardly any of us left",
                        "We need someone to get rid of him once and for good",
                    ],
                )
                .await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(npc),
                    &["No. vampires are scary", "Ok I'm up for an adventure", "I tried fighting him. He wouldn't die"],
                )
                .await?;
                if choice == 0 {
                    npcsay(cx, Some(player), Some(npc), &["I don't blame you"]).await?;
                } else if choice == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I think first you should seek help",
                            "I have a friend who is a retired vampire hunter",
                            "Called Dr Harlow",
                            "He may be able to give you some tips",
                            "He can normally be found in the Jolly boar inn these days",
                            "He's a bit of an old soak",
                            "Mention his old friend Morgan",
                            "I'm sure he wouldn't want me to be killed by a vampire",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["I'll look him up then"]).await?;
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                } else if choice == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Maybe you're not going about it right",
                            "I think first you should seek help",
                            "I have a friend who is a retired vampire hunter",
                            "Called Dr Harlow",
                            "He may be able to give you some tips",
                            "He can normally be found in the Jolly boar inn these days",
                            "He's a bit of an old soak",
                            "Mention his old friend Morgan",
                            "I'm sure he wouldn't want me to be killed by a vampire",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["I'll look him up then"]).await?;
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                }
            }
            1 | 2 => {
                npcsay(cx, Some(player), Some(npc), &["How are you doing with your quest?"]).await?;
                say(cx, Some(player), Some(npc), &["I'm working on it still"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Please hurry", "Every day we live in fear of lives", "That we will be the vampires next victim"],
                )
                .await?;
            }
            -1 => {
                npcsay(cx, Some(player), Some(npc), &["How are you doing with your quest?"]).await?;
                say(cx, Some(player), Some(npc), &["I have slain the foul creature"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Thank you, thank you", "You will always be a hero in our village"],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn harlow_dialogue(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            -1 | 0 | 1 | 2 => {
                let mut options: Arr<Option<String>>;
                npcsay(cx, Some(player), Some(npc), &["Buy me a drrink pleassh"]).await?;
                if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STAKE.id(), None)?)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::VAMPIRE_SLAYER)?
                        != (-1))
                {
                    options = arr![
                        Some("No you've had enough".to_string()),
                        Some("Ok mate".to_string()),
                        Some("Morgan needs your help".to_string()),
                    ];
                } else {
                    options = arr![Some("No you've had enough".to_string()), Some("Ok mate".to_string()),];
                }
                let choice: i32 = multi(cx, player, Some(npc), &options.to_vec()).await?;
                if choice == 0 {
                } else if choice == 1 {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BEER.id())? {
                        player.message(cx, Some("You give a beer to Dr Harlow"))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BEER.id())?))?;
                        npcsay(cx, Some(player), Some(npc), &["Cheersh matey"]).await?;
                    } else {
                        say(cx, Some(player), Some(npc), &["I'll just go and buy one"]).await?;
                    }
                } else if choice == 2 {
                    npcsay(cx, Some(player), Some(npc), &["Morgan you shhay?"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "His village is being terrorised by a vampire",
                            "He wanted me to ask you how i should go about stopping it",
                        ],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(npc), &["Buy me a beer then i'll teash you what you need to know"])
                        .await?;
                    let choice2: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Ok mate", "But this is your friend Morgan we're talking about"],
                    )
                    .await?;
                    if choice2 == 0 {
                        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BEER.id())? {
                            player.message(cx, Some("You give a beer to Dr Harlow"))?;
                            npcsay(cx, Some(player), Some(npc), &["Cheersh matey"]).await?;
                            // The beer may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BEER.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            say(cx, Some(player), Some(npc), &["So tell me how to kill vampires then"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Yesh yesh vampires I was very good at killing em once"],
                            )
                            .await?;
                            player.message(cx, Some("Dr Harlow appears to sober up slightly"))?;
                            // 3 ticks to his next line, a deliberate deviation (design §2, U216).
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Well you're gonna to kill it with a stake",
                                    "Otherwishe he'll just regenerate",
                                    "Yes your killing blow must be done with a stake",
                                    "I jusht happen to have one on me",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("Dr Harlow hands you a stake"))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::STAKE.id())?))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "You'll need a hammer to hand to drive it in properly as well",
                                    "One last thing",
                                    "It's wise to carry garlic with you",
                                    "Vampires are weakened somewhat if they can smell garlic",
                                    "Dunno where you'd find that though",
                                    "Remember even then a vampire is a dangeroush foe",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(npc), &["Thank you very much"]).await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                        } else {
                            say(cx, Some(player), Some(npc), &["I'll just go and buy one"]).await?;
                        }
                    } else if choice2 == 1 {
                        npcsay(cx, Some(player), Some(npc), &["Buy ush a drink anyway"]).await?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub fn spawn_vampire(&self, cx: &Cx, player: Player) -> Result<()> {
        let spawned_vampire: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::COUNT_DRAYNOR.id(), 15)?;
        if spawned_vampire.is_some() {
            //nothing to do
            return Ok(());
        }
        let vampire: Option<Npc> =
            addnpc_world_i32_i32_i32(cx, player.get_world(cx)?, NpcId::COUNT_DRAYNOR.id(), 205, 3382)?;
        if vampire.is_none() {
            return Ok(());
        }
        player.message(cx, Some("A vampire jumps out of the coffin"))?;
        Ok(())
    }
}
impl QuestInterface for VampireSlayer {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::VAMPIRE_SLAYER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Vampire slayer".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.vampire_slayer.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the vampire slayer quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.vampire_slayer.get().reward(cx)?;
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
impl AttackNpcTrigger for VampireSlayer {
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affected_mob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if affected_mob.get_id(cx)? == NpcId::COUNT_DRAYNOR.id() {
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::GARLIC.id())? {
                    player.message(cx, Some("The vampire appears to weaken"))?;
                    //if a better approx is found, replace
                    let affected_stats: Arr<i32> =
                        arr![skill::attack(cx)?.id(cx)?, skill::strength(cx)?.id(cx)?, skill::defense(cx)?.id(cx)?,];
                    let mut factor: f64 = 0.1;
                    for stat in affected_stats.to_vec() {
                        let max_stat: i32 = affected_mob.get_skills(cx)?.get_max_stat(cx, stat)?;
                        // We don't want to keep draining the vampire if he's already been drained.
                        if affected_mob.get_skills(cx)?.get_level(cx, stat)? == max_stat {
                            if stat == skill::defense(cx)?.id(cx)? {
                                factor = 0.4;
                            }
                            let new_stat: i32 = max_stat - (((max_stat as f64) * factor) as i32);
                            affected_mob.get_skills(cx)?.set_level(cx, stat, new_stat)?;
                        }
                    }
                    if affected_mob.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? >= 34 {
                        affected_mob.damage(cx, 10)?;
                    }
                }
                player.start_combat(cx, Some(affected_mob.into()))?;
            }
            Ok(())
        })
    }
    fn block_attack_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::COUNT_DRAYNOR.id());
    }
}
impl KillNpcTrigger for VampireSlayer {
    fn block_kill_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::COUNT_DRAYNOR.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::COUNT_DRAYNOR.id() {
                if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::STAKE.id())?
                    && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::HAMMER.id())?
                {
                    let mut item: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                        cx,
                        player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                            cx,
                            ItemId::STAKE.id(),
                            Some(false),
                        )?,
                    )?;
                    if item.is_none() {
                        item = player.get_carried_items(cx)?.get_equipment(cx)?.get(
                            cx,
                            player
                                .get_carried_items(cx)?
                                .get_equipment(cx)?
                                .search_equipment_for_item(cx, ItemId::STAKE.id())?,
                        )?;
                    }
                    if item.is_none() {
                        npc.set_killed(cx, false)?;
                        return Ok(());
                    }
                    let _ = player.get_carried_items(cx)?.remove(cx, item)?;
                    player.message(cx, Some("You hammer the stake in to the vampires chest!"))?;
                    player.get_world(cx)?.register_item(
                        cx,
                        GroundItem::new(
                            cx,
                            player.get_world(cx)?,
                            ItemId::BONES.id(),
                            npc.get_x(cx)?,
                            npc.get_y(cx)?,
                            1,
                            Some(player),
                        )?,
                    )?;
                    npc.remove(cx)?;
                    // Completed Vampire Slayer Quest.
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 2 {
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::VAMPIRE_SLAYER)
                            .await?;
                    }
                } else {
                    npc.get_skills(cx)?.set_level(cx, skill::hits(cx)?.id(cx)?, 20)?;
                    player.message(cx, Some("The vampire seems to regenerate"))?;
                    npc.set_killed(cx, false)?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for VampireSlayer {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if ((obj.get_id(cx)? == VampireSlayer::COUNT_DRAYNOR_COFFIN_OPEN)
                || (obj.get_id(cx)? == VampireSlayer::COUNT_DRAYNOR_COFFIN_CLOSED))
                && (obj.get_y(cx)? == 3380)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_generic_object(
                        cx,
                        obj,
                        player,
                        VampireSlayer::COUNT_DRAYNOR_COFFIN_OPEN,
                        &["You open the coffin"],
                    )?;
                    // if quest is not complete spawns also vampire if none present
                    if player.get_quest_stage_quest_interface(cx, self.rc())? >= 0 {
                        self.spawn_vampire(cx, player)?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_generic_object(
                        cx,
                        obj,
                        player,
                        VampireSlayer::COUNT_DRAYNOR_COFFIN_CLOSED,
                        &["You close the coffin"],
                    )?;
                } else {
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                        player.message(cx, Some("There's a pillow in here"))?;
                        return Ok(());
                    } else {
                        self.spawn_vampire(cx, player)?;
                    }
                }
            } else if ((obj.get_id(cx)? == VampireSlayer::GARLIC_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == VampireSlayer::GARLIC_CUPBOARD_CLOSED))
                && (obj.get_y(cx)? == 1562)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    open_cupboard(cx, obj, player, VampireSlayer::GARLIC_CUPBOARD_OPEN)?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "close") {
                    close_cupboard(cx, obj, player, VampireSlayer::GARLIC_CUPBOARD_CLOSED)?;
                } else {
                    player.message(cx, Some("You search the cupboard"))?;
                    if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::GARLIC.id())? {
                        player.message(cx, Some("You find a clove of garlic that you take"))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::GARLIC.id())?))?;
                    } else {
                        player.message(cx, Some("The cupboard is empty"))?;
                    }
                }
                return Ok(());
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((obj.get_id(cx)? == VampireSlayer::COUNT_DRAYNOR_COFFIN_OPEN)
            || (obj.get_id(cx)? == VampireSlayer::COUNT_DRAYNOR_COFFIN_CLOSED))
            && (obj.get_y(cx)? == 3380))
            || (((obj.get_id(cx)? == VampireSlayer::GARLIC_CUPBOARD_OPEN)
                || (obj.get_id(cx)? == VampireSlayer::GARLIC_CUPBOARD_CLOSED))
                && (obj.get_y(cx)? == 1562)));
    }
}
impl TalkNpcTrigger for VampireSlayer {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::MORGAN.id() {
                self.morgan_dialogue(cx, player, npc).await?;
            } else if npc.get_id(cx)? == NpcId::DR_HARLOW.id() {
                self.harlow_dialogue(cx, player, npc).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::MORGAN.id()) || (npc.get_id(cx)? == NpcId::DR_HARLOW.id()));
    }
}
