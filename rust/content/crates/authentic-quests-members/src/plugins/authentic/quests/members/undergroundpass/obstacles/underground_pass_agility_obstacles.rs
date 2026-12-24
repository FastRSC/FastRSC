// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassAgilityObstacles.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::custom::underground_pass_messages::UndergroundPassMessages;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassAgilityObstacles {
    me: Weak<UndergroundPassAgilityObstacles>,
}
impl UndergroundPassAgilityObstacles {
    pub const LEDGES: &'static [i32] = &[862, 864, 863, 872, 865, 866];
    pub const NORTH_STONE_STEP: i32 = 889;
    pub const SOUTH_STONE_STEP: i32 = 921;
    pub const FIRST_REMAINING_BRIDGE: i32 = 891;
    pub const STONE_JUMP_BRIDGES: &'static [i32] = &[898, 892, 896, 910, 906, 908, 902, 904, 900, 894];
    pub const STONE_REMAINING_BRIDGES: &'static [i32] = &[893, 907, 905, 909, 903, 901, 895, 899, 897];
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassAgilityObstacles>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassAgilityObstacles { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassAgilityObstacles> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn succeed(&self, cx: &Cx, player: Player, req: i32) -> Result<bool> {
        return Ok(formulae::calc_production_successful_legacy(
            cx,
            req,
            player.get_skills(cx)?.get_level(cx, skill::agility(cx)?.id(cx)?)?,
            false,
            req + 70,
        )?);
    }
    pub async fn fail_black_area_obstacle(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        player.message(cx, Some("..but you slip and tumble into the darkness"))?;
        self.fall_teleport_location(cx, player, obj)?;
        player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5) + 5)?; // 6 lowest, 25 max.
        say(cx, Some(player), None, &["ouch!"]).await?;
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? >= 4 {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 4 {
                player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS, 5)?;
            }
            //only on "first-time" fail at stages 5, 8
            let koftik: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::KOFTIK_RECOVERED.id(), 10)?;
            if koftik.is_some()
                && ((!player.get_cache(cx)?.has_key(cx, Some("advised_koftik"))?)
                    || (!player.get_cache(cx)?.get_boolean(cx, Some("advised_koftik"))?))
            {
                npcsay(cx, Some(player), koftik, &["traveller is that you?.. my friend on a mission"]).await?;
                say(cx, Some(player), koftik, &["koftik, you're still here, you should leave"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    koftik,
                    &["leave?...leave?..this is my home now", "home with my lord, he talks to me, he's my friend"],
                )
                .await?;
                player.message(cx, Some("koftik seems to be in a weak state of mind"))?;
                say(cx, Some(player), koftik, &["koftik you really should leave these caverns"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    koftik,
                    &["not now, we're all the same down here", "now there's just you and those dwarfs to be converted"],
                )
                .await?;
                say(cx, Some(player), koftik, &["dwarfs?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    koftik,
                    &[
                        "foolish dwarfs, still believing that they can resist",
                        "no one resists iban, go traveller",
                        "the dwarfs to the south, they're not safe in the south",
                        "we'll show them, go slay them m'lord",
                        "he'll be so proud, that's all i want",
                    ],
                )
                .await?;
                say(cx, Some(player), koftik, &["i'll pray for you"]).await?;
                player.get_cache(cx)?.store(cx, Some("advised_koftik"), true)?;
            }
        }
        Ok(())
    }
    pub fn fall_teleport_location(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        match obj.get_id(cx)? {
            UndergroundPassAgilityObstacles::NORTH_STONE_STEP
            | UndergroundPassAgilityObstacles::FIRST_REMAINING_BRIDGE => {
                player.teleport(cx, 738, 584)?;
            }
            898 => {
                player.teleport(cx, 756, 591)?;
            }
            893 => {
                player.teleport(cx, 753, 608)?;
            }
            892 => {
                player.teleport(cx, 734, 596)?;
            }
            896 => {
                player.teleport(cx, 734, 610)?;
            }
            910 => {
                player.teleport(cx, 734, 662)?;
            }
            907 => {
                player.teleport(cx, 733, 646)?;
            }
            906 => {
                player.teleport(cx, 731, 639)?;
            }
            905 | 904 => {
                player.teleport(cx, 742, 630)?;
            }
            908 => {
                player.teleport(cx, 760, 638)?;
            }
            909 => {
                player.teleport(cx, 745, 656)?;
            }
            902 => {
                player.teleport(cx, 759, 664)?;
            }
            903 => {
                player.teleport(cx, 761, 613)?;
            }
            901 => {
                player.teleport(cx, 727, 617)?;
            }
            895 => {
                player.teleport(cx, 727, 618)?;
            }
            899 => {
                player.teleport(cx, 734, 619)?;
            }
            900 => {
                player.teleport(cx, 734, 666)?;
            }
            894 => {
                player.teleport(cx, 763, 613)?;
            }
            897 => {
                player.teleport(cx, 753, 585)?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl OpLocTrigger for UndergroundPassAgilityObstacles {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((((in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassAgilityObstacles::LEDGES)))?
            || in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassAgilityObstacles::STONE_JUMP_BRIDGES)))?)
            || in_array(
                cx,
                obj.get_id(cx)?,
                Some(Arr::of(UndergroundPassAgilityObstacles::STONE_REMAINING_BRIDGES)),
            )?)
            || (obj.get_id(cx)? == UndergroundPassAgilityObstacles::FIRST_REMAINING_BRIDGE))
            || (obj.get_id(cx)? == UndergroundPassAgilityObstacles::NORTH_STONE_STEP))
            || (obj.get_id(cx)? == UndergroundPassAgilityObstacles::SOUTH_STONE_STEP));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassAgilityObstacles::LEDGES)))? {
                mes(cx, &["you climb the ledge"])?;
                delay(cx, 3).await?;
                if self.succeed(cx, player, 1)? {
                    match obj.get_id(cx)? {
                        862 => {
                            player.teleport(cx, 730, 3494)?;
                        }
                        864 => {
                            player.teleport(
                                cx,
                                if (player.get_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                )? >= 4)
                                    || (player.get_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                    )? == (-1))
                                {
                                    751
                                } else {
                                    734
                                },
                                3496,
                            )?;
                        }
                        863 => {
                            player.teleport(cx, 763, 3442)?;
                        }
                        872 => {
                            player.teleport(
                                cx,
                                if (player.get_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                )? >= 4)
                                    || (player.get_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                    )? == (-1))
                                {
                                    765
                                } else {
                                    748
                                },
                                3497,
                            )?;
                        }
                        865 => {
                            player.teleport(cx, 728, 3499)?;
                        }
                        866 => {
                            player.teleport(
                                cx,
                                if (player.get_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                )? >= 4)
                                    || (player.get_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                    )? == (-1))
                                {
                                    755
                                } else {
                                    738
                                },
                                3501,
                            )?;
                        }
                        _ => {}
                    }
                    player.message(cx, Some("you drop down to the cave floor"))?;
                } else {
                    player.message(cx, Some("but you loose your footing"))?;
                    player.damage(cx, 2)?;
                    say(cx, Some(player), None, &["aargh"]).await?;
                }
            } else if obj.get_id(cx)? == UndergroundPassAgilityObstacles::NORTH_STONE_STEP {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 4 {
                    self.fail_black_area_obstacle(cx, player, obj).await?; // fail directly, to get stage 5.
                } else {
                    mes(cx, &["you walk down the stone steps"])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 766, 585)?;
                }
            } else if obj.get_id(cx)? == UndergroundPassAgilityObstacles::SOUTH_STONE_STEP {
                mes(cx, &["you walk down the steps"])?;
                delay(cx, 3).await?;
                mes(cx, &["they lead to a ladder, you climb down"])?;
                delay(cx, 3).await?;
                player.teleport(cx, 739, 667)?;
            } else if obj.get_id(cx)? == UndergroundPassAgilityObstacles::FIRST_REMAINING_BRIDGE {
                mes(cx, &["you attempt to walk over the remaining bridge.."])?;
                delay(cx, 3).await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 4 {
                    self.fail_black_area_obstacle(cx, player, obj).await?; // fail directly, to get stage 5.
                } else {
                    if self.succeed(cx, player, 1)? {
                        if obj.get_x(cx)? == (player.get_x(cx)? + 1) {
                            player.teleport(cx, 776, obj.get_y(cx)?)?;
                        } else {
                            player.teleport(cx, 773, obj.get_y(cx)?)?;
                        }
                        player.message(cx, Some("..you manage to cross safley"))?;
                    } else {
                        self.fail_black_area_obstacle(cx, player, obj).await?;
                    }
                }
            } else if in_array(
                cx,
                obj.get_id(cx)?,
                Some(Arr::of(UndergroundPassAgilityObstacles::STONE_REMAINING_BRIDGES)),
            )? || in_array(
                cx,
                obj.get_id(cx)?,
                Some(Arr::of(UndergroundPassAgilityObstacles::STONE_JUMP_BRIDGES)),
            )? {
                if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassAgilityObstacles::STONE_JUMP_BRIDGES)))? {
                    mes(cx, &["you attempt to jump across the gap.."])?;
                    delay(cx, 3).await?;
                } else {
                    mes(cx, &["you attempt to walk over the remaining bridge.."])?;
                    delay(cx, 3).await?;
                }
                if self.succeed(cx, player, 1)? {
                    if obj.get_x(cx)? == (player.get_x(cx)? + 1) {
                        player.teleport(cx, obj.get_x(cx)? + 3, obj.get_y(cx)?)?;
                    } else if obj.get_x(cx)? == (player.get_x(cx)? - 3) {
                        player.teleport(cx, obj.get_x(cx)? - 1, obj.get_y(cx)?)?;
                    } else if obj.get_y(cx)? == (player.get_y(cx)? + 1) {
                        player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)? + 3)?;
                    } else if obj.get_y(cx)? == (player.get_y(cx)? - 3) {
                        player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)? - 1)?;
                    }
                    player.message(cx, Some("..you manage to cross safley"))?;
                } else {
                    self.fail_black_area_obstacle(cx, player, obj).await?;
                }
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        UndergroundPassMessages::new(
                            cx,
                            player.get_world(cx)?,
                            player,
                            nn(&config(cx)?)?.game_tick(cx)? * data_conversions::random(cx, 5, 25)?,
                        )?
                        .into(),
                    ),
                )?;
            }
            Ok(())
        })
    }
}
