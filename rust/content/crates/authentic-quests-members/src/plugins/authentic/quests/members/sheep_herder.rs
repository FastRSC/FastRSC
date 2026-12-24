// Translated from fastrsc/content/plugins/authentic/quests/members/SheepHerder.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::event::restartable_delayed_event::RestartableDelayedEvent;
use fastrsc_content_api::api::event::restartable_delayed_event::RestartableDelayedEventHooks;
use fastrsc_content_api::api::event::rsc::game_state_event::GameStateEvent;
use fastrsc_content_api::api::event::rsc::game_state_event::GameStateEventHooks;
use fastrsc_content_api::api::event::rsc::game_state_event::StateEventContext;
use fastrsc_content_api::api::event::rsc::single_tick_event::SingleTickEvent;
use fastrsc_content_api::api::event::rsc::single_tick_event::SingleTickEventHooks;
use fastrsc_content_api::api::external::npc_loc::NPCLoc;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::mob::Mob;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::path::Path;
use fastrsc_content_api::api::model::path::PathType;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

/// The static fields of `SheepHerder` that are no constants, one set per world.
pub struct SheepHerderStatics {
    // plugin classes are shared by every server in a JVM
    pub npc_event_map: Field<Map<Npc, RestartableDelayedEvent>>,
}
impl Statics for SheepHerderStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_npc_event_map: Map<Npc, RestartableDelayedEvent> = Map::hash();
        Ok(SheepHerderStatics { npc_event_map: Field::new(st_npc_event_map) })
    }
}
pub struct SheepHerder {
    me: Weak<SheepHerder>,
    pub base_tick: Field<i32>,
}
impl SheepHerder {
    pub const GATE: i32 = 443;
    pub const CATTLE_FURNACE: i32 = 444;
    pub fn new(cx: &Cx) -> Result<Rc<SheepHerder>> {
        #[allow(unused_mut)]
        let mut this_base_tick: i32 = 640;
        Ok(Rc::new_cyclic(|me| SheepHerder { me: me.clone(), base_tick: Field::new(this_base_tick) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SheepHerder> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn wearing_protective_clothing(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(player
            .get_carried_items(cx)?
            .get_equipment(cx)?
            .has_equipped(cx, ItemId::PROTECTIVE_JACKET.id())?
            && player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::PROTECTIVE_TROUSERS.id())?);
    }
    pub fn handle_gate_sounds(&self, cx: &Cx, player: Player) -> Result<()> {
        player.play_sound(cx, "opendoor")?;
        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                SingleTickEvent::new_with(
                    cx,
                    player.get_world(cx)?,
                    player.into(),
                    5,
                    "Sheep Herder Gate Sounds",
                    Rc::new(SheepHerderAnon1 { outer: self.rc(), player: player.clone() }),
                )?
                .into(),
            ),
        )?;
        Ok(())
    }
    pub fn open_gatey(&self, cx: &Cx, object: GameObject, player: Player) -> Result<()> {
        self.handle_gate_sounds(cx, player)?;
        player.message(cx, Some("you open the gate and walk through"))?;
        player.get_world(cx)?.replace_game_object(
            cx,
            Some(object),
            Some(GameObject::new(
                cx,
                object.get_world(cx)?,
                object.get_location(cx)?,
                442,
                object.get_direction(cx)?,
                object.get_type(cx)?,
            )?),
        )?;
        player.get_world(cx)?.delayed_spawn_object(
            cx,
            object.get_loc(cx)?,
            nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32,
        )?;
        Ok(())
    }
    pub async fn sheep_yell(&self, cx: &Cx, player: Player) -> Result<()> {
        delay_none(cx).await?;
        player.message(cx, Some("@yel@:Baaaaaaaaa!!!"))?;
        Ok(())
    }
    pub fn move_npc(cx: &Cx, n: Mob, x: i32, y: i32) -> Result<()> {
        n.reset_path(cx)?;
        n.set_location_point_bool(cx, Some(Point::new(cx, x, y)?), true)?;
        Ok(())
    }
    pub fn walk_mob(cx: &Cx, n: Mob, waypoints: Arr<Point>) -> Result<()> {
        n.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.submit(
            cx,
            {
                let n = n;
                let waypoints = waypoints.clone();
                move |cx: &Cx| -> Result<_> {
                    n.reset_path(cx)?;
                    let path: Path = Path::new(cx, n, PathType::WALK_TO_POINT)?;
                    for point in waypoints.to_vec() {
                        path.add_step(cx, point.get_x(cx)?, point.get_y(cx)?)?;
                    }
                    path.finish(cx)?;
                    n.get_walking_queue(cx)?.set_path(cx, Some(path))?;
                    Ok(())
                }
            },
            "Walk Mob",
        )?;
        Ok(())
    }
}
impl QuestInterface for SheepHerder {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::SHEEP_HERDER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Sheep Herder (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.sheep_herder.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("well done, you have completed the Plaguesheep quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.sheep_herder.get().reward(cx)?;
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
impl OpLocTrigger for SheepHerder {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == SheepHerder::GATE);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == SheepHerder::GATE {
                if self.wearing_protective_clothing(cx, player)?
                    || ((!self.wearing_protective_clothing(cx, player)?) && (player.get_x(cx)? == 589))
                {
                    self.open_gatey(cx, obj, player)?;
                    if player.get_x(cx)? <= 588 {
                        player.teleport_i32_i32_bool(cx, 589, 541, false)?;
                    } else {
                        player.teleport_i32_i32_bool(cx, 588, 540, false)?;
                    }
                } else {
                    mes(cx, &["this is a restricted area"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["you cannot enter without protective clothing"])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for SheepHerder {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::COUNCILLOR_HALGRIVE.id()) || (n.get_id(cx)? == NpcId::FARMER_BRUMTY.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::FARMER_BRUMTY.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    2 => {
                        say(cx, Some(player), Some(n), &["hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "hello adventurer",
                                "be careful rounding up those sheep",
                                "i don't think they've wandered far",
                                "but if you touch them you'll become infected as well",
                                "there should be a cattle prod in the barn",
                                "you can use it to herd up the sheep",
                            ],
                        )
                        .await?;
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello there", "i'm sorry about your sheep"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "that's ok, it had to be done",
                                "i just hope none of my other livestock becomes infected",
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::COUNCILLOR_HALGRIVE.id() {
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        say(cx, Some(player), Some(n), &["how are you?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I've been better"]).await?;
                        // do not send over
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["What's wrong?", "That's life for you"],
                        )
                        .await?;
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["What's wrong?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "a plague has spread over west ardounge",
                                    "apparently it's reasonably contained",
                                    "but four infected sheep have escaped",
                                    "they're roaming free in and around east ardounge",
                                    "the whole city could be infected in days",
                                    "i need someone to gather the sheep",
                                    "herd them into a safe enclosure",
                                    "then kill the sheep",
                                    "their remains will also need to be disposed of safely in a furnace",
                                ],
                            )
                            .await?;
                            let menu2: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["I can do that for you", "That's not a job for me"],
                            )
                            .await?;
                            if menu2 == 0 {
                                say(cx, Some(player), Some(n), &["i can do that for you"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "good, the enclosure is to the north of the city",
                                        "On farmer Brumty's farm",
                                        "the four sheep should still be close to it",
                                        "before you go into the enclosure",
                                        "make sure you have protective clothing on",
                                        "otherwise you'll catch the plague",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["where do I get protective clothing?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Doctor Orbon wears it when trying to save the infected",
                                        "you'll find him in the chapel",
                                        "take this poisoned animal feed",
                                        "give it to the four sheep and they'll peacefully fall asleep",
                                    ],
                                )
                                .await?;
                                mes(cx, &["The councillor gives you some sheep poison"])?;
                                delay(cx, 3).await?;
                                give(cx, Some(player), ItemId::POISONED_ANIMAL_FEED.id(), 1)?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                            } else if menu2 == 1 {
                                say(cx, Some(player), Some(n), &["that's not a job for me"]).await?;
                                npcsay(cx, Some(player), Some(n), &["fair enough, it's not nice work"]).await?;
                            }
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["that's life for you"]).await?;
                        }
                    }
                    1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["please find those four sheep as soon as you can", "every second counts"],
                        )
                        .await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POISONED_ANIMAL_FEED.id(), None)? {
                            say(cx, Some(player), Some(n), &["Some more sheep poison might be useful"]).await?;
                            mes(cx, &["The councillor gives you some more sheep poison"])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::POISONED_ANIMAL_FEED.id(), 1)?;
                        }
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(n), &["have you managed to dispose of those four sheep?"])
                            .await?;
                        if ((player.get_cache(cx)?.has_key(cx, Some("plagueremain1st"))?
                            && player.get_cache(cx)?.has_key(cx, Some("plagueremain2nd"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("plagueremain3th"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("plagueremain4th"))?
                        {
                            say(cx, Some(player), Some(n), &["yes i have"]).await?;
                            player.get_cache(cx)?.remove(cx, Some("plague1st"))?;
                            player.get_cache(cx)?.remove(cx, Some("plague2nd"))?;
                            player.get_cache(cx)?.remove(cx, Some("plague3th"))?;
                            player.get_cache(cx)?.remove(cx, Some("plague4th"))?;
                            player.get_cache(cx)?.remove(cx, Some("plagueremain1st"))?;
                            player.get_cache(cx)?.remove(cx, Some("plagueremain2nd"))?;
                            player.get_cache(cx)?.remove(cx, Some("plagueremain3th"))?;
                            player.get_cache(cx)?.remove(cx, Some("plagueremain4th"))?;
                            player
                                .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::SHEEP_HERDER)
                                .await?;
                            give(cx, Some(player), ItemId::COINS.id(), 3100)?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["here take one hundred coins to cover the price of your protective clothing"],
                            )
                            .await?;
                            mes(cx, &["halgrive gives you 100 coins"])?;
                            delay(cx, 3).await?;
                            npcsay(cx, Some(player), Some(n), &["and another three thousand for your efforts"]).await?;
                            mes(cx, &["halgrive gives you another 3000 coins"])?;
                            delay(cx, 3).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["erm not quite"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "not quite's not good enough",
                                    "all four sheep must be captured, slain and their remains burnt",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["ok i'll get to it"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::POISONED_ANIMAL_FEED.id(),
                                None,
                            )? {
                                say(cx, Some(player), Some(n), &["Some more sheep poison might be useful"]).await?;
                                player.message(cx, Some("The councillor gives you some more sheep poison"))?;
                                give(cx, Some(player), ItemId::POISONED_ANIMAL_FEED.id(), 1)?;
                            }
                        }
                    }
                    -1 => {
                        say(cx, Some(player), Some(n), &["hello again halgrive"]).await?;
                        npcsay(cx, Some(player), Some(n), &["well hello again traveller", "how are you"]).await?;
                        say(cx, Some(player), Some(n), &["good thanks and yourself?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["much better now i don't have to worry about those sheep"])
                            .await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for SheepHerder {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(obj.get_id(cx)? == SheepHerder::CATTLE_FURNACE);
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == SheepHerder::CATTLE_FURNACE {
                if data_conversions::in_array(
                    cx,
                    Some(arr![
                        ItemId::PLAGUED_SHEEP_REMAINS_1.id(),
                        ItemId::PLAGUED_SHEEP_REMAINS_2.id(),
                        ItemId::PLAGUED_SHEEP_REMAINS_3.id(),
                        ItemId::PLAGUED_SHEEP_REMAINS_4.id(),
                    ]),
                    item.get_catalog_id(cx)?,
                )? {
                    if player.get_quest_stage_quest_interface(cx, self.rc())? != (-1) {
                        if item.get_catalog_id(cx)? == ItemId::PLAGUED_SHEEP_REMAINS_1.id() {
                            if !player.get_cache(cx)?.has_key(cx, Some("plagueremain1st"))? {
                                player.get_cache(cx)?.store(cx, Some("plagueremain1st"), true)?;
                                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::PLAGUED_SHEEP_REMAINS_1.id())?))?;
                            } else {
                                mes(cx, &["You need to kill this sheep yourself"])?;
                                delay(cx, 3).await?;
                                return Ok(());
                            }
                        } else if item.get_catalog_id(cx)? == ItemId::PLAGUED_SHEEP_REMAINS_2.id() {
                            if !player.get_cache(cx)?.has_key(cx, Some("plagueremain2nd"))? {
                                player.get_cache(cx)?.store(cx, Some("plagueremain2nd"), true)?;
                                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::PLAGUED_SHEEP_REMAINS_2.id())?))?;
                            } else {
                                mes(cx, &["You need to kill this sheep yourself"])?;
                                delay(cx, 3).await?;
                                return Ok(());
                            }
                        } else if item.get_catalog_id(cx)? == ItemId::PLAGUED_SHEEP_REMAINS_3.id() {
                            if !player.get_cache(cx)?.has_key(cx, Some("plagueremain3th"))? {
                                player.get_cache(cx)?.store(cx, Some("plagueremain3th"), true)?;
                                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::PLAGUED_SHEEP_REMAINS_3.id())?))?;
                            } else {
                                mes(cx, &["You need to kill this sheep yourself"])?;
                                delay(cx, 3).await?;
                                return Ok(());
                            }
                        } else if item.get_catalog_id(cx)? == ItemId::PLAGUED_SHEEP_REMAINS_4.id() {
                            if !player.get_cache(cx)?.has_key(cx, Some("plagueremain4th"))? {
                                player.get_cache(cx)?.store(cx, Some("plagueremain4th"), true)?;
                                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::PLAGUED_SHEEP_REMAINS_4.id())?))?;
                            } else {
                                mes(cx, &["You need to kill this sheep yourself"])?;
                                delay(cx, 3).await?;
                                return Ok(());
                            }
                        }
                        mes(cx, &["you put the sheep remains in the furnace"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["the remains burn to dust"])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["You have already completed this quest"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    mes(cx, &["Nothing interesting happens"])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for SheepHerder {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::FIRST_PLAGUE_SHEEP.id(),
                NpcId::SECOND_PLAGUE_SHEEP.id(),
                NpcId::THIRD_PLAGUE_SHEEP.id(),
                NpcId::FOURTH_PLAGUE_SHEEP.id(),
            ]),
            npc.get_id(cx)?,
        )?);
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, plague_sheep: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((plague_sheep.get_id(cx)? == NpcId::FIRST_PLAGUE_SHEEP.id())
                || (plague_sheep.get_id(cx)? == NpcId::SECOND_PLAGUE_SHEEP.id()))
                || (plague_sheep.get_id(cx)? == NpcId::THIRD_PLAGUE_SHEEP.id()))
                || (plague_sheep.get_id(cx)? == NpcId::FOURTH_PLAGUE_SHEEP.id())
            {
                if item.get_catalog_id(cx)? == ItemId::CATTLE_PROD.id() {
                    if (player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::PROTECTIVE_TROUSERS.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::PROTECTIVE_JACKET.id())?)
                        && (player.get_quest_stage(cx, self.get_quest_id(cx)?)? != (-1))
                    {
                        if nn(&plague_sheep.get_location(cx)?)?.in_bounds(cx, 589, 543, 592, 548)? {
                            player.message(cx, Some("The sheep is already in the pen"))?;
                            return Ok(());
                        }
                        player.message(cx, Some("you nudge the sheep forward"))?;
                        let mut npc_event: Option<RestartableDelayedEvent> =
                            cx.statics::<SheepHerderStatics>()?.npc_event_map.get().get(&plague_sheep);
                        //nudging outside of pen resets the timer
                        if npc_event.is_none() {
                            npc_event = Some(RestartableDelayedEvent::new_with(
                                cx,
                                player.get_world(cx)?,
                                player,
                                2 * self.base_tick.get(),
                                "Sheep Herder Nudge Sheep",
                                Rc::new(SheepHerderAnon2 {
                                    outer: self.rc(),
                                    plague_sheep: plague_sheep.clone(),
                                    times_ran: Field::new(0),
                                }),
                            )?);
                            cx.statics::<SheepHerderStatics>()?.npc_event_map.get().put(plague_sheep, nn(&npc_event)?);
                            player
                                .get_world(cx)?
                                .get_server(cx)?
                                .get_game_event_handler(cx)?
                                .add(cx, npc_event.map(Into::into))?;
                        } else {
                            nn(&npc_event)?.reset(cx)?;
                        }
                        let location: Option<NPCLoc> = plague_sheep.get_loc(cx)?;
                        match NpcId::get_by_id(cx, plague_sheep.get_id(cx)?)? {
                            NpcId::FIRST_PLAGUE_SHEEP => {
                                //minX:576, maxX: 599. minY: 534, maxY: 566
                                if player.get_y(cx)? >= 563 {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon3 {
                                                    outer: self.rc(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if player.get_y(cx)? >= 559 {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon4 {
                                                    outer: self.rc(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if (player.get_y(cx)? <= 558) && (player.get_y(cx)? > 542) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon5 {
                                                    outer: self.rc(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if player.get_y(cx)? < 543 {
                                    self.sheep_yell(cx, player).await?;
                                    player.message(cx, Some("the sheep jumps the gate into the enclosure"))?;
                                    SheepHerder::move_npc(cx, plague_sheep.into(), 590, 546)?;
                                    return Ok(());
                                }
                                player.message(cx, Some("the sheep runs to the north"))?;
                                self.sheep_yell(cx, player).await?;
                            }
                            NpcId::SECOND_PLAGUE_SHEEP => {
                                // minX:576, maxX: 599. minY: 534, maxY: 566
                                if player.get_y(cx)? >= 559 {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon6 {
                                                    outer: self.rc(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if (player.get_y(cx)? <= 558) && (player.get_y(cx)? > 542) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon7 {
                                                    outer: self.rc(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if player.get_y(cx)? < 543 {
                                    self.sheep_yell(cx, player).await?;
                                    player.message(cx, Some("the sheep jumps the gate into the enclosure"))?;
                                    SheepHerder::move_npc(cx, plague_sheep.into(), 590, 546)?;
                                    return Ok(());
                                }
                                player.message(cx, Some("the sheep runs to the north"))?;
                                self.sheep_yell(cx, player).await?;
                            }
                            NpcId::THIRD_PLAGUE_SHEEP => {
                                //minx:570, maxX:624, minY:527, maxY: 566
                                if plague_sheep.get_x(cx)? > 618 {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon8 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if (plague_sheep.get_x(cx)? < 619) && (plague_sheep.get_x(cx)? > 612) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon9 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if (plague_sheep.get_x(cx)? < 613) && (plague_sheep.get_x(cx)? > 602) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon10 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if (plague_sheep.get_x(cx)? < 603) && (plague_sheep.get_x(cx)? > 592) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon11 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if (plague_sheep.get_x(cx)? < 593) && (plague_sheep.get_x(cx)? > 582) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon12 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if plague_sheep.get_x(cx)? < 586 {
                                    self.sheep_yell(cx, player).await?;
                                    player.message(cx, Some("the sheep jumps the gate into the enclosure"))?;
                                    SheepHerder::move_npc(cx, plague_sheep.into(), 590, 546)?;
                                    return Ok(());
                                }
                                self.sheep_yell(cx, player).await?;
                            }
                            NpcId::FOURTH_PLAGUE_SHEEP => {
                                //change db values. minX:581, maxX: 604. minY: 536, maxY: 606
                                if (plague_sheep.get_x(cx)? == 603) && (plague_sheep.get_y(cx)? < 589) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon13 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if (plague_sheep.get_y(cx)? > 589) && (plague_sheep.get_y(cx)? < 599) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon14 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                    location: location.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                //walkMob(plagueSheep, new Point(596, 603), new Point(598, 599));
                                } else if (plague_sheep.get_y(cx)? > 598) && (plague_sheep.get_y(cx)? < 604) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon15 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                //walkMob(plagueSheep, new Point(589, 595), new Point(593, 595), new Point(595, 587));
                                } else if (plague_sheep.get_y(cx)? > 583) && (plague_sheep.get_y(cx)? < 588) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon16 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                //walkMob(plagueSheep, new Point(594, 584), new Point(594, 586));
                                } else if (plague_sheep.get_y(cx)? > 575) && (plague_sheep.get_y(cx)? < 585) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon17 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                //walkMob(plagueSheep, new Point(594, 578), new Point(595, 578));
                                } else if (plague_sheep.get_y(cx)? > 567) && (plague_sheep.get_y(cx)? < 576) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon18 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                //walkMob(plagueSheep, new Point(594, 567), new Point(595, 567));
                                } else if (plague_sheep.get_y(cx)? > 565) && (plague_sheep.get_y(cx)? < 568) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon19 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                //walkMob(plagueSheep, new Point(596, 567));
                                } else if (plague_sheep.get_y(cx)? > 551) && (plague_sheep.get_y(cx)? < 562) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon20 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                } else if (plague_sheep.get_y(cx)? > 547) && (plague_sheep.get_y(cx)? < 552) {
                                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                        cx,
                                        Some(
                                            GameStateEvent::new_with(
                                                cx,
                                                player.get_world(cx)?,
                                                player.into(),
                                                0,
                                                "Plague Sheep",
                                                Rc::new(SheepHerderAnon21 {
                                                    outer: self.rc(),
                                                    player: player.clone(),
                                                    plague_sheep: plague_sheep.clone(),
                                                }),
                                            )?
                                            .into(),
                                        ),
                                    )?;
                                //walkMob(plagueSheep, new Point(588, 549));
                                } else if plague_sheep.get_y(cx)? <= 547 {
                                    self.sheep_yell(cx, player).await?;
                                    player.message(cx, Some("the sheep jumps the gate into the enclosure"))?;
                                    SheepHerder::move_npc(cx, plague_sheep.into(), 590, 546)?;
                                    return Ok(());
                                }
                                self.sheep_yell(cx, player).await?;
                            }
                            _ => {}
                        }
                    } else {
                        mes(cx, &["this sheep has the plague"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you better not touch it"])?;
                        delay(cx, 3).await?;
                    }
                } else if item.get_catalog_id(cx)? == ItemId::POISONED_ANIMAL_FEED.id() {
                    if nn(&plague_sheep.get_location(cx)?)?.in_bounds(cx, 589, 543, 592, 548)? {
                        if plague_sheep.get_id(cx)? == NpcId::FIRST_PLAGUE_SHEEP.id() {
                            if player.get_cache(cx)?.has_key(cx, Some("plagueremain1st"))? {
                                mes(cx, &["You have already disposed of this sheep"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Find a different sheep"])?;
                                delay(cx, 3).await?;
                                return Ok(());
                            }
                        } else if plague_sheep.get_id(cx)? == NpcId::SECOND_PLAGUE_SHEEP.id() {
                            if player.get_cache(cx)?.has_key(cx, Some("plagueremain2nd"))? {
                                mes(cx, &["You have already disposed of this sheep"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Find a different sheep"])?;
                                delay(cx, 3).await?;
                                return Ok(());
                            }
                        } else if plague_sheep.get_id(cx)? == NpcId::THIRD_PLAGUE_SHEEP.id() {
                            if player.get_cache(cx)?.has_key(cx, Some("plagueremain3th"))? {
                                mes(cx, &["You have already disposed of this sheep"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Find a different sheep"])?;
                                delay(cx, 3).await?;
                                return Ok(());
                            }
                        } else if plague_sheep.get_id(cx)? == NpcId::FOURTH_PLAGUE_SHEEP.id() {
                            if player.get_cache(cx)?.has_key(cx, Some("plagueremain4th"))? {
                                mes(cx, &["You have already disposed of this sheep"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["Find a different sheep"])?;
                                delay(cx, 3).await?;
                                return Ok(());
                            }
                        }
                        mes(cx, &["you give the sheep poisoned sheep feed"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("the sheep collapses to the floor and dies"))?;
                        plague_sheep.killed_by(cx, Some(player.into()))?;
                    } else {
                        mes(cx, &["you can't kill the sheep out here"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you might spread the plague"])?;
                        delay(cx, 3).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
pub struct SheepHerderAnon1 {
    outer: Rc<SheepHerder>,
    player: Player,
}
impl SingleTickEventHooks for SheepHerderAnon1 {
    fn action(&self, cx: &Cx, this: SingleTickEvent) -> Result<()> {
        self.player.play_sound(cx, "opendoor")?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$1"
    }
}
pub struct SheepHerderAnon2 {
    outer: Rc<SheepHerder>,
    plague_sheep: Npc,
    times_ran: Field<i32>,
}
impl RestartableDelayedEventHooks for SheepHerderAnon2 {
    fn run(&self, cx: &Cx, this: RestartableDelayedEvent) -> Result<()> {
        if self.times_ran.get() > 60 {
            self.plague_sheep.remove(cx)?;
            this.stop(cx)?;
            cx.statics::<SheepHerderStatics>()?.npc_event_map.get().remove(&self.plague_sheep);
        }
        self.times_ran.set(self.times_ran.get() + 1);
        Ok(())
    }
    fn reset(&self, cx: &Cx, this: RestartableDelayedEvent) -> Result<()> {
        self.times_ran.set(0);
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$2"
    }
}
pub struct SheepHerderAnon3 {
    outer: Rc<SheepHerder>,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon3 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                SheepHerder::move_npc(cx, plague_sheep.into(), 580, 558)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$3"
    }
}
pub struct SheepHerderAnon4 {
    outer: Rc<SheepHerder>,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon4 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                SheepHerder::move_npc(cx, plague_sheep.into(), 585, 553)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 582, 555)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$4"
    }
}
pub struct SheepHerderAnon5 {
    outer: Rc<SheepHerder>,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon5 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                SheepHerder::move_npc(cx, plague_sheep.into(), 594, 538)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 587, 538)?,
                        Point::new(cx, 578, 546)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$5"
    }
}
pub struct SheepHerderAnon6 {
    outer: Rc<SheepHerder>,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon6 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                SheepHerder::move_npc(cx, plague_sheep.into(), 585, 553)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 582, 555)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$6"
    }
}
pub struct SheepHerderAnon7 {
    outer: Rc<SheepHerder>,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon7 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                SheepHerder::move_npc(cx, plague_sheep.into(), 585, 553)?; //intentionally add bug for authenticity
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                SheepHerder::move_npc(cx, plague_sheep.into(), 594, 538)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 2, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 587, 538)?,
                        Point::new(cx, 581, 542)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$7"
    }
}
pub struct SheepHerderAnon8 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon8 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the east"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 614, 531)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$8"
    }
}
pub struct SheepHerderAnon9 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon9 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the east"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 604, 531)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 614, 531)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$9"
    }
}
pub struct SheepHerderAnon10 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon10 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the east"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 594, 531)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 604, 531)?,
                        Point::new(cx, 614, 531)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$10"
    }
}
pub struct SheepHerderAnon11 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon11 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the east"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 584, 531)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 585, 532)?,
                        Point::new(cx, 589, 532)?,
                        Point::new(cx, 594, 531)?,
                        Point::new(cx, 604, 531)?,
                        Point::new(cx, 614, 531)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$11"
    }
}
pub struct SheepHerderAnon12 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon12 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the southeast"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 579, 543)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 589, 532)?,
                        Point::new(cx, 594, 531)?,
                        Point::new(cx, 604, 531)?,
                        Point::new(cx, 614, 531)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$12"
    }
}
pub struct SheepHerderAnon13 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon13 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the south"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 603, 595)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                //											plagueSheep.walkToEntityAStar(603, 595);
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$13"
    }
}
pub struct SheepHerderAnon14 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
    location: Option<NPCLoc>,
}
impl GameStateEventHooks for SheepHerderAnon14 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the southeast"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 591, 603)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let location = self.location;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                //											plagueSheep.walkToEntityAStar(603, 595);
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![
                        Point::new(cx, 596, 603)?,
                        Point::new(cx, 598, 599)?,
                        Point::new(cx, nn(&location)?.start_x(cx)?, nn(&location)?.start_y(cx)?)?,
                    ],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$14"
    }
}
pub struct SheepHerderAnon15 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
}
impl GameStateEventHooks for SheepHerderAnon15 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs over the river to the northeast"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 587, 596)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                //											plagueSheep.walkToEntityAStar(591, 603);
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![Point::new(cx, 589, 595)?, Point::new(cx, 593, 595)?, Point::new(cx, 595, 587)?,],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$15"
    }
}
pub struct SheepHerderAnon16 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
}
impl GameStateEventHooks for SheepHerderAnon16 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the north"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 588, 578)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                //											plagueSheep.walkToEntityAStar(587, 596);
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![Point::new(cx, 594, 584)?, Point::new(cx, 594, 586)?,],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$16"
    }
}
pub struct SheepHerderAnon17 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
}
impl GameStateEventHooks for SheepHerderAnon17 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the north"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 588, 570)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                //											plagueSheep.walkToEntityAStar(588, 578);
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![Point::new(cx, 594, 578)?, Point::new(cx, 595, 578)?,],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$17"
    }
}
pub struct SheepHerderAnon18 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
}
impl GameStateEventHooks for SheepHerderAnon18 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the northeast"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 589, 562)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                //											plagueSheep.walkToEntityAStar(588, 570);
                SheepHerder::walk_mob(
                    cx,
                    plague_sheep.into(),
                    arr![Point::new(cx, 594, 567)?, Point::new(cx, 595, 567)?,],
                )?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$18"
    }
}
pub struct SheepHerderAnon19 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
}
impl GameStateEventHooks for SheepHerderAnon19 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the northeast"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 587, 552)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                //											plagueSheep.walkToEntityAStar(589, 562);
                SheepHerder::walk_mob(cx, plague_sheep.into(), arr![Point::new(cx, 596, 567)?,])?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$19"
    }
}
pub struct SheepHerderAnon20 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
}
impl GameStateEventHooks for SheepHerderAnon20 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the northeast"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 586, 547)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                SheepHerder::walk_mob(cx, plague_sheep.into(), arr![Point::new(cx, 598, 557)?,])?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$20"
    }
}
pub struct SheepHerderAnon21 {
    outer: Rc<SheepHerder>,
    player: Player,
    plague_sheep: Npc,
}
impl GameStateEventHooks for SheepHerderAnon21 {
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()> {
        this.add_state(cx, 0, {
            let player = self.player;
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<_> {
                player.message(cx, Some("the sheep runs to the northeast"))?;
                SheepHerder::move_npc(cx, plague_sheep.into(), 586, 539)?;
                return Ok(this.invoke_next_state(cx, 2)?);
            }
        })?;
        this.add_state(cx, 1, {
            let plague_sheep = self.plague_sheep;
            let outer = self.outer.clone();
            move |cx: &Cx| -> Result<Option<StateEventContext>> {
                //											plagueSheep.walkToEntityAStar(586, 547);
                SheepHerder::walk_mob(cx, plague_sheep.into(), arr![Point::new(cx, 588, 549)?,])?;
                return Ok(None);
            }
        })?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.SheepHerder$21"
    }
}
