// Translated from fastrsc/content/plugins/authentic/quests/members/ClockTower.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::at_quest_stage;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::do_door_game_object_player_i32;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::set_quest_stage;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_obj_trigger::UseObjTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct ClockTower {
    me: Weak<ClockTower>,
}
impl ClockTower {
    pub fn new(cx: &Cx) -> Result<Rc<ClockTower>> {
        Ok(Rc::new_cyclic(|me| ClockTower { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ClockTower> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl QuestInterface for ClockTower {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::CLOCK_TOWER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Clock tower (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.clock_tower.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.clock_tower.get().reward(cx)?;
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
            player.get_cache(cx)?.remove(cx, Some("rats_dead"))?;
            player.get_cache(cx)?.remove(cx, Some("1st_cog"))?;
            player.get_cache(cx)?.remove(cx, Some("2nd_cog"))?;
            player.get_cache(cx)?.remove(cx, Some("3rd_cog"))?;
            player.get_cache(cx)?.remove(cx, Some("4th_cog"))?;
            give(cx, Some(player), ItemId::COINS.id(), 500)?;
            Ok(())
        })
    }
}
impl OpBoundTrigger for ClockTower {
    /// Wallobjects: #111 rat cage cell
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 111)
            || (((obj.get_id(cx)? == 22) && (obj.get_x(cx)? == 584)) && (obj.get_y(cx)? == 3457)));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 111 {
                if player.get_cache(cx)?.has_key(cx, Some("rats_dead"))? || at_quest_stage(cx, player, self.rc(), -1)? {
                    player.message(cx, Some("In a panic to escape, the rats have.."))?;
                    delay_none(cx).await?;
                    player.message(cx, Some("..bent the bars, you can just crawl through"))?;
                    if player.get_x(cx)? >= 583 {
                        player.set_location_point_bool(cx, Some(point::location(cx, 582, 3476)?), true)?;
                    } else {
                        player.set_location_point_bool(cx, Some(point::location(cx, 583, 3476)?), true)?;
                    }
                }
            } else if ((obj.get_id(cx)? == 22) && (obj.get_x(cx)? == 584)) && (obj.get_y(cx)? == 3457) {
                player.play_sound(cx, "secretdoor")?;
                player.message(cx, Some("You just went through a secret door"))?;
                do_door_game_object_player_i32(cx, obj, player, 16)?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for ClockTower {
    /// Objects: #362 Clock pole blue #363 Clock pole red #364 Clock pole purple
    /// #365 Clock pole black
    /// <p>
    /// #372 Gates open for first large cog (rats cage) #371 Gates closed #374
    /// Second Lever (rats cage) #373 First Lever (rats cage)
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((((obj.get_id(cx)? == 362) || (obj.get_id(cx)? == 363)) || (obj.get_id(cx)? == 364))
            || (obj.get_id(cx)? == 365))
            || ((obj.get_id(cx)? == 373) || (obj.get_id(cx)? == 374)))
            || ((obj.get_id(cx)? == 371) && (obj.get_y(cx)? == 3475)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((obj.get_id(cx)? == 362) || (obj.get_id(cx)? == 363)) || (obj.get_id(cx)? == 364))
                || (obj.get_id(cx)? == 365)
            {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 | 1 => {
                        if ((player.get_cache(cx)?.has_key(cx, Some("1st_cog"))? && (obj.get_id(cx)? == 364))
                            && (obj.get_x(cx)? == 581))
                            && (obj.get_y(cx)? == 2525)
                        {
                            player.message(cx, Some("There's a large cog on this pole"))?;
                            return Ok(());
                        } else if ((player.get_cache(cx)?.has_key(cx, Some("2nd_cog"))? && (obj.get_id(cx)? == 365))
                            && (obj.get_x(cx)? == 581))
                            && (obj.get_y(cx)? == 639)
                        {
                            player.message(cx, Some("There's a large cog on this pole"))?;
                            return Ok(());
                        } else if ((player.get_cache(cx)?.has_key(cx, Some("3rd_cog"))? && (obj.get_id(cx)? == 362))
                            && (obj.get_x(cx)? == 580))
                            && (obj.get_y(cx)? == 3470)
                        {
                            player.message(cx, Some("There's a large cog on this pole"))?;
                            return Ok(());
                        } else if ((player.get_cache(cx)?.has_key(cx, Some("4th_cog"))? && (obj.get_id(cx)? == 363))
                            && (obj.get_x(cx)? == 582))
                            && (obj.get_y(cx)? == 1582)
                        {
                            player.message(cx, Some("There's a large cog on this pole"))?;
                            return Ok(());
                        }
                        player.message(cx, Some("A large pole, a cog is missing"))?;
                    }
                    -1 => {
                        player.message(cx, Some("The clock is now working"))?;
                    }
                    _ => {}
                }
            } else if (obj.get_id(cx)? == 373) || (obj.get_id(cx)? == 374) {
                let mut dyn_gate: Option<GameObject> = None;
                let mut stat_gate: Option<GameObject> = None;
                let mut new_gate: GameObject;
                let mut correct_setup: bool = false;
                if obj.get_id(cx)? == 373 {
                    dyn_gate = nn(&player.get_world(cx)?.get_region_manager(cx)?)?
                        .get_region(cx, Some(point::location(cx, 594, 3475)?))?
                        .get_game_object(cx, point::location(cx, 594, 3475)?, player.into())?;
                    stat_gate = nn(&player.get_world(cx)?.get_region_manager(cx)?)?
                        .get_region(cx, Some(point::location(cx, 590, 3475)?))?
                        .get_game_object(cx, point::location(cx, 590, 3475)?, player.into())?;
                    //outer gate was open + inner gate is open
                    correct_setup = (nn(&dyn_gate)?.get_id(cx)? == 372) && (nn(&stat_gate)?.get_id(cx)? == 372);
                } else {
                    dyn_gate = nn(&player.get_world(cx)?.get_region_manager(cx)?)?
                        .get_region(cx, Some(point::location(cx, 590, 3475)?))?
                        .get_game_object(cx, point::location(cx, 590, 3475)?, player.into())?;
                    stat_gate = nn(&player.get_world(cx)?.get_region_manager(cx)?)?
                        .get_region(cx, Some(point::location(cx, 594, 3475)?))?
                        .get_game_object(cx, point::location(cx, 594, 3475)?, player.into())?;
                    //inner gate was closed + outer gate is closed
                    correct_setup = (nn(&dyn_gate)?.get_id(cx)? == 371) && (nn(&stat_gate)?.get_id(cx)? == 371);
                }
                //gate closed
                if nn(&dyn_gate)?.get_id(cx)? == 371 {
                    player.message(cx, Some("The gate swings open"))?;
                    new_gate = GameObject::new(cx, player.get_world(cx)?, nn(&dyn_gate)?.get_location(cx)?, 372, 0, 0)?;
                    player.get_world(cx)?.register_game_object(cx, Some(new_gate))?;
                } else {
                    //gate open
                    player.message(cx, Some("The gate creaks shut"))?;
                    new_gate = GameObject::new(cx, player.get_world(cx)?, nn(&dyn_gate)?.get_location(cx)?, 371, 0, 0)?;
                    player.get_world(cx)?.register_game_object(cx, Some(new_gate))?;
                }
                if player.get_cache(cx)?.has_key(cx, Some("foodtrough"))? && correct_setup {
                    mes(cx, &["In their panic the rats bend and twist"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The cage bars with their teeth"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["They're becoming weak, some have collapsed"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The rats are eating the poison"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["They're becoming weak, some have collapsed"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The rats are slowly dying"])?;
                    delay(cx, 3).await?;
                    for rats in nn(&player.get_view_area(cx)?)?.get_npcs_in_view(cx)?.to_vec() {
                        if rats.get_id(cx)? == NpcId::DUNGEON_RAT.id() {
                            rats.remove(cx)?;
                        }
                    }
                    player.get_cache(cx)?.remove(cx, Some("foodtrough"))?;
                    player.get_cache(cx)?.store(cx, Some("rats_dead"), true)?;
                }
            } else if (obj.get_id(cx)? == 371) && (obj.get_y(cx)? == 3475) {
                player.message(cx, Some("The gate is locked"))?;
                if player.get_config(cx)?.want_fixed_broken_mechanics(cx)?
                    && (player.get_x(cx)? == (obj.get_x(cx)? - 1))
                {
                    // Custom behaviour, to prevent players getting locked in the dungeon rat cage.
                    // Getting trapped by another player was not captured in replays,
                    // but according to player MOONBOLT, it was authentic & you could really trap people here in RSC.
                    //
                    // It has been a problem on the live server lately,
                    // since this bug effectively allows anyone to ban a player who happens to be between the gates.
                    delay(cx, 2).await?;
                    player.message(cx, Some("but it looks like you might be able to climb over"))?;
                    player.message(cx, Some("Would you like to give it a shot?"))?;
                    let climb_gate: i32 =
                        multi_player_strs(cx, player, &["Yes, climb the gate", "No, I'll stay here for now"]).await?;
                    if climb_gate == (-1) {
                        return Ok(());
                    }
                    if climb_gate == 0 {
                        player.message(
                            cx,
                            Some("you place your feet on the horizontal bars of the gate and try to lift yourself up"),
                        )?;
                        delay(cx, 3).await?;
                        if formulae::cut_web(cx)? {
                            player.message(cx, Some("You hop the gate"))?;
                            player.set_location(cx, Point::new(cx, obj.get_x(cx)?, player.get_y(cx)?)?)?;
                        } else {
                            if player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? > 5 {
                                player.message(cx, Some("You cut yourself on the pointy bars of the gate..."))?;
                                player.damage(cx, 1)?;
                            } else {
                                player.message(cx, Some("you scrape against the top of the ceiling"))?;
                            }
                            player.set_location(cx, Point::new(cx, obj.get_x(cx)?, player.get_y(cx)?)?)?;
                            player.message(cx, Some("but manage to make it over"))?;
                        }
                    } else {
                        player.message(cx, Some("You decide to wait instead."))?;
                    }
                } else {
                    player.message(cx, Some("The gate will not open from here"))?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for ClockTower {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        if ((i.get_id(cx)? == ItemId::LARGE_COG_PURPLE.id()) || (i.get_id(cx)? == ItemId::LARGE_COG_BLUE.id()))
            || (i.get_id(cx)? == ItemId::LARGE_COG_RED.id())
        {
            if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_PURPLE.id(), None)?
                || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLACK.id(), None)?)
                || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLUE.id(), None)?)
                || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_RED.id(), None)?
            {
                player.message(cx, Some("The cogs are heavy, you can only carry one"))?;
                return Ok(true);
            }
            return Ok(false);
        } else if i.get_id(cx)? == ItemId::LARGE_COG_BLACK.id() {
            return Ok(true);
        }
        return Ok(false);
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::LARGE_COG_BLACK.id() {
                if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::ICE_GLOVES.id())?
                    && player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::ICE_GLOVES.id())?
                {
                    mes(cx, &["The ice gloves cool down the cog"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You can carry it now"])?;
                    delay(cx, 3).await?;
                    if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLACK.id(), None)?
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_PURPLE.id(), None)?)
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLUE.id(), None)?)
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_RED.id(), None)?
                    {
                        player.message(cx, Some("You can only carry one"))?;
                    } else {
                        player.message(cx, Some("You take the cog"))?;
                        give(cx, Some(player), ItemId::LARGE_COG_BLACK.id(), 1)?;
                    }
                } else if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BUCKET_OF_WATER.id(), Some(false))? {
                    mes(cx, &["You pour water over the cog"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The cog quickly cools down"])?;
                    delay(cx, 3).await?;
                    if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLACK.id(), None)?
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_PURPLE.id(), None)?)
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLUE.id(), None)?)
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_RED.id(), None)?
                    {
                        player.message(cx, Some("You can only carry one"))?;
                    } else {
                        player.message(cx, Some("You take the cog"))?;
                        // The water may be gone by the end of the pour, a deliberate deviation (design §2, U179).
                        if !ifheld(cx, player, ItemId::BUCKET_OF_WATER.id(), 1)? {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::LARGE_COG_BLACK.id(), 1)?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BUCKET_OF_WATER.id())?))?;
                    }
                } else {
                    mes(cx, &["The cog is red hot from the flames, too hot to carry"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The cogs are heavy"])?;
                    delay(cx, 3).await?;
                    if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLACK.id(), None)?
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_PURPLE.id(), None)?)
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLUE.id(), None)?)
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_RED.id(), None)?
                    {
                        player.message(cx, Some("You can only carry one"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for ClockTower {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::BROTHER_KOJO.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::BROTHER_KOJO.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["Hello Monk"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello traveller, I'm Brother Kojo", "Do you know the time?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["No... Sorry"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh dear, oh dear, I must fix the clock",
                                "The town people are becoming angry",
                                "Please could you help?",
                            ],
                        )
                        .await?;
                        let menu: i32 =
                            multi(cx, player, Some(n), &["Ok old monk what can I do?", "Not now old monk"]).await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    Some(player.get_text(cx, "ClockTowerKojoOhThankYou")?),
                                    Some("In the cellar below you'll find four cogs".to_string()),
                                    Some("They're too heavy for me, but you should".to_string()),
                                    Some("Be able to carry them one at a time".to_string()),
                                    Some("One goes on each floor".to_string()),
                                    Some("But I can't remember which goes where".to_string()),
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I'll do my best"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Be careful, strange beasts dwell in the cellars"])
                                .await?;
                            set_quest_stage(cx, player, self.rc(), 1)?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["Ok then"]).await?;
                        }
                    }
                    1 => {
                        if ((player.get_cache(cx)?.has_key(cx, Some("1st_cog"))?
                            && player.get_cache(cx)?.has_key(cx, Some("2nd_cog"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("3rd_cog"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("4th_cog"))?
                        {
                            say(cx, Some(player), Some(n), &["I have replaced all the cogs"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Really..? wait, listen"]).await?;
                            player.message(cx, Some("Tick Tock, Tick Tock"))?;
                            npcsay(cx, Some(player), Some(n), &["Well done, well done"]).await?;
                            player.message(cx, Some("Tick Tock, Tick Tock"))?;
                            npcsay(cx, Some(player), Some(n), &["Yes yes yes, you've done it", "You are clever"])
                                .await?;
                            player.message(cx, Some("You have completed the clock tower quest"))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["That will please the village folk", "Please take these coins as a reward"],
                            )
                            .await?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::CLOCK_TOWER)
                                .await?;
                            return Ok(());
                        }
                        say(cx, Some(player), Some(n), &["Hello again"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh hello, are you having trouble?",
                                "The cogs are in four rooms below us",
                                "Place one cog on a pole on each",
                                "Of the four tower levels",
                            ],
                        )
                        .await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["Hello again Brother Kojo"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh hello there traveller",
                                "You've done a grand job with the clock",
                                "It's just like new",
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
impl UseLocTrigger for ClockTower {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 375) && (item.get_catalog_id(cx)? == ItemId::RAT_POISON.id()))
            || (((((obj.get_id(cx)? == 364) || (obj.get_id(cx)? == 363)) || (obj.get_id(cx)? == 362))
                || (obj.get_id(cx)? == 365))
                && ((((item.get_catalog_id(cx)? == ItemId::LARGE_COG_PURPLE.id())
                    || (item.get_catalog_id(cx)? == ItemId::LARGE_COG_BLACK.id()))
                    || (item.get_catalog_id(cx)? == ItemId::LARGE_COG_BLUE.id()))
                    || (item.get_catalog_id(cx)? == ItemId::LARGE_COG_RED.id()))));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 375) && (item.get_catalog_id(cx)? == ItemId::RAT_POISON.id()) {
                player.message(cx, Some("You pour the rat poison into the feeding trough"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAT_POISON.id())?))?;
                player.get_cache(cx)?.store(cx, Some("foodtrough"), true)?;
            } else {
                /* TOP PURPLE POLE OTHERWISE NOT FIT MESSAGE - 1st cog **/
                if ((((obj.get_id(cx)? == 364) || (obj.get_id(cx)? == 363)) || (obj.get_id(cx)? == 362))
                    || (obj.get_id(cx)? == 365))
                    && (item.get_catalog_id(cx)? == ItemId::LARGE_COG_PURPLE.id())
                {
                    if ((obj.get_id(cx)? == 364) && (obj.get_x(cx)? == 581)) && (obj.get_y(cx)? == 2525) {
                        if at_quest_stage(cx, player, self.rc(), 1)?
                            && (!player.get_cache(cx)?.has_key(cx, Some("1st_cog"))?)
                        {
                            player.message(cx, Some("The cog fits perfectly"))?;
                            // The trigger's item is still carried at the plugin's first run (design §2, U178).
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::LARGE_COG_PURPLE.id())?))?;
                            player.get_cache(cx)?.store(cx, Some("1st_cog"), true)?;
                        } else if at_quest_stage(cx, player, self.rc(), -1)?
                            || player.get_cache(cx)?.has_key(cx, Some("1st_cog"))?
                        {
                            player.message(cx, Some("You have already placed a cog here"))?;
                        }
                    } else {
                        player.message(cx, Some("The cog doesn't fit"))?;
                    }
                } else {
                    /* GROUND FLOOR BLACK POLE OTHERWISE NOT FIT MESSAGE - 2nd cog **/
                    if ((((obj.get_id(cx)? == 364) || (obj.get_id(cx)? == 363)) || (obj.get_id(cx)? == 362))
                        || (obj.get_id(cx)? == 365))
                        && (item.get_catalog_id(cx)? == ItemId::LARGE_COG_BLACK.id())
                    {
                        if ((obj.get_id(cx)? == 365) && (obj.get_x(cx)? == 581)) && (obj.get_y(cx)? == 639) {
                            if at_quest_stage(cx, player, self.rc(), 1)?
                                && (!player.get_cache(cx)?.has_key(cx, Some("2nd_cog"))?)
                            {
                                player.message(cx, Some("The cog fits perfectly"))?;
                                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::LARGE_COG_BLACK.id())?))?;
                                player.get_cache(cx)?.store(cx, Some("2nd_cog"), true)?;
                            } else if at_quest_stage(cx, player, self.rc(), -1)?
                                || player.get_cache(cx)?.has_key(cx, Some("2nd_cog"))?
                            {
                                player.message(cx, Some("You have already placed a cog here"))?;
                            }
                        } else {
                            player.message(cx, Some("The cog doesn't fit"))?;
                        }
                    } else {
                        /* BOTTOM FLOOR BLUE POLE OTHERWISE NOT FIT MESSAGE - 3rd cog **/
                        if ((((obj.get_id(cx)? == 364) || (obj.get_id(cx)? == 363)) || (obj.get_id(cx)? == 362))
                            || (obj.get_id(cx)? == 365))
                            && (item.get_catalog_id(cx)? == ItemId::LARGE_COG_BLUE.id())
                        {
                            if ((obj.get_id(cx)? == 362) && (obj.get_x(cx)? == 580)) && (obj.get_y(cx)? == 3470) {
                                if at_quest_stage(cx, player, self.rc(), 1)?
                                    && (!player.get_cache(cx)?.has_key(cx, Some("3rd_cog"))?)
                                {
                                    player.message(cx, Some("The cog fits perfectly"))?;
                                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::LARGE_COG_BLUE.id())?))?;
                                    player.get_cache(cx)?.store(cx, Some("3rd_cog"), true)?;
                                } else if at_quest_stage(cx, player, self.rc(), -1)?
                                    || player.get_cache(cx)?.has_key(cx, Some("3rd_cog"))?
                                {
                                    player.message(cx, Some("You have already placed a cog here"))?;
                                }
                            } else {
                                player.message(cx, Some("The cog doesn't fit"))?;
                            }
                        } else {
                            /* SECOND FLOOR RED POLE OTHERWISE NOT FIT MESSAGE - 4th cog **/
                            if ((((obj.get_id(cx)? == 364) || (obj.get_id(cx)? == 363)) || (obj.get_id(cx)? == 362))
                                || (obj.get_id(cx)? == 365))
                                && (item.get_catalog_id(cx)? == ItemId::LARGE_COG_RED.id())
                            {
                                if ((obj.get_id(cx)? == 363) && (obj.get_x(cx)? == 582)) && (obj.get_y(cx)? == 1582) {
                                    if at_quest_stage(cx, player, self.rc(), 1)?
                                        && (!player.get_cache(cx)?.has_key(cx, Some("4th_cog"))?)
                                    {
                                        player.message(cx, Some("The cog fits perfectly"))?;
                                        // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                        let _ = player
                                            .get_carried_items(cx)?
                                            .remove(cx, Some(Item::new(cx, ItemId::LARGE_COG_RED.id())?))?;
                                        player.get_cache(cx)?.store(cx, Some("4th_cog"), true)?;
                                    } else if at_quest_stage(cx, player, self.rc(), -1)?
                                        || player.get_cache(cx)?.has_key(cx, Some("4th_cog"))?
                                    {
                                        player.message(cx, Some("You have already placed a cog here"))?;
                                    }
                                } else {
                                    player.message(cx, Some("The cog doesn't fit"))?;
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseObjTrigger for ClockTower {
    fn block_use_obj(&self, cx: &Cx, player: Player, item: GroundItem, my_item: Item) -> Result<bool> {
        return Ok((my_item.get_catalog_id(cx)? == ItemId::BUCKET_OF_WATER.id())
            && (item.get_id(cx)? == ItemId::LARGE_COG_BLACK.id()));
    }
    fn on_use_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem, my_item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (my_item.get_catalog_id(cx)? == ItemId::BUCKET_OF_WATER.id())
                && (item.get_id(cx)? == ItemId::LARGE_COG_BLACK.id())
            {
                mes(cx, &["You pour water over the cog"])?;
                delay(cx, 3).await?;
                mes(cx, &["The cog quickly cools down"])?;
                delay(cx, 3).await?;
                if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLACK.id(), None)?
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_PURPLE.id(), None)?)
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_BLUE.id(), None)?)
                    || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LARGE_COG_RED.id(), None)?
                {
                    player.message(cx, Some("You can only carry one"))?;
                } else {
                    player.message(cx, Some("You take the cog"))?;
                    // The water may be gone by the end of the pour, a deliberate deviation (design §2, U179).
                    if !ifheld(cx, player, ItemId::BUCKET_OF_WATER.id(), 1)? {
                        return Ok(());
                    }
                    give(cx, Some(player), ItemId::LARGE_COG_BLACK.id(), 1)?;
                    let _ =
                        player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BUCKET_OF_WATER.id())?))?;
                }
            }
            Ok(())
        })
    }
}
/*
 * NPCS: #366 Brother Kojo
 */
/*
 * InvUseObjects: #375 Foodtrough #731 Rat Poison used for killing rats (put
 * poison in the trough) #730 Large cog #364 Purple clock pole (attaching)
 */
