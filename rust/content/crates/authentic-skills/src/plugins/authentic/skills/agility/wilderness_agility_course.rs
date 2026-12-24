// Translated from fastrsc/content/plugins/authentic/skills/agility/WildernessAgilityCourse.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::skills::agility::agility_utils::AgilityUtils;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::resumable_crossings;
use fastrsc_content_api::api::content::resumable_crossings::Crossing;
use fastrsc_content_api::api::content::resumable_crossings::Resumer;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::boundary_teleport;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::random;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `WildernessAgilityCourse` that are no constants, one set per world.
pub struct WildernessAgilityCourseStatics {
    pub obstacles: Field<Set<i32>>,
}
impl Statics for WildernessAgilityCourseStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_obstacles: Set<i32> = Set::from_vec(
            list![
                WildernessAgilityCourse::WILD_PIPE,
                WildernessAgilityCourse::WILD_ROPESWING,
                WildernessAgilityCourse::STONE,
                WildernessAgilityCourse::LEDGE,
            ]
            .to_vec(),
        );
        Ok(WildernessAgilityCourseStatics { obstacles: Field::new(st_obstacles) })
    }
}
pub struct WildernessAgilityCourse {
    me: Weak<WildernessAgilityCourse>,
}
impl WildernessAgilityCourse {
    pub const GATE: i32 = 703;
    pub const SECOND_GATE: i32 = 704;
    pub const WILD_PIPE: i32 = 705;
    pub const WILD_ROPESWING: i32 = 706;
    pub const STONE: i32 = 707;
    pub const LEDGE: i32 = 708;
    pub const VINE: i32 = 709;
    pub const LAST_OBSTACLE: i32 = WildernessAgilityCourse::VINE;
    pub fn new(cx: &Cx) -> Result<Rc<WildernessAgilityCourse>> {
        Ok(Rc::new_cyclic(|me| WildernessAgilityCourse { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WildernessAgilityCourse> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// The ledge past its roll from {@code from} (WildernessAgilityCourse.java:149-162): before each step's wait the record
    /// names the next step, and it is cleared as the ledge ends.
    pub async fn ledge(cx: &Cx, player: Option<Player>, from: i32) -> Result<()> {
        match from {
            0 => {
                boundary_teleport(cx, player, point::location(cx, 296, 112)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 1)?;
                delay_none(cx).await?;
                nn(&player)?.message(cx, Some("and walk across"))?;
                boundary_teleport(cx, player, point::location(cx, 297, 112)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 2)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 298, 112)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 3)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 299, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 4)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 300, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 5)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 301, 111)?)?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                AgilityUtils::completed_obstacle(
                    cx,
                    player,
                    WildernessAgilityCourse::LEDGE,
                    cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                    WildernessAgilityCourse::LAST_OBSTACLE,
                    1500,
                )?;
                resumable_crossings::crossed(cx, player)?;
            }
            1 => {
                nn(&player)?.message(cx, Some("and walk across"))?;
                boundary_teleport(cx, player, point::location(cx, 297, 112)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 2)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 298, 112)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 3)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 299, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 4)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 300, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 5)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 301, 111)?)?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                AgilityUtils::completed_obstacle(
                    cx,
                    player,
                    WildernessAgilityCourse::LEDGE,
                    cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                    WildernessAgilityCourse::LAST_OBSTACLE,
                    1500,
                )?;
                resumable_crossings::crossed(cx, player)?;
            }
            2 => {
                boundary_teleport(cx, player, point::location(cx, 298, 112)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 3)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 299, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 4)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 300, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 5)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 301, 111)?)?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                AgilityUtils::completed_obstacle(
                    cx,
                    player,
                    WildernessAgilityCourse::LEDGE,
                    cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                    WildernessAgilityCourse::LAST_OBSTACLE,
                    1500,
                )?;
                resumable_crossings::crossed(cx, player)?;
            }
            3 => {
                boundary_teleport(cx, player, point::location(cx, 299, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 4)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 300, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 5)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 301, 111)?)?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                AgilityUtils::completed_obstacle(
                    cx,
                    player,
                    WildernessAgilityCourse::LEDGE,
                    cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                    WildernessAgilityCourse::LAST_OBSTACLE,
                    1500,
                )?;
                resumable_crossings::crossed(cx, player)?;
            }
            4 => {
                boundary_teleport(cx, player, point::location(cx, 300, 111)?)?;
                resumable_crossings::reached(cx, player, Crossing::WILDERNESS_LEDGE, 5)?;
                delay_none(cx).await?;
                boundary_teleport(cx, player, point::location(cx, 301, 111)?)?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                AgilityUtils::completed_obstacle(
                    cx,
                    player,
                    WildernessAgilityCourse::LEDGE,
                    cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                    WildernessAgilityCourse::LAST_OBSTACLE,
                    1500,
                )?;
                resumable_crossings::crossed(cx, player)?;
            }
            5 => {
                boundary_teleport(cx, player, point::location(cx, 301, 111)?)?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                AgilityUtils::completed_obstacle(
                    cx,
                    player,
                    WildernessAgilityCourse::LEDGE,
                    cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                    WildernessAgilityCourse::LAST_OBSTACLE,
                    1500,
                )?;
                resumable_crossings::crossed(cx, player)?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    pub fn succeed(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(formulae::calc_production_successful_legacy_i32_i32_bool_i32_i32(
            cx,
            52,
            get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)?,
            false,
            77,
            4,
        )?);
    }
    pub fn fail_rate(&self, cx: &Cx) -> Result<i32> {
        return Ok(random(cx, 1, 5)?);
    }
}
impl Resumer for WildernessAgilityCourse {
    fn crossings(&self, cx: &Cx) -> Result<Arr<Crossing>> {
        return Ok(arr![Crossing::WILDERNESS_LEDGE,]);
    }
    /// The ledge run on from a step a save caught it at, a deliberate deviation (design §2, D-resumable-crossings).
    fn resume<'a>(
        &'a self,
        cx: &'a Cx,
        player: Option<Player>,
        crossing: Crossing,
        step: i32,
        place: Point,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            WildernessAgilityCourse::ledge(cx, player, step).await?;
            Ok(())
        })
    }
}
impl OpLocTrigger for WildernessAgilityCourse {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(WildernessAgilityCourse::GATE),
                Obj::from(WildernessAgilityCourse::SECOND_GATE),
                Obj::from(WildernessAgilityCourse::WILD_PIPE),
                Obj::from(WildernessAgilityCourse::WILD_ROPESWING),
                Obj::from(WildernessAgilityCourse::STONE),
                Obj::from(WildernessAgilityCourse::LEDGE),
                Obj::from(WildernessAgilityCourse::VINE),
            ],
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let fail_rate: i32 = self.fail_rate(cx)?;
            if obj.get_id(cx)? == WildernessAgilityCourse::GATE {
                if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 52 {
                    player.message(cx, Some("You need an agility level of 52 to attempt balancing along the ridge"))?;
                    return Ok(());
                }
                player.message(cx, Some("You go through the gate and try to edge over the ridge"))?;
                delay(cx, 2).await?;
                teleport(cx, player, 298, 130)?;
                delay(cx, 2).await?;
                if fail_rate == 1 {
                    mes(cx, &["you lose your footing and fall into the wolf pit"])?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 300, 129)?;
                } else if fail_rate == 2 {
                    mes(cx, &["you lose your footing and fall into the wolf pit"])?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 296, 129)?;
                } else {
                    mes(cx, &["You skillfully balance across the ridge"])?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 298, 125)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                }
                return Ok(());
            } else if obj.get_id(cx)? == WildernessAgilityCourse::SECOND_GATE {
                player.message(cx, Some("You go through the gate and try to edge over the ridge"))?;
                delay(cx, 2).await?;
                teleport(cx, player, 298, 130)?;
                delay(cx, 2).await?;
                if fail_rate == 1 {
                    mes(cx, &["you lose your footing and fall into the wolf pit"])?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 300, 129)?;
                } else if fail_rate == 2 {
                    mes(cx, &["you lose your footing and fall into the wolf pit"])?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 296, 129)?;
                } else {
                    mes(cx, &["You skillfully balance across the ridge"])?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 298, 134)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                }
                return Ok(());
            }
            if nn(&config(cx)?)?.want_fatigue(cx)? {
                if ((nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                    && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?))
                    && (!in_array_object_objects(
                        cx,
                        Obj::from(obj.get_id(cx)?),
                        &[Obj::from(WildernessAgilityCourse::VINE)],
                    )?)
                {
                    player.message(cx, Some("you are too tired to train"))?;
                    return Ok(());
                }
            }
            let pass_obstacle: bool = self.succeed(cx, player)?;
            match obj.get_id(cx)? {
                WildernessAgilityCourse::WILD_PIPE => {
                    player.message(cx, Some("You squeeze through the pipe"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 294, 112)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                        WildernessAgilityCourse::LAST_OBSTACLE,
                        1500,
                    )?;
                    return Ok(());
                }
                WildernessAgilityCourse::WILD_ROPESWING => {
                    player.message(cx, Some("You grab the rope and try and swing across"))?;
                    delay(cx, 2).await?;
                    if pass_obstacle {
                        mes(cx, &["You skillfully swing across the hole"])?;
                        delay(cx, 3).await?;
                        boundary_teleport(cx, Some(player), point::location(cx, 292, 108)?)?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 100, true)?;
                        AgilityUtils::completed_obstacle(
                            cx,
                            Some(player),
                            obj.get_id(cx)?,
                            cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                            WildernessAgilityCourse::LAST_OBSTACLE,
                            1500,
                        )?;
                        return Ok(());
                    } else {
                        // 13 damage on 85hp.
                        // 11 damage on 73hp.
                        //
                        player.message(cx, Some("Your hands slip and you fall to the level below"))?;
                        delay(cx, 2).await?;
                    }
                    let damage: i32 = fastrsc_java::number::round(
                        ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.15,
                    ) as i32;
                    teleport(cx, player, 293, 2942)?;
                    player.message(cx, Some("You land painfully on the spikes"))?;
                    say(cx, Some(player), None, &["ouch"]).await?;
                    player.damage(cx, damage)?;
                    return Ok(());
                }
                WildernessAgilityCourse::STONE => {
                    player.message(cx, Some("you stand on the stepping stones"))?;
                    delay(cx, 2).await?;
                    if pass_obstacle {
                        boundary_teleport(cx, Some(player), point::location(cx, 293, 105)?)?;
                        delay_none(cx).await?;
                    } else {
                        player.message(cx, Some("Your lose your footing and land in the lava"))?;
                        teleport(cx, player, 292, 104)?;
                        let lava_damage: i32 = fastrsc_java::number::round(
                            ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.21,
                        ) as i32;
                        player.damage(cx, lava_damage)?;
                        return Ok(());
                    }
                    boundary_teleport(cx, Some(player), point::location(cx, 294, 104)?)?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 295, 104)?)?;
                    player.message(cx, Some("and walk across"))?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 296, 105)?)?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 297, 106)?)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                        WildernessAgilityCourse::LAST_OBSTACLE,
                        1500,
                    )?;
                    return Ok(());
                }
                WildernessAgilityCourse::LEDGE => {
                    player.message(cx, Some("you stand on the ledge"))?;
                    delay(cx, 2).await?;
                    if pass_obstacle {
                        WildernessAgilityCourse::ledge(cx, Some(player), 0).await?;
                    } else {
                        player.message(cx, Some("you lose your footing and fall to the level below"))?;
                        delay(cx, 2).await?;
                        let ledge_damage: i32 = fastrsc_java::number::round(
                            ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.25,
                        ) as i32;
                        teleport(cx, player, 298, 2945)?;
                        player.message(cx, Some("You land painfully on the spikes"))?;
                        say(cx, Some(player), None, &["ouch"]).await?;
                        player.damage(cx, ledge_damage)?;
                    }
                    return Ok(());
                }
                WildernessAgilityCourse::VINE => {
                    player.message(cx, Some("You climb up the cliff"))?;
                    delay(cx, 2).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 305, 118)?)?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 304, 119)?)?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 304, 120)?)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?; // COMPLETION OF THE COURSE.
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<WildernessAgilityCourseStatics>()?.obstacles.get(),
                        WildernessAgilityCourse::LAST_OBSTACLE,
                        1500,
                    )?;
                    return Ok(());
                }
                _ => {}
            }
            Ok(())
        })
    }
}
