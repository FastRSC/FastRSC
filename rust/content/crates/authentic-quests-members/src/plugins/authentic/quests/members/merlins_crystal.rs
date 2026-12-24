// Translated from fastrsc/content/plugins/authentic/quests/members/MerlinsCrystal.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::rsc::duplication_strategy::DuplicationStrategy;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::changenpc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mez;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::drop_obj_trigger::DropObjTrigger;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

/// The static fields of `MerlinsCrystal` that are no constants, one set per world.
pub struct MerlinsCrystalStatics {
    pub logger: Field<Logger>,
}
impl Statics for MerlinsCrystalStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"MerlinsCrystal".to_string())?;
        Ok(MerlinsCrystalStatics { logger: Field::new(st_logger) })
    }
}
pub struct MerlinsCrystal {
    me: Weak<MerlinsCrystal>,
}
impl MerlinsCrystal {
    pub fn new(cx: &Cx) -> Result<Rc<MerlinsCrystal>> {
        Ok(Rc::new_cyclic(|me| MerlinsCrystal { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MerlinsCrystal> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn delayed_remove_lady(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        let caught1: Result<()> = (|| -> Result<()> {
            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    SingleEvent::new_world_player_i32_str_duplication_strategy_with(
                        cx,
                        player.get_world(cx)?,
                        None,
                        nn(&config(cx)?)?.game_tick(cx)? * 116,
                        "Lady Lakes Bread Delayed Remove",
                        DuplicationStrategy::ALLOW_MULTIPLE,
                        Rc::new(MerlinsCrystalAnon1 { outer: self.rc(), n: n.clone() }),
                    )?
                    .into(),
                ),
            )?;
            Ok(())
        })();
        if let Err(e) = caught1 {
            if e.is(Throwable::Exception) {
                cx.statics::<MerlinsCrystalStatics>()?.logger.get().catching(cx, e.clone())?;
            } else {
                return Err(e);
            }
        }
        Ok(())
    }
}
impl QuestInterface for MerlinsCrystal {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Merlin's crystal (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.merlins_crystal.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.get_cache(cx)?.remove(cx, Some("magic_words"))?;
            mez(cx, &["WellDoneYouHaveCompletedMerlinsCrystal"])?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.merlins_crystal.get().reward(cx)?;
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
impl DropObjTrigger for MerlinsCrystal {
    fn block_drop_obj(
        &self,
        cx: &Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> Result<bool> {
        return Ok(((((player.get_x(cx)? == 448) && (player.get_y(cx)? == 435))
            && (item.get_catalog_id(cx)? == ItemId::BAT_BONES.id()))
            && player.get_cache(cx)?.has_key(cx, Some("magic_words"))?)
            && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_BLACK_CANDLE.id(), Some(false))?);
    }
    fn on_drop_obj<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        from_inventory: bool,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let n: Option<Npc> = addnpc(
                cx,
                player.get_world(cx)?,
                NpcId::THRANTAX.id(),
                448,
                435,
                TimeUnit::SECONDS.to_millis(cx, 63)? as i32,
            )?;
            nn(&n)?.display_npc_teleport_bubble(cx, nn(&n)?.get_x(cx)?, nn(&n)?.get_y(cx)?)?;
            player.message(cx, Some("Suddenly a demon appears"))?;
            say(cx, Some(player), None, &["Now what were those magic words?"]).await?;
            let opt: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                n,
                false,
                &["Snarthtrick Candanto Termon", "Snarthon Candtrick Termanto", "Snarthanto Candon Termtrick"],
            )
            .await?;
            //do not send over
            if opt == 1 {
                say(cx, Some(player), n, &["Snarthon Candtrick Termanto"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &[
                        "rarrrrgh",
                        "You have me in your control",
                        "What do you wish of me?",
                        "So that I may return to the nether regions",
                    ],
                )
                .await?;
                say(cx, Some(player), n, &["I wish to free Merlin from his giant crystal"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    n,
                    &["rarrrrgh", "It is done, you can now shatter Merlins crystal with Excalibur"],
                )
                .await?;
                nn(&n)?.remove(cx)?;
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 4)?;
                return Ok(());
            }
            if opt == 0 {
                say(cx, Some(player), n, &["Snarthtrick Candato Termon"]).await?;
            } else if opt == 2 {
                say(cx, Some(player), n, &["Snarthanto Candon Termtrick"]).await?;
            }
            nn(&n)?.get_update_flags(cx)?.set_chat_message(
                cx,
                Some(ChatMessage::new(cx, n.map(Into::into), "rarrrrgh", Some(player.into()))?),
            )?;
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_BLACK_CANDLE.id(), Some(false))? {
                let _ =
                    player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LIT_BLACK_CANDLE.id())?))?;
            }
            nn(&n)?.start_combat(cx, Some(player.into()))?;
            Ok(())
        })
    }
}
impl KillNpcTrigger for MerlinsCrystal {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SIR_MORDRED.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_quest_stage_quest_interface(cx, self.rc())? > 0 {
                if npc.get_combat_event(cx)?.is_some() {
                    nn(&npc.get_combat_event(cx)?)?.reset_combat(cx)?;
                }
                // from replay should do full heal
                npc.get_skills(cx)?.set_level(cx, skill::hits(cx)?.id(cx)?, nn(&npc.get_def(cx)?)?.hits(cx)?)?;
                let mut le_faye: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MORGAN_LE_FAYE.id(), 8)?;
                if le_faye.is_none() {
                    le_faye = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::MORGAN_LE_FAYE.id(),
                        461,
                        2407,
                        TimeUnit::SECONDS.to_millis(cx, 63)? as i32,
                    )?;
                }
                delay_none(cx).await?;
                npcsay(cx, Some(player), le_faye, &["Please spare my son"]).await?;
                let option: i32 = multi(
                    cx,
                    player,
                    le_faye,
                    &["Tell me how to untrap Merlin and I might", "No he deserves to die", "OK then"],
                )
                .await?;
                if option == 0 {
                    if player.get_quest_stage_quest_interface(cx, self.rc())? == 2 {
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
                    }
                    npcsay(cx, Some(player), le_faye, &["You have guessed correctly that I'm responsible for that"])
                        .await?;
                    npcsay(cx, Some(player), le_faye, &["I suppose I can live with that fool Merlin being loose"])
                        .await?;
                    npcsay(cx, Some(player), le_faye, &["for the sake of my son"]).await?;
                    npcsay(cx, Some(player), le_faye, &["Setting him free won't be easy though"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        le_faye,
                        &["You will need to find a pentagram as close to the crystal as you can find"],
                    )
                    .await?;
                    npcsay(cx, Some(player), le_faye, &["You will need to drop some bats bones in the pentagram"])
                        .await?;
                    npcsay(cx, Some(player), le_faye, &["while holding a black candle"]).await?;
                    npcsay(cx, Some(player), le_faye, &["This will summon the demon Thrantax"]).await?;
                    npcsay(cx, Some(player), le_faye, &["You will need to bind him with magic words"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        le_faye,
                        &["Then you will need the sword Excalibur with which the spell was bound"],
                    )
                    .await?;
                    npcsay(cx, Some(player), le_faye, &["Shatter the crystal with Excalibur"]).await?;
                    let sub_opt: i32 = multi(
                        cx,
                        player,
                        le_faye,
                        &["So where can I find Excalibur?", "OK I will do all that", "What are the magic words?"],
                    )
                    .await?;
                    if sub_opt == 0 {
                        npcsay(cx, Some(player), le_faye, &["The lady of the lake has it"]).await?;
                        npcsay(cx, Some(player), le_faye, &["I don't know if she will give it you though"]).await?;
                        npcsay(cx, Some(player), le_faye, &["She can be rather temperamental"]).await?;
                        let sub_opt2: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            le_faye,
                            false,
                            &["OK I will go do all that", "What are the magic words?"],
                        )
                        .await?;
                        //do not send over
                        if sub_opt2 == 0 {
                            say(cx, Some(player), le_faye, &["OK I will do all that"]).await?;
                            player.message(cx, Some("Morgan Le Faye vanishes"))?;
                        } else if sub_opt2 == 1 {
                            say(cx, Some(player), le_faye, &["What are the magic words?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                le_faye,
                                &["You will find the magic words at the base of one of the chaos altars"],
                            )
                            .await?;
                            npcsay(cx, Some(player), le_faye, &["Which chaos altar I cannot remember"]).await?;
                        }
                    } else if sub_opt == 1 {
                        player.message(cx, Some("Morgan Le Faye vanishes"))?;
                    } else if sub_opt == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            le_faye,
                            &["You will find the magic words at the base of one of the chaos altars"],
                        )
                        .await?;
                        npcsay(cx, Some(player), le_faye, &["Which chaos altar I cannot remember"]).await?;
                    }
                    npc.set_killed(cx, false)?;
                } else if option == 1 {
                    player.message(cx, Some("You kill Mordred"))?;
                    npc.remove(cx)?;
                    return Ok(());
                } else if option == 2 {
                    player.message(cx, Some("Morgan Le Faye vanishes"))?;
                    npc.set_killed(cx, false)?;
                } else if option == (-1) {
                    npc.set_killed(cx, false)?;
                }
                npc.set_killed(cx, false)?;
            } else {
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
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for MerlinsCrystal {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((obj.get_x(cx)? == 277) && (obj.get_y(cx)? == 632));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_x(cx)? == 277) && (obj.get_y(cx)? == 632) {
                if ((player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? < 3))
                    || (!player.get_cache(cx)?.has_key(cx, Some("lady_test"))?)
                {
                    do_door(cx, obj, player)?;
                    return Ok(());
                } else {
                    let mut beggar: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::BEGGAR.id(), 5)?;
                    if beggar.is_none() {
                        beggar = addnpc(
                            cx,
                            player.get_world(cx)?,
                            NpcId::BEGGAR.id(),
                            276,
                            631,
                            TimeUnit::SECONDS.to_millis(cx, 74)? as i32,
                        )?;
                    }
                    delay_none(cx).await?;
                    if beggar.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            beggar,
                            &[
                                "Please sir, me and my family are starving",
                                "Could you possibly give me a loaf of bread?",
                            ],
                        )
                        .await?;
                        let opt: i32 =
                            multi(cx, player, beggar, &["Yes certainly", "No I don't have any bread with me"]).await?;
                        if opt == 0 {
                            if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BREAD.id())? {
                                say(cx, Some(player), beggar, &["Except that I don't have any bread at the moment"])
                                    .await?;
                                npcsay(cx, Some(player), beggar, &["Well if you get some you know where to come"])
                                    .await?;
                                do_door(cx, obj, player)?;
                                nn(&beggar)?.remove(cx)?;
                            } else {
                                mes(cx, &["You give the bread to the beggar"])?;
                                delay(cx, 3).await?;
                                // The bread may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BREAD.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                npcsay(cx, Some(player), beggar, &["Thankyou very much"]).await?;
                                if player.get_cache(cx)?.has_key(cx, Some("lady_test"))? {
                                    player.message(cx, Some("The beggar has turned into the lady of the lake!"))?;
                                    let lady: Option<Npc> = changenpc(cx, beggar, NpcId::LADY_GROUND.id(), true)?;
                                    self.delayed_remove_lady(cx, player, lady)?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        lady,
                                        &["Well done you have passed my test", "Here is Excalibur, guard it well"],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::EXCALIBUR.id(), 1)?;
                                    player.get_cache(cx)?.remove(cx, Some("lady_test"))?;
                                } else {
                                    do_door(cx, obj, player)?;
                                    nn(&beggar)?.remove(cx)?;
                                }
                            }
                        } else if opt == 1 {
                            npcsay(cx, Some(player), beggar, &["Well if you get some you know where to come"]).await?;
                            do_door(cx, obj, player)?;
                            nn(&beggar)?.remove(cx)?;
                        }
                    } else {
                        do_door(cx, obj, player)?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for MerlinsCrystal {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((((obj.get_id(cx)? == 292) || (obj.get_id(cx)? == 293)) || (obj.get_id(cx)? == 291))
            || (((obj.get_id(cx)? == 296) && (obj.get_y(cx)? == 366))
                && fastrsc_java::string::equals_ignore_case(&command, "search")))
            || (obj.get_id(cx)? == 295));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 292) || (obj.get_id(cx)? == 293) {
                let arhein: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::ARHEIN.id(), 10)?;
                if (player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? < 2)
                {
                    mez(cx, &["MerlinsCrystalIHaveNoReasonToDoThat"])?;
                } else if arhein.is_some() {
                    npcsay(
                        cx,
                        Some(player),
                        arhein,
                        &[Some(player.get_text(cx, "MerlinsCrystalArheinOiGetAwayFromThere")?)],
                    )
                    .await?;
                } else {
                    player.teleport_i32_i32_bool(cx, 456, 3352, false)?;
                    mez(cx, &["MerlinsCrystalYouHideAwayInTheShip"])?;
                    delay(cx, 2).await?;
                    mez(cx, &["MerlinsCrystalTheShipStartsToMove"])?;
                    delay(cx, 5).await?;
                    mez(cx, &["MerlinsCrystalYouAreOutAtSea"])?;
                    delay(cx, 5).await?;
                    mez(cx, &["MerlinsCrystalTheShipComesToAStop"])?;
                    player.teleport_i32_i32_bool(cx, 456, 520, false)?;
                    mez(cx, &["MerlinsCrystalYouSneakOutOfTheShip"])?;
                    delay(cx, 3).await?;
                }
            } else if obj.get_id(cx)? == 291 {
                mez(cx, &["MerlinsCrystalThereAreBucketsInCrate"])?;
                delay(cx, 2).await?;
                mez(cx, &["MerlinsCrystalWouldYouLikeABucket"])?;
                let opt: i32 = multi_player_strs(
                    cx,
                    player,
                    &[Some(player.get_text(cx, "CapitalYes0")?), Some(player.get_text(cx, "CapitalNo0")?)],
                )
                .await?;
                if opt == 0 {
                    mez(cx, &["MerlinsCrystalYouTakeABucket"])?;
                    give(cx, Some(player), ItemId::BUCKET.id(), 1)?;
                }
            } else if obj.get_id(cx)? == 296 {
                mez(cx, &["MerlinsCrystalYouFindASmallInscription"])?;
                delay(cx, 3).await?;
                mez(cx, &["MerlinsCrystalSnarthonCandtrickTermanto"])?;
                delay(cx, 3).await?;
                if !player.get_cache(cx)?.has_key(cx, Some("magic_words"))? {
                    player.get_cache(cx)?.store(cx, Some("magic_words"), true)?;
                }
            } else if obj.get_id(cx)? == 295 {
                player.teleport(cx, player.get_x(cx)?, player.get_y(cx)? + 944)?;
                mez(cx, &["YouClimbUpTheLadder"])?;
                if ((player.get_quest_stage_quest_interface(cx, self.rc())? >= 0)
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? < 3))
                    || (!player.get_cache(cx)?.has_key(cx, Some("lady_test"))?)
                {
                    return Ok(());
                }
                delay_none(cx).await?;
                let mut lady: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::LADY_UPSTAIRS.id(), 5)?;
                if lady.is_none() {
                    lady = addnpc(
                        cx,
                        player.get_world(cx)?,
                        NpcId::LADY_UPSTAIRS.id(),
                        279,
                        1576,
                        TimeUnit::SECONDS.to_millis(cx, 74)? as i32,
                    )?;
                }
                delay_none(cx).await?;
                if lady.is_some() {
                    say(cx, Some(player), lady, &["Hello I am here, can I have Excalibur yet?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        lady,
                        &["I don't think you are worthy enough", "Come back when you are a better person"],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for MerlinsCrystal {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((((n.get_id(cx)? == NpcId::KING_ARTHUR.id())
            && (!nn(&player.get_location(cx)?)?.in_varrock(cx)?))
            || (n.get_id(cx)? == NpcId::SIR_GAWAIN.id()))
            || (n.get_id(cx)? == NpcId::SIR_LANCELOT.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::KING_ARTHUR.id()) && (!nn(&player.get_location(cx)?)?.in_varrock(cx)?) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)? {
                    1 | 2 | 3 | 5 => {
                        npcsay(cx, Some(player), Some(n), &["How goes thy quest?"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::HOLY_GRAIL.id(), Some(false))? {
                            say(cx, Some(player), Some(n), &["I have retrieved the grail"]).await?;
                            npcsay(cx, Some(player), Some(n), &["wow incredible you truly are a splendid knight"])
                                .await?;
                            // The grail may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::HOLY_GRAIL.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)
                                .await?;
                        } else {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["I am making progress", "But I have not recovered the grail yet"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Well the grail is very elusive", "It may take some perserverance"],
                            )
                            .await?;
                            if player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL)?
                                == 1
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["As I said before speak to Merlin", "in the workshop by the library"],
                                )
                                .await?;
                            }
                        }
                        return Ok(());
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["Hello, do you have a knight named Sir Percival?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah yes I remember, young percival",
                                "He rode off on a quest a couple of months ago",
                                "We are getting a bit worried, he's not back yet",
                                "He was going to try and recover the golden boots of Arkaneeses",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Any idea which way that would be?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Not exactly",
                                "We discovered, some magic golden feathers",
                                "They are said to point the way to the boots",
                                "they certainly point somewhere",
                                "just blowing gently on them",
                                "Will make them show the way to go",
                            ],
                        )
                        .await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::MAGIC_GOLDEN_FEATHER.id(),
                            Some(false),
                        )? {
                            player.message(cx, Some("King arthur gives you a feather"))?;
                            give(cx, Some(player), ItemId::MAGIC_GOLDEN_FEATHER.id(), 1)?;
                        }
                        return Ok(());
                    }
                    -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Thankyou for retrieving the grail",
                                "You shall be long remembered",
                                "As one of the greatest heros",
                                "Amongst the knights of the round table",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    _ => {}
                }
                /* KING ARTHUR MERLINS CRYSTAL**/
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 | 2 | 3 | 4 => {
                        npcsay(cx, Some(player), Some(n), &["Welcome to the court of King Arthur"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I am King Arthur"]).await?;
                        let option: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "I want to become a knight of the round table",
                                "So what are you doing in Runescape?",
                                "Thankyou very much",
                            ],
                        )
                        .await?;
                        //do not send over
                        if option == 0 {
                            say(cx, Some(player), Some(n), &["I want to become a knight of the round table"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well I think you need to go on a quest to prove yourself worthy",
                                    "My knights like a good quest",
                                    "Unfortunately our current quest is to rescue Merlin",
                                    "Back in England he got himself trapped in some sort of magical Crystal",
                                    "We've moved him from the cave we found him in",
                                    "He's upstairs in his tower",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I will see what I can do then"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Talk to my knights if you need any help"]).await?;
                            if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL,
                                    1,
                                )?;
                            }
                        } else if option == 1 {
                            say(cx, Some(player), Some(n), &["So what are you doing in Runescape"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Well legend says we will return to Britain in it's time of greatest need"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["But that's not for quite a while"]).await?;
                            npcsay(cx, Some(player), Some(n), &["So we've moved the whole outfit here for now"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["We're passing the time in Runescape"]).await?;
                        } else if option == 2 {
                            say(cx, Some(player), Some(n), &["thankyou very much"]).await?;
                        }
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["I have freed Merlin from his crystal"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Ah a good job well done", "I knight thee", "You are now a knight of the round table"],
                        )
                        .await?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL)
                            .await?;
                    }
                    -1 => {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["Now i am a knight of the round table", "Do you have anymore quests for me?"],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Aha, I'm glad you are here",
                                "I am sending out various knights on an important quest",
                                "I was wondering if you too would like to take up this quest?",
                            ],
                        )
                        .await?;
                        let q: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Tell me of this quest", "I am weary of questing for the time being"],
                        )
                        .await?;
                        if q == 0 {
                            /* ****************************/
                            /*START OF THE HOLY GRAIL QUEST**/
                            /* ****************************/
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well we recently found out",
                                    "The holy grail has passed into the runescape world",
                                    "This is most fortuitous",
                                    "None of my knights ever did return with it last time",
                                    "Now we have the opportunity to give it another go",
                                    "Maybe this time we will have more luck",
                                ],
                            )
                            .await?;
                            let start_holy: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &["I'd enjoy trying that", "I may come back and try that later"],
                            )
                            .await?;
                            if start_holy == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Go speak to Merlin",
                                        "He may be able to give a better clue as to where it is",
                                        "Now you have freed him from the crystal",
                                        "He has set up his workshop in the room next to the library",
                                    ],
                                )
                                .await?;
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::THE_HOLY_GRAIL,
                                    1,
                                )?;
                            } else if start_holy == 1 {
                                npcsay(cx, Some(player), Some(n), &["Be sure that you come speak to me soon then"])
                                    .await?;
                            }
                        } else if q == 1 {
                            npcsay(cx, Some(player), Some(n), &["Maybe later then"]).await?;
                            say(cx, Some(player), Some(n), &["Maybe so"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::SIR_GAWAIN.id() {
                if player.get_cache(cx)?.has_key(cx, Some("talked_to_gawain"))? {
                    npcsay(cx, Some(player), Some(n), &["Good day to you sir"]).await?;
                    let option: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Any idea how to get into Morgan Le Faye's stronghold?", "Hello again"],
                    )
                    .await?;
                    if option == 0 {
                        npcsay(cx, Some(player), Some(n), &["No you've got me stumped there"]).await?;
                    }
                    return Ok(());
                }
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 2 | 3 | 4 | 5 => {
                        npcsay(cx, Some(player), Some(n), &["Good day to you sir"]).await?;
                        let opt: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Good day", "Know you of any quests Sir knight?"],
                        )
                        .await?;
                        //do not send over
                        if opt == 0 {
                            say(cx, Some(player), Some(n), &["good day"]).await?;
                        } else if opt == 1 {
                            say(cx, Some(player), Some(n), &["Know you of any quests sir knight?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["The king is the man to talk to if you want a quest"])
                                .await?;
                        }
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["Good day to you sir"]).await?;
                        let option: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "Good day",
                                "Any ideas on how to get Merlin out that crystal?",
                                "Do you know how Merlin got trapped",
                            ],
                        )
                        .await?;
                        //do not send over
                        if option == 0 {
                            say(cx, Some(player), Some(n), &["good day"]).await?;
                        } else if option == 1 {
                            say(cx, Some(player), Some(n), &["Any ideas on how to get Merlin out that crystal?"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I'm a little stumped myself", "We've tried opening it with anything and everything"],
                            )
                            .await?;
                        } else if option == 2 {
                            say(cx, Some(player), Some(n), &["Do you know how Merlin got trapped?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I would guess this is the work of the evil Morgan Le Faye"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["And where can I find her?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["She lives in her stronghold to the south of here"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["Guarded by some renegade knights led by Sir Mordred"])
                                .await?;
                            player.get_cache(cx)?.store(cx, Some("talked_to_gawain"), true)?;
                            let sub_option: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "Any idea how to get into Morgan Le Faye's stronghold?",
                                    "Thankyou for the information",
                                ],
                            )
                            .await?;
                            if sub_option == 0 {
                                npcsay(cx, Some(player), Some(n), &["No you've got me stumped there"]).await?;
                            }
                        }
                    }
                    -1 => {
                        npcsay(cx, Some(player), Some(n), &["Good day to you sir"]).await?;
                        let ope: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Good day", "Know you of any quests Sir knight?"],
                        )
                        .await?;
                        //do not send over
                        if ope == 0 {
                            say(cx, Some(player), Some(n), &["good day"]).await?;
                        } else if ope == 1 {
                            say(cx, Some(player), Some(n), &["Know you of any quests sir knight?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I think you've done the main quest we were on right now"],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::SIR_LANCELOT.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Greetings I am Sir Lancelot the greatest knight in the land", "What do you want?"],
                        )
                        .await?;
                        if player.get_cache(cx)?.has_key(cx, Some("talked_to_gawain"))? {
                            let opt: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &[
                                    "I want to get Merlin out of the crystal",
                                    "You're a little full of yourself aren't you?",
                                    "Any ideas on how to get into Morgan Le Faye's stronghold?",
                                ],
                            )
                            .await?;
                            //do not send over
                            if opt == 0 {
                                say(cx, Some(player), Some(n), &["I want to get Merlin out of the crystal"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Well the knights of the round table can't manage it",
                                        "I can't see how a commoner like you could succeed where we have failed",
                                    ],
                                )
                                .await?;
                            } else if opt == 1 {
                                say(cx, Some(player), Some(n), &["You're a little full of yourself aren't you?"])
                                    .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "I have every right to be proud of myself",
                                        "My prowess in battle is world renowned",
                                    ],
                                )
                                .await?;
                            } else if opt == 2 {
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Any ideas on how to get into Morgan Le Fayes's stronghold"],
                                )
                                .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "That stronghold is built in a strong defensive position",
                                        "It's on a big rock sticking out into the sea",
                                        "There are two ways in that I know of, the large heavy front doors",
                                        "And the sea entrance, only penetrable by boat",
                                        "They take all their deliveries by boat",
                                    ],
                                )
                                .await?;
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::MERLINS_CRYSTAL,
                                    2,
                                )?;
                                player.get_cache(cx)?.remove(cx, Some("talked_to_gawain"))?;
                            }
                        } else {
                            let opt: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "I want to get Merlin out of the crystal",
                                    "You're a little full of yourself aren't you?",
                                ],
                            )
                            .await?;
                            if opt == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Well the knights of the round table can't manage it",
                                        "I can't see how a commoner like you could succeed where we have failed",
                                    ],
                                )
                                .await?;
                            } else if opt == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "I have every right to be proud of myself",
                                        "My prowess in battle is world renowned",
                                    ],
                                )
                                .await?;
                            }
                        }
                    }
                    2 | 3 | 4 | 5 | -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Greetings I am Sir Lancelot the greatest knight in the land", "What do you want?"],
                        )
                        .await?;
                        let opt: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["You're a little full of yourself aren't you?", "I seek a quest"],
                        )
                        .await?;
                        if opt == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I have every right to be proud of myself", "My prowess in battle is world renowned"],
                            )
                            .await?;
                        } else if opt == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Leave questing to the profesionals", "Such as myself"],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for MerlinsCrystal {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 294)
            || ((obj.get_id(cx)? == 287) && (item.get_catalog_id(cx)? == ItemId::EXCALIBUR.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 294 {
                if item.get_catalog_id(cx)? == ItemId::INSECT_REPELLANT.id() {
                    mes(cx, &["you squirt insect repellant on the beehive"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You see bees leaving the hive"])?;
                    delay(cx, 3).await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("squirt"))? {
                        player.get_cache(cx)?.store(cx, Some("squirt"), true)?;
                    }
                } else if item.get_catalog_id(cx)? == ItemId::BUCKET.id() {
                    mes(cx, &["You try to get some wax from the beehive"])?;
                    delay(cx, 3).await?;
                    if player.get_cache(cx)?.has_key(cx, Some("squirt"))? {
                        mes(cx, &["You get some wax from the hive"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["The bees fly back to the hive as the repellant wears off"])?;
                        delay(cx, 3).await?;
                        // The bucket may be gone by the end of the waits, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BUCKET.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::WAX_BUCKET.id(), 1)?;
                        player.get_cache(cx)?.remove(cx, Some("squirt"))?;
                    } else {
                        player.message(cx, Some("Suddenly bees fly out of the hive and sting you"))?;
                        player.damage(cx, 2)?;
                    }
                }
            } else if (obj.get_id(cx)? == 287) && (item.get_catalog_id(cx)? == ItemId::EXCALIBUR.id()) {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 4 {
                    mes(cx, &["The crystal shatters"])?;
                    delay(cx, 3).await?;
                    player.get_world(cx)?.unregister_game_object(cx, Some(obj))?;
                    player.get_world(cx)?.delayed_spawn_object(
                        cx,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, TimeUnit::SECONDS.to_millis(cx, 32)?)? as i32,
                    )?;
                    let merlin: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::MERLIN_CRYSTAL.id(), 10)?;
                    if merlin.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            merlin,
                            &[
                                "Thankyou thankyou",
                                "It's not fun being trapped in a giant crystal",
                                "Go speak to King Arthur, I'm sure he'll reward you",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("You have set Merlin free now talk to king arthur"))?;
                        player.update_quest_stage_quest_interface_i32(cx, self.rc(), 5)?;
                    }
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
pub struct MerlinsCrystalAnon1 {
    outer: Rc<MerlinsCrystal>,
    n: Option<Npc>,
}
impl SingleEventHooks for MerlinsCrystalAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        nn(&self.n)?.remove(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.MerlinsCrystal$1"
    }
}
