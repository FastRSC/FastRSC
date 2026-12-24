// Translated from fastrsc/content/plugins/authentic/skills/agility/BarbarianAgilityCourse.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::skills::agility::agility_utils::AgilityUtils;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::boundary_teleport;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::say_player_str;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `BarbarianAgilityCourse` that are no constants, one set per world.
pub struct BarbarianAgilityCourseStatics {
    //private static final int[] obstacleOrder = {SWING, LOG, NET, LEDGE, LOW_WALL, LOW_WALL2};
    pub obstacles: Field<Set<i32>>,
}
impl Statics for BarbarianAgilityCourseStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_obstacles: Set<i32> = Set::from_vec(
            list![
                BarbarianAgilityCourse::SWING,
                BarbarianAgilityCourse::LOG,
                BarbarianAgilityCourse::NET,
                BarbarianAgilityCourse::LEDGE,
                BarbarianAgilityCourse::LOW_WALL,
            ]
            .to_vec(),
        );
        Ok(BarbarianAgilityCourseStatics { obstacles: Field::new(st_obstacles) })
    }
}
pub struct BarbarianAgilityCourse {
    me: Weak<BarbarianAgilityCourse>,
}
impl BarbarianAgilityCourse {
    pub const LOW_WALL: i32 = 163;
    pub const LOW_WALL2: i32 = 164;
    pub const LEDGE: i32 = 678;
    pub const NET: i32 = 677;
    pub const LOG: i32 = 676;
    pub const PIPE: i32 = 671;
    pub const BACK_PIPE: i32 = 672;
    pub const SWING: i32 = 675;
    pub const HANDHOLDS: i32 = 679;
    pub const LAST_OBSTACLE: i32 = BarbarianAgilityCourse::LOW_WALL2;
    pub fn new(cx: &Cx) -> Result<Rc<BarbarianAgilityCourse>> {
        Ok(Rc::new_cyclic(|me| BarbarianAgilityCourse { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BarbarianAgilityCourse> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn succeed(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(formulae::calc_production_successful_legacy_i32_i32_bool_i32_i32(
            cx,
            35,
            get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)?,
            false,
            50,
            4,
        )?);
    }
}
impl OpBoundTrigger for BarbarianAgilityCourse {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[Obj::from(BarbarianAgilityCourse::LOW_WALL), Obj::from(BarbarianAgilityCourse::LOW_WALL2)],
        )?);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.want_fatigue(cx)? {
                if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                    && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                {
                    player.message(cx, Some("you are too tired to jump the wall"))?;
                    return Ok(());
                }
            }
            player.message(cx, Some("You jump over the wall"))?;
            delay(cx, 1).await?;
            boundary_teleport(
                cx,
                Some(player),
                point::location(
                    cx,
                    if player.get_x(cx)? == obj.get_x(cx)? { player.get_x(cx)? - 1 } else { player.get_x(cx)? + 1 },
                    player.get_y(cx)?,
                )?,
            )?;
            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
            AgilityUtils::completed_obstacle(
                cx,
                Some(player),
                obj.get_id(cx)?,
                cx.statics::<BarbarianAgilityCourseStatics>()?.obstacles.get(),
                BarbarianAgilityCourse::LAST_OBSTACLE,
                300,
            )?;
            Ok(())
        })
    }
}
impl OpLocTrigger for BarbarianAgilityCourse {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(BarbarianAgilityCourse::PIPE),
                Obj::from(BarbarianAgilityCourse::BACK_PIPE),
                Obj::from(BarbarianAgilityCourse::SWING),
                Obj::from(BarbarianAgilityCourse::LOG),
                Obj::from(BarbarianAgilityCourse::LEDGE),
                Obj::from(BarbarianAgilityCourse::NET),
                Obj::from(BarbarianAgilityCourse::HANDHOLDS),
            ],
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == BarbarianAgilityCourse::BACK_PIPE)
                || (obj.get_id(cx)? == BarbarianAgilityCourse::PIPE)
            {
                if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 35 {
                    player
                        .message(cx, Some("You need an agility level of 35 to attempt to squeeze through the pipe"))?;
                    return Ok(());
                }
                if obj.get_config(cx)?.want_fatigue(cx)? {
                    if (obj.get_config(cx)?.stop_skilling_fatigued(cx)? >= 1)
                        && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                    {
                        player.message(cx, Some("You are too tired to squeeze through the pipe"))?;
                        return Ok(());
                    }
                }
                player.message(cx, Some("You squeeze through the pipe"))?;
                delay(cx, 3).await?;
                if player.get_y(cx)? <= 551 {
                    boundary_teleport(cx, Some(player), point::location(cx, 487, 554)?)?;
                } else {
                    boundary_teleport(cx, Some(player), point::location(cx, 487, 551)?)?;
                }
                player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                return Ok(());
            }
            if nn(&config(cx)?)?.want_fatigue(cx)? {
                if ((nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                    && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?))
                    && (!in_array_object_objects(
                        cx,
                        Obj::from(obj.get_id(cx)?),
                        &[Obj::from(BarbarianAgilityCourse::LEDGE), Obj::from(BarbarianAgilityCourse::HANDHOLDS)],
                    )?)
                {
                    player.message(cx, Some("you are too tired to train"))?;
                    return Ok(());
                }
            }
            let pass_obstacle: bool = self.succeed(cx, player)?;
            match obj.get_id(cx)? {
                BarbarianAgilityCourse::SWING => {
                    player.message(cx, Some("You grab the rope and try and swing across"))?;
                    delay(cx, 3).await?;
                    if pass_obstacle {
                        player.message(cx, Some("You skillfully swing across the hole"))?;
                        delay(cx, 3).await?;
                        teleport(cx, player, 486, 559)?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                        AgilityUtils::completed_obstacle(
                            cx,
                            Some(player),
                            obj.get_id(cx)?,
                            cx.statics::<BarbarianAgilityCourseStatics>()?.obstacles.get(),
                            BarbarianAgilityCourse::LAST_OBSTACLE,
                            300,
                        )?;
                    } else {
                        player.message(cx, Some("Your hands slip and you fall to the level below"))?;
                        delay(cx, 3).await?;
                        teleport(cx, player, 486, 3389)?;
                        player.message(cx, Some("You land painfully on the spikes"))?;
                        delay(cx, 3).await?;
                        let swing_damage: i32 = fastrsc_java::number::round(
                            ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.15,
                        ) as i32;
                        player.damage(cx, swing_damage)?;
                        say_player_str(cx, player, "ouch").await?;
                    }
                }
                BarbarianAgilityCourse::LOG => {
                    player.message(cx, Some("you stand on the slippery log"))?;
                    delay(cx, 3).await?;
                    if pass_obstacle {
                        boundary_teleport(cx, Some(player), point::location(cx, 489, 563)?)?;
                        delay_none(cx).await?;
                        boundary_teleport(cx, Some(player), point::location(cx, 490, 563)?)?;
                        delay_none(cx).await?;
                        player.message(cx, Some("and walk across"))?;
                        boundary_teleport(cx, Some(player), point::location(cx, 492, 563)?)?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                        AgilityUtils::completed_obstacle(
                            cx,
                            Some(player),
                            obj.get_id(cx)?,
                            cx.statics::<BarbarianAgilityCourseStatics>()?.obstacles.get(),
                            BarbarianAgilityCourse::LAST_OBSTACLE,
                            300,
                        )?;
                    } else {
                        let slip_damage: i32 = fastrsc_java::number::round(
                            ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.1,
                        ) as i32;
                        player.message(cx, Some("Your lose your footing and land in the water"))?;
                        teleport(cx, player, 490, 561)?;
                        player.message(cx, Some("Something in the water bites you"))?;
                        player.damage(cx, slip_damage)?;
                    }
                }
                BarbarianAgilityCourse::NET => {
                    player.message(cx, Some("You climb up the netting"))?;
                    teleport(cx, player, 496, 1507)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<BarbarianAgilityCourseStatics>()?.obstacles.get(),
                        BarbarianAgilityCourse::LAST_OBSTACLE,
                        300,
                    )?;
                }
                BarbarianAgilityCourse::LEDGE => {
                    if obj.get_x(cx)? != 498 {
                        return Ok(());
                    }
                    player.message(cx, Some("You put your foot on the ledge and try to edge across"))?;
                    delay(cx, 2).await?;
                    if pass_obstacle {
                        teleport(cx, player, 501, 1506)?;
                        player.message(cx, Some("You skillfully balance across the hole"))?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                        AgilityUtils::completed_obstacle(
                            cx,
                            Some(player),
                            obj.get_id(cx)?,
                            cx.statics::<BarbarianAgilityCourseStatics>()?.obstacles.get(),
                            BarbarianAgilityCourse::LAST_OBSTACLE,
                            300,
                        )?;
                    } else {
                        let ledge_damage: i32 = fastrsc_java::number::round(
                            ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.15,
                        ) as i32;
                        player.message(cx, Some("you lose your footing and fall to the level below"))?;
                        teleport(cx, player, 499, 563)?;
                        player.message(cx, Some("You land painfully on the spikes"))?;
                        player.damage(cx, ledge_damage)?;
                        say(cx, Some(player), None, &["ouch"]).await?;
                    }
                }
                BarbarianAgilityCourse::HANDHOLDS => {
                    player.message(cx, Some("You climb up the wall"))?;
                    teleport(cx, player, 497, 555)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                }
                _ => {}
            }
            Ok(())
        })
    }
}
