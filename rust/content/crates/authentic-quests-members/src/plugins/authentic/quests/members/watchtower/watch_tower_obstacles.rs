// Translated from fastrsc/content/plugins/authentic/quests/members/watchtower/WatchTowerObstacles.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::lowestnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::open_chest;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct WatchTowerObstacles {
    me: Weak<WatchTowerObstacles>,
}
impl WatchTowerObstacles {
    /// OBJECT IDs
    pub const TOWER_FIRST_FLOOR_LADDER: i32 = 659;
    pub const COMPLETED_QUEST_LADDER: i32 = 1017;
    pub const TOWER_SECOND_FLOOR_LADDER: i32 = 1021;
    pub const WATCHTOWER_LEVER: i32 = 1014;
    pub const WATCHTOWER_LEVER_DOWNPOSITION: i32 = 1015;
    pub const WRONG_BUSHES: &'static [i32] = &[960];
    pub const CORRECT_BUSHES: &'static [i32] = &[993, 961, 992, 991, 990];
    pub const TELEPORT_CAVES: &'static [i32] = &[970, 972, 950, 971, 949, 975];
    pub const CAVE_EXITS: &'static [i32] = &[188, 189, 190, 191, 187, 192];
    pub const TUNNEL_CAVE: i32 = 998;
    pub const TOBAN_CHEST_OPEN: i32 = 979;
    pub const TOBAN_CHEST_CLOSED: i32 = 978;
    pub const ISLAND_LADDER: i32 = 997;
    pub const BATTLEMENT: i32 = 201;
    pub const SOUTH_WEST_BATTLEMENT: i32 = 195;
    pub const WRONG_STEAL_COUNTER: i32 = 973;
    pub const OGRE_CAVE_ENCLAVE: i32 = 955;
    pub const ROCK_CAKE_COUNTER: i32 = 999;
    pub const ROCK_CAKE_COUNTER_EMPTY: i32 = 1034;
    pub const CHEST_WEST: i32 = 1003;
    pub const ROCK_OVER: i32 = 995;
    pub const ROCK_BACK: i32 = 996;
    pub const CHEST_EAST: i32 = 1001;
    pub const DARK_PLACE_ROCKS: i32 = 1007;
    pub const DARK_PLACE_TELEPORT_ROCK: i32 = 1008;
    pub const YANILLE_HOLE: i32 = 968;
    pub const SKAVID_HOLE: i32 = 969;
    pub const OGRE_ENCLAVE_EXIT: i32 = 1024;
    pub fn new(cx: &Cx) -> Result<Rc<WatchTowerObstacles>> {
        Ok(Rc::new_cyclic(|me| WatchTowerObstacles { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WatchTowerObstacles> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn randomized_chest(&self, cx: &Cx, player: Player, o: GameObject) -> Result<()> {
        player.message(cx, Some("You open the chest"))?;
        open_chest(cx, Some(o), 2500, 1002)?;
        let random_chest_reward: Arr<i32> = arr![
            NpcId::POISON_SCORPION.id(),
            NpcId::POISON_SPIDER.id(),
            NpcId::CHAOS_DWARF.id(),
            NpcId::RAT_LVL8.id(),
            ItemId::ROTTEN_APPLES.id(),
            ItemId::BONES.id(),
            ItemId::EMERALD.id(),
            ItemId::BURNT_PIKE.id(),
        ];
        let choosen_reward: i32 = (data_conversions::random_double(cx)? * (random_chest_reward.len() as f64)) as i32;
        if choosen_reward == 0 {
            say(cx, Some(player), None, &["Hey! a scorpion is in here!"]).await?;
            let scorp: Option<Npc> = addnpc(
                cx,
                player.get_world(cx)?,
                NpcId::POISON_SCORPION.id(),
                o.get_x(cx)? - 1,
                o.get_y(cx)?,
                60000 * 5,
            )?;
            nn(&scorp)?.start_combat(cx, Some(player.into()))?;
        } else if choosen_reward == 1 {
            say(cx, Some(player), None, &["Oh no, not one of these spider things!"]).await?;
            let spider: Option<Npc> = addnpc(
                cx,
                player.get_world(cx)?,
                NpcId::POISON_SPIDER.id(),
                o.get_x(cx)? - 1,
                o.get_y(cx)?,
                60000 * 5,
            )?;
            nn(&spider)?.start_combat(cx, Some(player.into()))?;
        } else if choosen_reward == 2 {
            say(cx, Some(player), None, &["How on earth did this dwarf get in here ?"]).await?;
            let dwarf: Option<Npc> =
                addnpc(cx, player.get_world(cx)?, NpcId::CHAOS_DWARF.id(), o.get_x(cx)? - 1, o.get_y(cx)?, 60000 * 5)?;
            nn(&dwarf)?.start_combat(cx, Some(player.into()))?;
        } else if choosen_reward == 3 {
            say(cx, Some(player), None, &["Ugh! a dirty rat!"]).await?;
            addnpc(cx, player.get_world(cx)?, NpcId::RAT_LVL8.id(), o.get_x(cx)? - 1, o.get_y(cx)?, 60000 * 5)?;
        } else if choosen_reward == 4 {
            say(cx, Some(player), None, &["Oh dear, I bet these apples taste disgusting"]).await?;
            give(cx, Some(player), ItemId::ROTTEN_APPLES.id(), 1)?;
        } else if choosen_reward == 5 {
            say(cx, Some(player), None, &["Oh great, some bones!"]).await?;
            give(cx, Some(player), ItemId::BONES.id(), 1)?;
        } else if choosen_reward == 6 {
            say(cx, Some(player), None, &["Wow, look at the size of this emerald!"]).await?;
            give(cx, Some(player), ItemId::EMERALD.id(), 1)?;
        } else if choosen_reward == 7 {
            say(cx, Some(player), None, &["Burnt fish - why did I bother ?"]).await?;
            give(cx, Some(player), ItemId::BURNT_PIKE.id(), 1)?;
        }
        player.message(cx, Some("The chest snaps shut"))?;
        Ok(())
    }
    pub fn coord_modifier(cx: &Cx, player: Player, up: bool, object: GameObject) -> Result<Arr<i32>> {
        if nn(&object.get_game_object_def(cx)?)?.get_height(cx)? <= 1 {
            return Ok(arr![player.get_x(cx)?, formulae::get_new_y(cx, player.get_y(cx)?, up)?,]);
        }
        let coords: Arr<i32> = arr![object.get_x(cx)?, formulae::get_new_y(cx, object.get_y(cx)?, up)?,];
        match object.get_direction(cx)? {
            0 => {
                coords.set(
                    1,
                    coords.get(1)? - (if up { -nn(&object.get_game_object_def(cx)?)?.get_height(cx)? } else { 1 }),
                )?;
            }
            2 => {
                coords.set(
                    0,
                    coords.get(0)? - (if up { -nn(&object.get_game_object_def(cx)?)?.get_height(cx)? } else { 1 }),
                )?;
            }
            4 => {
                coords.set(
                    1,
                    coords.get(1)? + (if up { -1 } else { nn(&object.get_game_object_def(cx)?)?.get_height(cx)? }),
                )?;
            }
            6 => {
                coords.set(
                    0,
                    coords.get(0)? + (if up { -1 } else { nn(&object.get_game_object_def(cx)?)?.get_height(cx)? }),
                )?;
            }
            _ => {}
        }
        return Ok(coords.clone());
    }
    pub async fn cake_check_guard(&self, cx: &Cx, player: Player, ogre_guard: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), ogre_guard, &["Stop creature!... Oh its you", "Well what have you got for us then ?"])
            .await?;
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROCK_CAKE.id(), Some(false))? {
            say(cx, Some(player), ogre_guard, &["How about this ?"]).await?;
            player.message(cx, Some("You give the guard a rock cake"))?;
            // The rock cake may be gone by the end of the line, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROCK_CAKE.id())?))? == ((-1) as i64)
            {
                return Ok(());
            }
            npcsay(
                cx,
                Some(player),
                ogre_guard,
                &["Well well, looks at this", "My favourite, rock cake!", "Okay we will let it through"],
            )
            .await?;
            player.teleport(cx, 663, 812)?;
            player.message(cx, Some("You climb over the battlement"))?;
            player.get_cache(cx)?.remove(cx, Some("get_ogre_gift"))?;
            player.get_cache(cx)?.store(cx, Some("has_ogre_gift"), true)?;
        } else {
            say(cx, Some(player), ogre_guard, &["I didn't bring anything"]).await?;
            npcsay(cx, Some(player), ogre_guard, &["Didn't bring anything!", "In that case shove off!"]).await?;
            player.message(cx, Some("The guard pushes you out of the city"))?;
            player.teleport(cx, 635, 774)?;
        }
        Ok(())
    }
}
impl OpBoundTrigger for WatchTowerObstacles {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == WatchTowerObstacles::BATTLEMENT)
            || (obj.get_id(cx)? == WatchTowerObstacles::SOUTH_WEST_BATTLEMENT))
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(WatchTowerObstacles::CAVE_EXITS)))?);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(WatchTowerObstacles::CAVE_EXITS)))? {
                // 6 WEBS!!
                if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CAVE_EXITS).get(0)? {
                    player.teleport(cx, 648, 769)?;
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CAVE_EXITS).get(1)? {
                    player.teleport(cx, 638, 777)?;
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CAVE_EXITS).get(2)? {
                    player.teleport(cx, 629, 777)?;
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CAVE_EXITS).get(3)? {
                    player.teleport(cx, 631, 789)?;
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CAVE_EXITS).get(4)? {
                    player.teleport(cx, 624, 807)?;
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CAVE_EXITS).get(5)? {
                    player.teleport(cx, 645, 812)?;
                }
            } else if obj.get_id(cx)? == WatchTowerObstacles::BATTLEMENT {
                say(
                    cx,
                    Some(player),
                    None,
                    &[
                        "What's this ?",
                        "The bridge is out - i'll need to find another way in",
                        "I can see a ladder up there coming out of a hole",
                        "Maybe I should check out some of these tunnels around here...",
                    ],
                )
                .await?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::SOUTH_WEST_BATTLEMENT {
                let ogre_guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::OGRE_GUARD_BATTLEMENT.id(), 5)?;
                if player.get_x(cx)? <= 664 {
                    player.teleport(cx, player.get_x(cx)? + 1, player.get_y(cx)?)?;
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("has_ogre_gift"))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                            == (-1))
                    {
                        if ogre_guard.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                ogre_guard,
                                &["It's that creature again", "This time we will let it go..."],
                            )
                            .await?;
                        }
                        player.teleport(cx, player.get_x(cx)? - 1, player.get_y(cx)?)?;
                        player.message(cx, Some("You climb over the battlement"))?;
                    } else if player.get_cache(cx)?.has_key(cx, Some("get_ogre_gift"))? {
                        if ogre_guard.is_some() {
                            self.cake_check_guard(cx, player, ogre_guard).await?;
                        }
                    } else {
                        if ogre_guard.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                ogre_guard,
                                &["Oi! where do you think you are going ?", "You are for the cooking pot!"],
                            )
                            .await?;
                            let menu: i32 = multi(
                                cx,
                                player,
                                ogre_guard,
                                &["But I am a friend to ogres...", "Not if I can help it"],
                            )
                            .await?;
                            if menu == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    ogre_guard,
                                    &["Prove it to us with a gift", "Get us something from the market"],
                                )
                                .await?;
                                say(cx, Some(player), ogre_guard, &["Like what ?"]).await?;
                                npcsay(cx, Some(player), ogre_guard, &["Surprise us..."]).await?;
                                player.get_cache(cx)?.store(cx, Some("get_ogre_gift"), true)?;
                            } else if menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    ogre_guard,
                                    &[
                                        "You can help by being tonight's dinner...",
                                        "Or you can go away, now what shall it be ?",
                                    ],
                                )
                                .await?;
                                let sub_menu: i32 = multi(
                                    cx,
                                    player,
                                    ogre_guard,
                                    &["Okay, okay i'm going", "I tire of ogres, prepare to die!"],
                                )
                                .await?;
                                if sub_menu == 0 {
                                    npcsay(cx, Some(player), ogre_guard, &["back to whence you came"]).await?;
                                    player.teleport(cx, 635, 774)?;
                                } else if sub_menu == 1 {
                                    npcsay(cx, Some(player), ogre_guard, &["Grrrrr!"]).await?;
                                    nn(&ogre_guard)?.start_combat(cx, Some(player.into()))?;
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
impl OpLocTrigger for WatchTowerObstacles {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((((((((((((obj.get_id(cx)? == WatchTowerObstacles::TOWER_FIRST_FLOOR_LADDER)
            || (obj.get_id(cx)? == WatchTowerObstacles::COMPLETED_QUEST_LADDER))
            || (obj.get_id(cx)? == WatchTowerObstacles::TOWER_SECOND_FLOOR_LADDER))
            || ((obj.get_id(cx)? == WatchTowerObstacles::WATCHTOWER_LEVER)
                || (obj.get_id(cx)? == WatchTowerObstacles::WATCHTOWER_LEVER_DOWNPOSITION)))
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(WatchTowerObstacles::WRONG_BUSHES)))?)
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(WatchTowerObstacles::CORRECT_BUSHES)))?)
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(WatchTowerObstacles::TELEPORT_CAVES)))?)
            || (((obj.get_id(cx)? == WatchTowerObstacles::TUNNEL_CAVE)
                || (obj.get_id(cx)? == WatchTowerObstacles::TOBAN_CHEST_CLOSED))
                || (obj.get_id(cx)? == WatchTowerObstacles::ISLAND_LADDER)))
            || ((((obj.get_id(cx)? == WatchTowerObstacles::WRONG_STEAL_COUNTER)
                || (obj.get_id(cx)? == WatchTowerObstacles::OGRE_CAVE_ENCLAVE))
                || (obj.get_id(cx)? == WatchTowerObstacles::ROCK_CAKE_COUNTER))
                || (obj.get_id(cx)? == WatchTowerObstacles::ROCK_CAKE_COUNTER_EMPTY)))
            || ((obj.get_id(cx)? == WatchTowerObstacles::CHEST_WEST)
                || (obj.get_id(cx)? == WatchTowerObstacles::CHEST_EAST)))
            || ((obj.get_id(cx)? == WatchTowerObstacles::ROCK_OVER)
                || (obj.get_id(cx)? == WatchTowerObstacles::ROCK_BACK)))
            || ((obj.get_id(cx)? == WatchTowerObstacles::DARK_PLACE_ROCKS)
                || (obj.get_id(cx)? == WatchTowerObstacles::DARK_PLACE_TELEPORT_ROCK)))
            || ((obj.get_id(cx)? == WatchTowerObstacles::YANILLE_HOLE)
                || (obj.get_id(cx)? == WatchTowerObstacles::SKAVID_HOLE)))
            || (obj.get_id(cx)? == WatchTowerObstacles::OGRE_ENCLAVE_EXIT));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == WatchTowerObstacles::COMPLETED_QUEST_LADDER {
                player.teleport(cx, 636, 1684)?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::TOWER_SECOND_FLOOR_LADDER {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1) {
                    player.teleport(cx, 492, 3524)?;
                } else {
                    player.teleport(cx, 636, 2628)?;
                }
            } else if obj.get_id(cx)? == WatchTowerObstacles::TOWER_FIRST_FLOOR_LADDER {
                // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 7 tiles, as the
                // recordings show.
                let t_guard: Option<Npc> = lowestnearvisnpc(cx, player, NpcId::TOWER_GUARD.id(), 7)?;
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? {
                    0 => {
                        if t_guard.is_some() {
                            npcsay(cx, Some(player), t_guard, &["You can't go up there", "That's private that is"])
                                .await?;
                        }
                    }
                    1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | -1 => {
                        if t_guard.is_some() {
                            npcsay(cx, Some(player), t_guard, &["It is the wizards helping hand", "Let 'em up"])
                                .await?;
                        }
                        let coords: Arr<i32> = WatchTowerObstacles::coord_modifier(cx, player, true, obj)?;
                        player.teleport_i32_i32_bool(cx, coords.get(0)?, coords.get(1)?, false)?;
                    }
                    _ => {}
                }
            } else if obj.get_id(cx)? == WatchTowerObstacles::OGRE_ENCLAVE_EXIT {
                player.teleport(cx, 662, 788)?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::WATCHTOWER_LEVER_DOWNPOSITION {
                player.message(cx, Some("The lever is stuck in the down position"))?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::WATCHTOWER_LEVER {
                changeloc_game_object_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_location(cx)?,
                        WatchTowerObstacles::WATCHTOWER_LEVER_DOWNPOSITION,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                addloc(cx, obj.get_world(cx)?, obj.get_loc(cx)?, nn(&config(cx)?)?.scaled_game_ms(cx, 2000)? as i32)?;
                player.message(cx, Some("You pull the lever"))?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 10 {
                    player.message(cx, Some("The magic forcefield activates"))?;
                    player.teleport(cx, 492, 3521)?;
                    // The crystals may have been banked since they were shown, a deliberate deviation (design §2, U179).
                    if (((!ifheld(cx, player, ItemId::POWERING_CRYSTAL1.id(), 1)?)
                        || (!ifheld(cx, player, ItemId::POWERING_CRYSTAL2.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::POWERING_CRYSTAL3.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::POWERING_CRYSTAL4.id(), 1)?)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::POWERING_CRYSTAL1.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::POWERING_CRYSTAL2.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::POWERING_CRYSTAL3.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::POWERING_CRYSTAL4.id())?))?;
                    let wizard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WATCHTOWER_WIZARD.id(), 6)?;
                    if wizard.is_some() {
                        let reward: Option<Rc<QuestReward>> =
                            cx.statics::<QuestStatics>()?.watchtower.get().reward(cx)?;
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
                        npcsay(
                            cx,
                            Some(player),
                            wizard,
                            &[
                                "Marvellous! it works!",
                                "The town will now be safe",
                                "Your help was invaluable",
                                "Take this payment as a token of my gratitude...",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The wizard gives you 5000 pieces of gold"))?;
                        give(cx, Some(player), ItemId::COINS.id(), 5000)?;
                        npcsay(cx, Some(player), wizard, &["Also, let me improve your magic level for you"]).await?;
                        player.message(cx, Some("The wizard lays his hands on you..."))?;
                        player.message(cx, Some("You feel magic power increasing"))?;
                        npcsay(cx, Some(player), wizard, &["Here is a special item for you..."]).await?;
                        give(cx, Some(player), ItemId::SPELL_SCROLL.id(), 1)?;
                        npcsay(
                            cx,
                            Some(player),
                            wizard,
                            &[
                                "It's a new spell",
                                "Read the scroll and you will be able",
                                "To teleport yourself to here magically...",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("Congratulations, you have finished the watchtower quest"))?;
                        player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER).await?;
                    /* TODO REMOVE ALL CACHES AND USE QUEST -1 */
                    } else {
                        player
                            .message(cx, Some("Seems like the wizards were busy, please go back and complete again"))?;
                    }
                } else {
                    player.message(cx, Some("It had no effect"))?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(WatchTowerObstacles::WRONG_BUSHES)))? {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 0 {
                    say(cx, Some(player), None, &["I am not sure why I am searching this bush..."]).await?;
                    return Ok(());
                }
                say(cx, Some(player), None, &["Hmmm, nothing here"]).await?;
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(WatchTowerObstacles::CORRECT_BUSHES)))? {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 0 {
                    say(cx, Some(player), None, &["I am not sure why I am searching this bush..."]).await?;
                    return Ok(());
                }
                if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CORRECT_BUSHES).get(0)? {
                    say(cx, Some(player), None, &["Here's Some armour, it could be evidence..."]).await?;
                    give(cx, Some(player), ItemId::ARMOUR.id(), 1)?;
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CORRECT_BUSHES).get(1)? {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FINGERNAILS.id(), None)? {
                        say(
                            cx,
                            Some(player),
                            None,
                            &[
                                "What's this ?",
                                "Disgusting! some fingernails",
                                "They may be a clue though... I'd better take them",
                            ],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::FINGERNAILS.id(), 1)?;
                    } else {
                        say(cx, Some(player), None, &["I have already searched this place"]).await?;
                    }
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CORRECT_BUSHES).get(2)? {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WATCH_TOWER_EYE_PATCH.id(), None)? {
                        say(cx, Some(player), None, &["I've found an eyepatch, I better show this to the wizards"])
                            .await?;
                        give(cx, Some(player), ItemId::WATCH_TOWER_EYE_PATCH.id(), 1)?;
                    } else {
                        say(cx, Some(player), None, &["I have already searched this place"]).await?;
                    }
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CORRECT_BUSHES).get(3)? {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROBE.id(), None)? {
                        say(cx, Some(player), None, &["Aha! a robe"]).await?;
                        give(cx, Some(player), ItemId::ROBE.id(), 1)?;
                        say(cx, Some(player), None, &["This could be a clue..."]).await?;
                    } else {
                        say(cx, Some(player), None, &["I have already searched this place"]).await?;
                    }
                } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::CORRECT_BUSHES).get(4)? {
                    say(cx, Some(player), None, &["Aha a dagger"]).await?;
                    give(cx, Some(player), ItemId::DAGGER.id(), 1)?;
                    say(cx, Some(player), None, &["I wonder if this is evidence..."]).await?;
                }
            } else if in_array(cx, obj.get_id(cx)?, Some(Arr::of(WatchTowerObstacles::TELEPORT_CAVES)))? {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SKAVID_MAP.id(), Some(false))? {
                    //a light source
                    if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_CANDLE.id(), Some(false))?
                        || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::LIT_BLACK_CANDLE.id(),
                            Some(false),
                        )?)
                        || player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_TORCH.id(), Some(false))?
                    {
                        player.message(cx, Some("You enter the cave"))?;
                        if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(0)? {
                            player.teleport(cx, 650, 3555)?;
                        } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(1)? {
                            player.teleport(cx, 626, 3564)?;
                        } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(2)? {
                            player.teleport(cx, 627, 3591)?;
                        } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(3)? {
                            player.teleport(cx, 638, 3564)?;
                        } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(4)? {
                            player.teleport(cx, 629, 3574)?;
                        } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(5)? {
                            player.teleport(cx, 647, 3596)?;
                        }
                    } else {
                        player.teleport(cx, 629, 3558)?;
                        say(
                            cx,
                            Some(player),
                            None,
                            &[
                                "Oh my! It's dark!",
                                "All I can see are lots of rocks on the floor",
                                "I suppose I better search them for a way out",
                            ],
                        )
                        .await?;
                    }
                } else {
                    player.message(cx, Some("There's no way I can find my way through without a map of some kind"))?;
                    if (obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(0)?)
                        || (obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(4)?)
                    {
                        player.teleport(cx, 629, 777)?;
                    } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(1)? {
                        player.teleport(cx, 624, 807)?;
                    } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(2)? {
                        player.teleport(cx, 648, 769)?;
                    } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(3)? {
                        player.teleport(cx, 631, 789)?;
                    } else if obj.get_id(cx)? == Arr::of(WatchTowerObstacles::TELEPORT_CAVES).get(5)? {
                        player.teleport(cx, 638, 777)?;
                    }
                }
            } else if obj.get_id(cx)? == WatchTowerObstacles::TUNNEL_CAVE {
                player.message(cx, Some("You enter the cave"))?;
                player.teleport(cx, 605, 803)?;
                say(cx, Some(player), None, &["Wow! that tunnel went a long way"]).await?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::TOBAN_CHEST_CLOSED {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KEY.id(), Some(false))? {
                    player.message(cx, Some("You use the key Og gave you"))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KEY.id())?))?;
                    open_chest(cx, Some(obj), 2000, WatchTowerObstacles::TOBAN_CHEST_OPEN)?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STOLEN_GOLD.id(), None)? {
                        mes(cx, &["You have already got the stolen gold"])?;
                        delay(cx, 3).await?;
                    } else {
                        player.message(cx, Some("You find a stash of gold inside"))?;
                        mes(cx, &["You take the gold"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::STOLEN_GOLD.id(), 1)?;
                    }
                    player.message(cx, Some("The chest springs shut"))?;
                } else {
                    player.message(cx, Some("The chest is locked"))?;
                    say(cx, Some(player), None, &["I think I need a key of some sort..."]).await?;
                }
            } else if obj.get_id(cx)? == WatchTowerObstacles::ISLAND_LADDER {
                player.message(cx, Some("You climb down the ladder"))?;
                player.teleport(cx, 669, 826)?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::WRONG_STEAL_COUNTER {
                player.message(cx, Some("You find nothing to steal"))?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::OGRE_CAVE_ENCLAVE {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1))
                    && (!nn(&config(cx)?)?.locked_post_quest_regions_accessible(cx)?)
                {
                    player.message(cx, Some("The ogres have blocked this entrance now"))?;
                    return Ok(());
                }
                let ogre_guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::OGRE_GUARD_CAVE_ENTRANCE.id(), 5)?;
                if ogre_guard.is_some() {
                    npcsay(cx, Some(player), ogre_guard, &["No you don't!"]).await?;
                    nn(&ogre_guard)?.start_combat(cx, Some(player.into()))?;
                } else {
                    // player must use nightshade on ogre
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            } else if obj.get_id(cx)? == WatchTowerObstacles::ROCK_CAKE_COUNTER {
                let ogre_trader: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::OGRE_TRADER_ROCKCAKE.id(), 5)?;
                if ogre_trader.is_some() {
                    npcsay(cx, Some(player), ogre_trader, &["Grr! get your hands off those cakes"]).await?;
                    nn(&ogre_trader)?.start_combat(cx, Some(player.into()))?;
                } else {
                    if get_current_level(cx, Some(player), skill::thieving(cx)?.id(cx)?)? < 15 {
                        player.message(cx, Some("You need a thieving level of 15 to steal from this stall"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You cautiously grab a cake from the stall"))?;
                    give(cx, Some(player), ItemId::ROCK_CAKE.id(), 1)?;
                    player.inc_exp(cx, skill::thieving(cx)?.id(cx)?, 64, true)?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            WatchTowerObstacles::ROCK_CAKE_COUNTER_EMPTY,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    addloc(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 5000)? as i32,
                    )?;
                }
            } else if obj.get_id(cx)? == WatchTowerObstacles::ROCK_CAKE_COUNTER_EMPTY {
                player.message(cx, Some("The stall is empty at the moment"))?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::CHEST_WEST {
                self.randomized_chest(cx, player, obj).await?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::CHEST_EAST {
                player.message(cx, Some("You open the chest"))?;
                open_chest(cx, Some(obj), 2000, 1002)?;
                player.message(cx, Some("Ahh! there is a poison spider inside"))?;
                player.message(cx, Some("Someone's idea of a joke..."))?;
                let spider: Option<Npc> = addnpc(
                    cx,
                    player.get_world(cx)?,
                    NpcId::POISON_SPIDER.id(),
                    obj.get_x(cx)?,
                    obj.get_y(cx)? + 1,
                    60000 * 5,
                )?;
                nn(&spider)?.start_combat(cx, Some(player.into()))?;
                delay(cx, 3).await?;
                player.message(cx, Some("The chest snaps shut"))?;
            } else if (obj.get_id(cx)? == WatchTowerObstacles::ROCK_OVER)
                || (obj.get_id(cx)? == WatchTowerObstacles::ROCK_BACK)
            {
                if fastrsc_java::string::equals_ignore_case(&command, "look at") {
                    player.message(cx, Some("The bridge has collapsed"))?;
                    player.message(cx, Some("It seems this rock is placed here to jump from"))?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "jump over") {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 30 {
                        player.message(cx, Some("You need agility level of 30 to attempt this jump"))?;
                        return Ok(());
                    }
                    if obj.get_id(cx)? == WatchTowerObstacles::ROCK_BACK {
                        player.teleport(cx, 646, 805)?;
                        say(cx, Some(player), None, &["I'm glad that was easier on the way back!"]).await?;
                    } else {
                        // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 4 tiles, as the
                        // recordings show.
                        let ogre_guard: Option<Npc> = lowestnearvisnpc(cx, player, NpcId::OGRE_GUARD_BRIDGE.id(), 4)?;
                        if ogre_guard.is_some() {
                            npcsay(
                                cx,
                                Some(player),
                                ogre_guard,
                                &[
                                    "Oi! Little thing, if you want to cross here",
                                    "You can pay me first - 20 gold pieces!",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), ogre_guard, &["20 gold pieces to jump off a bridge!!?"]).await?;
                            npcsay(cx, Some(player), ogre_guard, &["That's what I said, like it or lump it"]).await?;
                            let menu: i32 =
                                multi(cx, player, ogre_guard, &["Okay i'll pay it", "Forget it, i'm not paying"])
                                    .await?;
                            if menu == 0 {
                                npcsay(cx, Some(player), ogre_guard, &["A wise choice little thing"]).await?;
                                if !ifheld(cx, player, ItemId::COINS.id(), 20)? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        ogre_guard,
                                        &["And where is your money ? Grrrr!", "Do you want to get hurt or something ?"],
                                    )
                                    .await?;
                                } else {
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?;
                                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                                        if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                                            && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                                        {
                                            player.message(cx, Some("You are too tired to attempt this jump"))?;
                                            return Ok(());
                                        }
                                    }
                                    player.message(cx, Some("You daringly jump across the chasm"))?;
                                    player.teleport(cx, 647, 799)?;
                                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                                    say(cx, Some(player), None, &["Phew! I just made it"]).await?;
                                }
                            } else if menu == 1 {
                                npcsay(cx, Some(player), ogre_guard, &["In that case you're not crossing"]).await?;
                                player.message(cx, Some("The guard blocks your path"))?;
                            }
                        } else {
                            if nn(&config(cx)?)?.want_fatigue(cx)? {
                                if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                                    && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                                {
                                    player.message(cx, Some("You are too tired to attempt this jump"))?;
                                    return Ok(());
                                }
                            }
                            player.message(cx, Some("You daringly jump across the chasm"))?;
                            player.teleport(cx, 647, 799)?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                            say(cx, Some(player), None, &["Phew! I just made it"]).await?;
                        }
                    }
                }
            } else if obj.get_id(cx)? == WatchTowerObstacles::DARK_PLACE_ROCKS {
                player.message(cx, Some("You search the rock"))?;
                player.message(cx, Some("There's nothing here"))?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::DARK_PLACE_TELEPORT_ROCK {
                player.message(cx, Some("You search the rock"))?;
                player.message(cx, Some("You uncover a tunnel entrance"))?;
                player.teleport(cx, 638, 776)?;
                say(cx, Some(player), None, &["Phew! At last i'm out...", "Next time I will take some light!"]).await?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::YANILLE_HOLE {
                say(cx, Some(player), None, &["I can't get through this way", "This hole must lead to somewhere..."])
                    .await?;
            } else if obj.get_id(cx)? == WatchTowerObstacles::SKAVID_HOLE {
                if nn(&config(cx)?)?.want_fatigue(cx)? {
                    if ((nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 2)
                        && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?))
                        || ((nn(&config(cx)?)?.stop_skilling_fatigued(cx)? == 1)
                            && ((player.get_fatigue(cx)? as f64) >= (0.95 * (player.max_fatigue(cx)? as f64))))
                    {
                        player.message(cx, Some("You are too tired to enter this tunnel"))?;
                        return Ok(());
                    }
                }
                player.player_server_message(cx, MessageType::QUEST, Some("You enter the tunnel"))?;
                player.message(cx, Some("So that's how the skavids are getting into yanille!"))?;
                player.teleport(cx, 609, 742)?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for WatchTowerObstacles {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::OGRE_GUARD_BATTLEMENT.id() {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::OGRE_RELIC => {
                        npcsay(cx, Some(player), Some(npc), &["It's a relic, what of it ?"]).await?;
                        say(cx, Some(player), Some(npc), &["Ow!"]).await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("The guard gives you a smack around the head"),
                        )?;
                        npcsay(cx, Some(player), Some(npc), &["Bring me something good next time!"]).await?;
                    }
                    ItemId::ROCK_CAKE => {
                        let ogre_guard: Option<Npc> =
                            ifnearvisnpc(cx, Some(player), NpcId::OGRE_GUARD_BATTLEMENT.id(), 5)?;
                        if player.get_cache(cx)?.has_key(cx, Some("get_ogre_gift"))? {
                            self.cake_check_guard(cx, player, ogre_guard).await?;
                        } else {
                            say(cx, Some(player), Some(npc), &["Why am I giving this cake to this ogre ???"]).await?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::OGRE_GUARD_BATTLEMENT.id()) && (!item.get_noted(cx)?));
    }
}
