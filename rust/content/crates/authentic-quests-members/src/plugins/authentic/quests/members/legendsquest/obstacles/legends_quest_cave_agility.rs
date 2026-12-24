// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestCaveAgility.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestCaveAgility {
    me: Weak<LegendsQuestCaveAgility>,
}
impl LegendsQuestCaveAgility {
    pub const ROCK_HEWN_STAIRS_1: i32 = 1114;
    pub const ROCK_HEWN_STAIRS_2: i32 = 1123;
    pub const ROCK_HEWN_STAIRS_3: i32 = 1124;
    pub const ROCK_HEWN_STAIRS_4: i32 = 1125;
    pub const ROCKY_WALKWAY_1: i32 = 558;
    pub const ROCKY_WALKWAY_2: i32 = 559;
    pub const ROCKY_WALKWAY_3: i32 = 560;
    pub const ROCKY_WALKWAY_4: i32 = 561;
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestCaveAgility>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestCaveAgility { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestCaveAgility> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn succeed(&self, cx: &Cx, player: Player, req: i32) -> Result<bool> {
        return Ok(formulae::calc_production_successful_legacy(
            cx,
            req,
            get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)?,
            false,
            req + 30,
        )?);
    }
}
impl OpLocTrigger for LegendsQuestCaveAgility {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(LegendsQuestCaveAgility::ROCK_HEWN_STAIRS_1),
                Obj::from(LegendsQuestCaveAgility::ROCK_HEWN_STAIRS_2),
                Obj::from(LegendsQuestCaveAgility::ROCK_HEWN_STAIRS_3),
                Obj::from(LegendsQuestCaveAgility::ROCK_HEWN_STAIRS_4),
                Obj::from(LegendsQuestCaveAgility::ROCKY_WALKWAY_1),
                Obj::from(LegendsQuestCaveAgility::ROCKY_WALKWAY_2),
                Obj::from(LegendsQuestCaveAgility::ROCKY_WALKWAY_3),
                Obj::from(LegendsQuestCaveAgility::ROCKY_WALKWAY_4),
            ],
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match obj.get_id(cx)? {
                LegendsQuestCaveAgility::ROCKY_WALKWAY_1
                | LegendsQuestCaveAgility::ROCKY_WALKWAY_2
                | LegendsQuestCaveAgility::ROCKY_WALKWAY_3
                | LegendsQuestCaveAgility::ROCKY_WALKWAY_4 => {
                    if (player.get_x(cx)? == obj.get_x(cx)?) && (player.get_y(cx)? == obj.get_y(cx)?) {
                        player.message(cx, Some("You're standing there already!"))?;
                        return Ok(());
                    }
                    if self.succeed(cx, player, 50)? {
                        player.message(cx, Some("You manage to keep your balance."))?;
                        player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)?)?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                    } else {
                        player.teleport(cx, 421, 3699)?;
                        player.message(cx, Some("You slip and fall..."))?;
                        let fail_scene: i32 = data_conversions::random(cx, 0, 10)?;
                        if fail_scene == 0 {
                            player.message(cx, Some("...but you luckily avoid any damage."))?;
                        } else if fail_scene <= 2 {
                            player.damage(cx, data_conversions::random(cx, 3, 6)?)?;
                            player.message(cx, Some("...and take a bit of damage."))?;
                        } else if fail_scene <= 5 {
                            player.damage(cx, data_conversions::random(cx, 7, 11)?)?;
                            player.message(cx, Some("...and take some damage."))?;
                        } else if fail_scene <= 7 {
                            player.damage(cx, data_conversions::random(cx, 12, 16)?)?;
                            player.message(cx, Some("...and take damage."))?;
                        } else if fail_scene <= 9 {
                            player.damage(cx, data_conversions::random(cx, 17, 23)?)?;
                            player.message(cx, Some("...and are injured."))?;
                        } else {
                            player.damage(cx, data_conversions::random(cx, 24, 31)?)?;
                            player.message(cx, Some("...and take some major damage."))?;
                        }
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 5, true)?;
                    }
                }
                LegendsQuestCaveAgility::ROCK_HEWN_STAIRS_4 => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 50 {
                        player.message(cx, Some("You need an agility level of 50 to step these stairs"))?;
                        return Ok(());
                    }
                    if self.succeed(cx, player, 50)? {
                        if player.get_x(cx)? <= 419 {
                            player.message(cx, Some("You climb down the steps."))?;
                            player.teleport(cx, 421, 3707)?;
                            delay_none(cx).await?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                            player.teleport(cx, 423, 3707)?;
                        } else {
                            player.message(cx, Some("You climb up the stairs."))?;
                            player.teleport(cx, 421, 3707)?;
                            delay_none(cx).await?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                            player.teleport(cx, 419, 3707)?;
                        }
                    } else {
                        player.message(cx, Some("You slip and fall..."))?;
                        player.damage(cx, data_conversions::random(cx, 2, 3)?)?;
                        player.teleport(cx, 421, 3707)?;
                        delay_none(cx).await?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 5, true)?;
                        player.teleport(cx, 423, 3707)?;
                    }
                }
                LegendsQuestCaveAgility::ROCK_HEWN_STAIRS_3 => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 50 {
                        player.message(cx, Some("You need an agility level of 50 to step these stairs"))?;
                        return Ok(());
                    }
                    if self.succeed(cx, player, 50)? {
                        if player.get_y(cx)? <= 3702 {
                            player.message(cx, Some("You climb down the steps."))?;
                            player.teleport(cx, 419, 3704)?;
                            delay_none(cx).await?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                            player.teleport(cx, 419, 3706)?;
                        } else {
                            player.message(cx, Some("You climb up the stairs."))?;
                            player.teleport(cx, 419, 3704)?;
                            delay_none(cx).await?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                            player.teleport(cx, 419, 3702)?;
                        }
                    } else {
                        player.message(cx, Some("You slip and fall..."))?;
                        player.damage(cx, data_conversions::random(cx, 2, 3)?)?;
                        player.teleport(cx, 419, 3704)?;
                        delay_none(cx).await?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 5, true)?;
                        player.teleport(cx, 419, 3706)?;
                    }
                }
                LegendsQuestCaveAgility::ROCK_HEWN_STAIRS_2 => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 50 {
                        player.message(cx, Some("You need an agility level of 50 to step these stairs"))?;
                        return Ok(());
                    }
                    if self.succeed(cx, player, 50)? {
                        if player.get_x(cx)? >= 426 {
                            player.message(cx, Some("You climb down the steps."))?;
                            player.teleport(cx, 424, 3702)?;
                            delay_none(cx).await?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                            player.teleport(cx, 422, 3702)?;
                        } else {
                            player.message(cx, Some("You climb up the stairs."))?;
                            player.teleport(cx, 424, 3702)?;
                            delay_none(cx).await?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                            player.teleport(cx, 426, 3702)?;
                        }
                    } else {
                        player.message(cx, Some("You slip and fall..."))?;
                        player.damage(cx, data_conversions::random(cx, 2, 3)?)?;
                        player.teleport(cx, 424, 3702)?;
                        delay_none(cx).await?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 5, true)?;
                        player.teleport(cx, 422, 3702)?;
                    }
                }
                LegendsQuestCaveAgility::ROCK_HEWN_STAIRS_1 => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 50 {
                        player.message(cx, Some("You need an agility level of 50 to step these stairs"))?;
                        return Ok(());
                    }
                    if self.succeed(cx, player, 50)? {
                        if player.get_y(cx)? >= 3706 {
                            player.message(cx, Some("You climb down the steps."))?;
                            player.teleport(cx, 426, 3704)?;
                            delay_none(cx).await?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                            player.teleport(cx, 426, 3702)?;
                        } else {
                            player.message(cx, Some("You climb up the stairs."))?;
                            player.teleport(cx, 426, 3704)?;
                            delay_none(cx).await?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                            player.teleport(cx, 426, 3706)?;
                        }
                    } else {
                        player.message(cx, Some("You slip and fall..."))?;
                        player.damage(cx, data_conversions::random(cx, 2, 3)?)?;
                        player.teleport(cx, 426, 3704)?;
                        delay_none(cx).await?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 5, true)?;
                        player.teleport(cx, 426, 3702)?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
