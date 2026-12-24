// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestWallObjects.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::legendsquest::npcs::legends_quest_ungadulu::LegendsQuestUngadulu;
use crate::plugins::authentic::quests::members::shilovillage::shilo_village_utils::ShiloVillageUtils;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::addobject;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_wall_move_player;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestWallObjects {
    me: Weak<LegendsQuestWallObjects>,
}
impl LegendsQuestWallObjects {
    pub const FLAME_WALL: i32 = 210;
    pub const RUT: i32 = 206;
    pub const ANCIENT_WALL: i32 = 212;
    pub const RUINED_WALL: i32 = 211;
    /// Right click options
    pub const TOUCH: i32 = 0;
    pub const INVESTIGATE: i32 = 1;
    pub const USE_: i32 = 0;
    pub const SEARCH: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestWallObjects>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestWallObjects { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestWallObjects> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn ancient_door_walk_through(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        mes(cx, &["You see a small door outline starting to form in the wall."])?;
        delay(cx, 2).await?;
        mes(cx, &["And then a well formed door handle emerges, suddenly the door cracks open."])?;
        delay(cx, 2).await?;
        player.message(cx, Some("Would you like to go through?"))?;
        let go_through: i32 = multi_player_strs(cx, player, &["Yes, I'll go through.", "No, I'll stay here."]).await?;
        if go_through == 0 {
            mes(cx, &["You walk into the darkness of the magical doorway."])?;
            delay(cx, 2).await?;
            mes(cx, &["You walk for a short way before pushing open another door."])?;
            delay(cx, 2).await?;
            if (obj.get_x(cx)? == 464) && (obj.get_y(cx)? == 3721) {
                player.message(cx, Some("You appear in a large cavern like room filled with pools of water."))?;
                player.teleport(cx, 467, 3724)?;
            } else {
                mes(cx, &["You appear in a small walled cavern "])?;
                delay(cx, 2).await?;
                player.message(cx, Some("There seems to be an exit to the south east."))?;
                player.teleport(cx, 463, 3720)?;
            }
        } else if go_through == 1 {
            player.message(cx, Some("You decide to stay where you are."))?;
        }
        Ok(())
    }
    pub fn runes_fail(&self, cx: &Cx, player: Player, item: Item) -> Result<()> {
        player.message(cx, Some("The rune stone burns red hot in your hand, you drop it to the floor."))?;
        player.damage(cx, data_conversions::random(cx, 1, 5)?)?;
        // The rune may be gone after the burn, a deliberate deviation (design §2, U179).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))? == ((-1) as i64) {
            return Ok(());
        }
        addobject(cx, item.get_catalog_id(cx)?, 1, player.get_x(cx)?, player.get_y(cx)?, player)?;
        Ok(())
    }
}
impl OpBoundTrigger for LegendsQuestWallObjects {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(LegendsQuestWallObjects::FLAME_WALL),
                Obj::from(LegendsQuestWallObjects::RUT),
                Obj::from(LegendsQuestWallObjects::ANCIENT_WALL),
                Obj::from(LegendsQuestWallObjects::RUINED_WALL),
            ],
        )?);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == LegendsQuestWallObjects::ANCIENT_WALL {
                if click == LegendsQuestWallObjects::USE_ {
                    if (player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                        && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 5))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                            == (-1))
                    {
                        mes(cx, &["You walk into the darkness of the magical doorway."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["You walk for a short way before pushing open another door."])?;
                        delay(cx, 2).await?;
                        if (obj.get_x(cx)? == 464) && (obj.get_y(cx)? == 3721) {
                            player.message(
                                cx,
                                Some("You appear in a large cavern like room filled with pools of water."),
                            )?;
                            player.teleport(cx, 467, 3724)?;
                        } else {
                            mes(cx, &["You appear in a small walled cavern "])?;
                            delay(cx, 2).await?;
                            player.message(cx, Some("There seems to be an exit to the south east."))?;
                            player.teleport(cx, 463, 3720)?;
                        }
                    } else {
                        mes(cx, &["You see no way to use that..."])?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("Perhaps you should search it?"))?;
                    }
                } else if click == LegendsQuestWallObjects::SEARCH {
                    mes(cx, &["You search the wall..."])?;
                    delay(cx, 2).await?;
                    if (player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                        && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 5))
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                            == (-1))
                    {
                        mes(cx, &["You find the word 'SMELL' marked on the wall."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["The outline of a door appears on the wall."])?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("What would you like to do?."))?;
                        let option: i32 = multi_player_strs(
                            cx,
                            player,
                            &["Read the message on the wall.", "Investigate the outline of the door."],
                        )
                        .await?;
                        if option == 0 {
                            action_sender::send_box(
                                cx,
                                Some(player),
                                "Place the five in order to pass % %or your life will dwindle until the last% %All five are stones of magical power% %Place them wrong and your fate will sour% %First is of the spirit of man or beast% %Second is the place where thoughts are born% %Third is the soil from which good things grow% %Four and five are the rules all men should know% %All put together make the word of a basic sense% %And from perspective help make maps from indifference.",
                                true,
                            )?;
                        } else if option == 1 {
                            self.ancient_door_walk_through(cx, player, obj).await?;
                        }
                    } else {
                        mes(cx, &["You find five slightly round depressions and some strange markings.."])?;
                        delay(cx, 2).await?;
                        mes(
                            cx,
                            &["There is a lot of dirt and mould growing over the markings, but you clear it out."],
                        )?;
                        delay(cx, 2).await?;
                        mes(cx, &["After a while you manage to see that it is some form of message."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["Would you like to read it."])?;
                        delay(cx, 2).await?;
                        let menu: i32 =
                            multi_player_strs(cx, player, &["Yes, I'll read it.", "No, I won't read it."]).await?;
                        if menu == 0 {
                            action_sender::send_box(
                                cx,
                                Some(player),
                                "Place the five in order to pass % %or your life will dwindle until the last% %All five are stones of magical power% %Place them wrong and your fate will sour% %First is of the spirit of man or beast% %Second is the place where thoughts are born% %Third is the soil from which good things grow% %Four and five are the rules all men should know% %All put together make the word of a basic sense% %And from perspective help make maps from indifference.",
                                true,
                            )?;
                        } else if menu == 1 {
                            player.message(cx, Some("You decide against reading the message."))?;
                        }
                    }
                }
            } else if obj.get_id(cx)? == LegendsQuestWallObjects::RUINED_WALL {
                if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 50 {
                    player.message(cx, Some("You need an agility level of 50 to jump this wall"))?;
                    return Ok(());
                }
                mes(cx, &["You take a run at the wall..."])?;
                delay(cx, 2).await?;
                if ShiloVillageUtils::succeed(cx, player, 50)? {
                    mes(cx, &["You take a good run up and sail majestically over the wall."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You land perfectly and stand ready for action."])?;
                    delay(cx, 2).await?;
                } else {
                    mes(cx, &["You fail to jump the wall properly and clip the wall with your leg."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You're spun around mid air and hit the floor heavily."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["The fall knocks the wind out of you."])?;
                    delay(cx, 2).await?;
                    player.damage(cx, 6)?;
                    say(cx, Some(player), None, &["Ughhh!"]).await?;
                }
                if player.get_y(cx)? >= 3729 {
                    player.teleport(cx, 457, 3727)?;
                } else {
                    player.teleport(cx, 455, 3729)?;
                }
            } else if obj.get_id(cx)? == LegendsQuestWallObjects::FLAME_WALL {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAGICAL_FIRE_PASS.id(), Some(false))? {
                    do_wall_move_player(cx, obj, player, 210, nn(&config(cx)?)?.game_tick(cx)? * 8, false)?;
                    player.message(cx, Some("You feel completely fine to walk through these flames.."))?;
                    return Ok(());
                } else {
                    if click == LegendsQuestWallObjects::TOUCH {
                        mes(cx, &["You walk blindly into the intense heat of the supernatural flames."])?;
                        delay(cx, 3).await?;
                        if data_conversions::random(cx, 0, 9)? <= 3 {
                            mes(cx, &["The heat is so intense that it burns you."])?;
                            delay(cx, 2).await?;
                            player.damage(
                                cx,
                                (((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? as f64) / 10.0)
                                    + 1.0)
                                    .ceil() as i32,
                            )?;
                            say(cx, Some(player), None, &["Owwww!"]).await?;
                        } else {
                            mes(cx, &["The heat is intense and just before you burn yourself,"])?;
                            delay(cx, 2).await?;
                            mes(cx, &["you pull your hand out of the way of the flame."])?;
                            delay(cx, 2).await?;
                            say(cx, Some(player), None, &["Whew!"]).await?;
                        }
                    } else if click == LegendsQuestWallObjects::INVESTIGATE {
                        match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                            2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | -1 => {
                                mes(cx, &["You look closely at the flames, they seem to form a straight wall."])?;
                                delay(cx, 2).await?;
                                mes(
                                    cx,
                                    &["Something about them looks very strange, they look completely supernatural."],
                                )?;
                                delay(cx, 2).await?;
                                mes(
                                    cx,
                                    &["For example, they seem to appear to come from straight out of the ground."],
                                )?;
                                delay(cx, 2).await?;
                                say(cx, Some(player), None, &["Mmmm, pretty!"]).await?;
                                if (((((player.get_x(cx)? >= 450) && (player.get_x(cx)? <= 455))
                                    && (player.get_y(cx)? >= 3704))
                                    && (player.get_y(cx)? <= 3711))
                                    || (((player.get_x(cx)? == 456) && (player.get_y(cx)? >= 3707))
                                        && (player.get_y(cx)? <= 3708)))
                                    || (((player.get_x(cx)? == 449) && (player.get_y(cx)? >= 3707))
                                        && (player.get_y(cx)? <= 3708))
                                {
                                    player.message(cx, Some("What would you like to do?"))?;
                                    let leave: i32 = multi_player_strs(
                                        cx,
                                        player,
                                        &["Leap out of the flaming Octagram...", "Attract Shamans's attention."],
                                    )
                                    .await?;
                                    if leave == 0 {
                                        mes(
                                            cx,
                                            &["This is quite dangerous, but you find a suitable location to jump."],
                                        )?;
                                        delay(cx, 2).await?;
                                        player.teleport(cx, 453, 3705)?;
                                        delay(cx, 2).await?;
                                        mes(cx, &["You take a run up..."])?;
                                        delay(cx, 2).await?;
                                        let burn_deg_rnd: i32 = data_conversions::random(cx, 0, 5)?;
                                        if burn_deg_rnd <= 2 {
                                            mes(
                                                cx,
                                                &[
                                                    "You sail over the tops of the flames, just getting slightly burnt by the flames...",
                                                ],
                                            )?;
                                            delay(cx, 2).await?;
                                            player.damage(cx, data_conversions::random(cx, 3, 7)?)?;
                                        } else if burn_deg_rnd <= 4 {
                                            mes(cx, &["You get severly burned as you jump across the flames..."])?;
                                            delay(cx, 2).await?;
                                            player.damage(cx, data_conversions::random(cx, 8, 17)?)?;
                                        } else if burn_deg_rnd <= 5 {
                                            mes(cx, &["You get severly burned as you jump across the flames..."])?;
                                            delay(cx, 2).await?;
                                            mes(cx, &["You feel very un well.."])?;
                                            delay(cx, 2).await?;
                                            player.damage(cx, data_conversions::random(cx, 18, 37)?)?;
                                        }
                                        player.teleport(cx, 455, 3702)?;
                                    } else if leave == 1 {
                                        let mut ungadulu: Option<Npc> =
                                            ifnearvisnpc(cx, Some(player), NpcId::UNGADULU.id(), 8)?;
                                        if ungadulu.is_none() {
                                            // The NPC spawned is the one talked to, a deliberate deviation (design §2, U132).
                                            ungadulu = addnpc(
                                                cx,
                                                player.get_world(cx)?,
                                                NpcId::UNGADULU.id(),
                                                453,
                                                3707,
                                                60000 * 5,
                                            )?;
                                        }
                                        LegendsQuestUngadulu::ungadulu_wall_dialogue(cx, player, ungadulu, -1).await?;
                                    }
                                } else {
                                    mes(cx, &["You see a white clad figure in the midst of the flames..."])?;
                                    delay(cx, 2).await?;
                                    let mut ungadulu: Option<Npc> =
                                        ifnearvisnpc(cx, Some(player), NpcId::UNGADULU.id(), 8)?;
                                    if ungadulu.is_none() {
                                        // The NPC spawned is the one talked to, a deliberate deviation (design §2, U132):
                                        // as above (:213-218).
                                        ungadulu = addnpc(
                                            cx,
                                            player.get_world(cx)?,
                                            NpcId::UNGADULU.id(),
                                            453,
                                            3707,
                                            60000 * 5,
                                        )?;
                                    }
                                    LegendsQuestUngadulu::ungadulu_wall_dialogue(cx, player, ungadulu, -1).await?;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            if obj.get_id(cx)? == LegendsQuestWallObjects::RUT {
                player.message(cx, Some("This looks like a rut has been etched into the ground."))?;
            }
            Ok(())
        })
    }
}
impl UseBoundTrigger for LegendsQuestWallObjects {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == LegendsQuestWallObjects::FLAME_WALL)
            || (obj.get_id(cx)? == LegendsQuestWallObjects::ANCIENT_WALL));
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == LegendsQuestWallObjects::FLAME_WALL {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER => {
                        player.message(cx, Some("You splash some pure water on the flames"))?;
                        if !player.get_cache(cx)?.has_key(cx, Some("douse_flames"))? {
                            player.get_cache(cx)?.set(cx, "douse_flames", 1)?;
                        } else {
                            let pour_count: i32 = player.get_cache(cx)?.get_int(cx, "douse_flames")?;
                            player.get_cache(cx)?.set(cx, "douse_flames", pour_count + 1)?;
                            if pour_count >= 4 {
                                player.get_cache(cx)?.remove(cx, Some("douse_flames"))?;
                                player.message(cx, Some("The pure water in the golden bowl has run out..."))?;
                                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                                let _ = player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                                let _ = player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
                            }
                        }
                        player.message(cx, Some("You quickly walk over the doused flames."))?;
                        do_wall_move_player(cx, obj, player, 206, nn(&config(cx)?)?.game_tick(cx)? * 8, true)?;
                    }
                    ItemId::BUCKET_OF_WATER
                    | ItemId::JUG_OF_WATER
                    | ItemId::BOWL_OF_WATER
                    | ItemId::VIAL
                    | ItemId::GOLDEN_BOWL_WITH_PURE_WATER => {
                        mes(cx, &["The water seems to evaporate in a cloud of steam"])?;
                        delay(cx, 2).await?;
                        mes(cx, &["before it gets anywhere near the flames."])?;
                        delay(cx, 2).await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else if obj.get_id(cx)? == LegendsQuestWallObjects::ANCIENT_WALL {
                match ItemId::get_by_id(cx, item.get_catalog_id(cx)?)? {
                    ItemId::AIR_RUNE
                    | ItemId::FIRE_RUNE
                    | ItemId::BLOOD_RUNE
                    | ItemId::WATER_RUNE
                    | ItemId::COSMIC_RUNE
                    | ItemId::NATURE_RUNE
                    | ItemId::DEATH_RUNE
                    | ItemId::BODY_RUNE
                    | ItemId::LIFE_RUNE
                    | ItemId::CHAOS_RUNE => {
                        if (player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                            && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 5))
                            || (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                                == (-1))
                        {
                            self.ancient_door_walk_through(cx, player, obj).await?;
                        } else {
                            self.runes_fail(cx, player, item)?;
                        }
                    }
                    ItemId::SOUL_RUNE => {
                        if (player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                            && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 5))
                            || (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                                == (-1))
                        {
                            self.ancient_door_walk_through(cx, player, obj).await?;
                        } else if !player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))? {
                            // The trigger's item is still carried at the plugin's first run (design §2, U178).
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::SOUL_RUNE.id())?))?;
                            mes(cx, &["You slide the Soul-Rune into the first depression..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["It glows slightly and merges with the wall."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["The letter 'S' appears where the Soul-Rune merged with the door."])?;
                            delay(cx, 2).await?;
                            player.get_cache(cx)?.put(cx, "ancient_wall_runes", Obj::from(1))?;
                        } else {
                            self.runes_fail(cx, player, item)?;
                        }
                    }
                    ItemId::MIND_RUNE => {
                        if (player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                            && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 5))
                            || (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                                == (-1))
                        {
                            self.ancient_door_walk_through(cx, player, obj).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                            && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 1)
                        {
                            // The trigger's item is still carried at the plugin's first run (design §2, U178).
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::MIND_RUNE.id())?))?;
                            mes(cx, &["You slide the Mind-Rune into the second slot depression..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["It glows slightly and merges with the wall."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["The letter 'M' appears where the Mind-Rune merged with the door."])?;
                            delay(cx, 2).await?;
                            player.get_cache(cx)?.put(cx, "ancient_wall_runes", Obj::from(2))?;
                        } else {
                            self.runes_fail(cx, player, item)?;
                        }
                    }
                    ItemId::EARTH_RUNE => {
                        if (player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                            && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 5))
                            || (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                                == (-1))
                        {
                            self.ancient_door_walk_through(cx, player, obj).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                            && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 2)
                        {
                            // The trigger's item is still carried at the plugin's first run (design §2, U178).
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::EARTH_RUNE.id())?))?;
                            mes(cx, &["You slide the Earth-Rune into the third depression..."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["It glows slightly and merges with the wall."])?;
                            delay(cx, 2).await?;
                            mes(cx, &["The letter 'E' appears where the Earth-Rune merged with the door."])?;
                            delay(cx, 2).await?;
                            player.get_cache(cx)?.put(cx, "ancient_wall_runes", Obj::from(3))?;
                        } else {
                            self.runes_fail(cx, player, item)?;
                        }
                    }
                    ItemId::LAW_RUNE => {
                        if (player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                            && (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 5))
                            || (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                                == (-1))
                        {
                            self.ancient_door_walk_through(cx, player, obj).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("ancient_wall_runes"))?
                            && ((player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 3)
                                || (player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")? == 4))
                        {
                            let get_rune_count: i32 = player.get_cache(cx)?.get_int(cx, "ancient_wall_runes")?;
                            // The trigger's item is still carried at the plugin's first run (design §2, U178).
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::LAW_RUNE.id())?))?;
                            if get_rune_count == 4 {
                                player.get_cache(cx)?.put(cx, "ancient_wall_runes", Obj::from(5))?;
                                mes(cx, &["You slide the Law-Rune into the fifth depression..."])?;
                                delay(cx, 2).await?;
                                mes(cx, &["It glows slightly and merges with the wall."])?;
                                delay(cx, 2).await?;
                                mes(cx, &["The letter 'L' appears where the Law-Rune merged with the door."])?;
                                delay(cx, 2).await?;
                                self.ancient_door_walk_through(cx, player, obj).await?;
                            } else {
                                mes(cx, &["You slide the Law-Rune into the fourth depression..."])?;
                                delay(cx, 2).await?;
                                mes(cx, &["It glows slightly and merges with the wall."])?;
                                delay(cx, 2).await?;
                                mes(cx, &["The letter 'L' appears where the Law-Rune merged with the door."])?;
                                delay(cx, 2).await?;
                                player.get_cache(cx)?.put(cx, "ancient_wall_runes", Obj::from(get_rune_count + 1))?;
                            }
                        } else {
                            self.runes_fail(cx, player, item)?;
                        }
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
