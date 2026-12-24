// Translated from fastrsc/content/plugins/authentic/skills/agility/GnomeAgilityCourse.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::skills::agility::agility_utils::AgilityUtils;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::boundary_teleport;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::lowestnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `GnomeAgilityCourse` that are no constants, one set per world.
pub struct GnomeAgilityCourseStatics {
    //private static int[] obstacleOrder = {BALANCE_LOG, NET, WATCH_TOWER, ROPE_SWING, LANDING, SECOND_NET, PIPE};
    pub obstacles: Field<Set<i32>>,
}
impl Statics for GnomeAgilityCourseStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_obstacles: Set<i32> = Set::from_vec(
            list![
                GnomeAgilityCourse::BALANCE_LOG,
                GnomeAgilityCourse::NET,
                GnomeAgilityCourse::WATCH_TOWER,
                GnomeAgilityCourse::ROPE_SWING,
                GnomeAgilityCourse::LANDING,
                GnomeAgilityCourse::SECOND_NET,
            ]
            .to_vec(),
        );
        Ok(GnomeAgilityCourseStatics { obstacles: Field::new(st_obstacles) })
    }
}
pub struct GnomeAgilityCourse {
    me: Weak<GnomeAgilityCourse>,
}
impl GnomeAgilityCourse {
    pub const BALANCE_LOG: i32 = 655;
    pub const NET: i32 = 647;
    pub const WATCH_TOWER: i32 = 648;
    pub const ROPE_SWING: i32 = 650;
    pub const LANDING: i32 = 649;
    pub const SECOND_NET: i32 = 653;
    pub const PIPE: i32 = 654;
    pub const LAST_OBSTACLE: i32 = GnomeAgilityCourse::PIPE;
    pub fn new(cx: &Cx) -> Result<Rc<GnomeAgilityCourse>> {
        Ok(Rc::new_cyclic(|me| GnomeAgilityCourse { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeAgilityCourse> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for GnomeAgilityCourse {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(GnomeAgilityCourse::BALANCE_LOG),
                Obj::from(GnomeAgilityCourse::NET),
                Obj::from(GnomeAgilityCourse::WATCH_TOWER),
                Obj::from(GnomeAgilityCourse::ROPE_SWING),
                Obj::from(GnomeAgilityCourse::LANDING),
                Obj::from(GnomeAgilityCourse::SECOND_NET),
                Obj::from(GnomeAgilityCourse::PIPE),
            ],
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.want_fatigue(cx)? {
                if ((nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                    && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?))
                    && (!in_array_object_objects(
                        cx,
                        Obj::from(obj.get_id(cx)?),
                        &[
                            Obj::from(GnomeAgilityCourse::WATCH_TOWER),
                            Obj::from(GnomeAgilityCourse::ROPE_SWING),
                            Obj::from(GnomeAgilityCourse::LANDING),
                        ],
                    )?)
                {
                    player.message(cx, Some("you are too tired to train"))?;
                    return Ok(());
                }
            }
            let mut gnome_trainer: Option<Npc> = None;
            match obj.get_id(cx)? {
                GnomeAgilityCourse::BALANCE_LOG => {
                    player.message(cx, Some("you stand on the slippery log"))?;
                    boundary_teleport(cx, Some(player), point::location(cx, 692, 494)?)?;
                    delay_none(cx).await?;
                    teleport(cx, player, 692, 495)?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 692, 496)?)?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 692, 497)?)?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 692, 498)?)?;
                    delay_none(cx).await?;
                    boundary_teleport(cx, Some(player), point::location(cx, 692, 499)?)?;
                    delay_none(cx).await?;
                    player.message(cx, Some("and walk across"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        GnomeAgilityCourse::LAST_OBSTACLE,
                        150,
                    )?;
                    return Ok(());
                }
                GnomeAgilityCourse::NET => {
                    gnome_trainer = ifnearvisnpc(cx, Some(player), NpcId::GNOME_TRAINER_STARTINGNET.id(), 10)?;
                    if gnome_trainer.is_some()
                        && (!AgilityUtils::has_done_obstacle(
                            cx,
                            player,
                            GnomeAgilityCourse::NET,
                            cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        )?)
                    {
                        npcsay(cx, Some(player), gnome_trainer, &["move it, move it, move it"]).await?;
                    }
                    player.message(cx, Some("you climb the net"))?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 692, 1448)?;
                    player.message(cx, Some("and pull yourself onto the platform"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        GnomeAgilityCourse::LAST_OBSTACLE,
                        150,
                    )?;
                    return Ok(());
                }
                GnomeAgilityCourse::WATCH_TOWER => {
                    gnome_trainer = ifnearvisnpc(cx, Some(player), NpcId::GNOME_TRAINER_PLATFORM.id(), 10)?;
                    if gnome_trainer.is_some()
                        && (!AgilityUtils::has_done_obstacle(
                            cx,
                            player,
                            GnomeAgilityCourse::WATCH_TOWER,
                            cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        )?)
                    {
                        npcsay(cx, Some(player), gnome_trainer, &["that's it, straight up, no messing around"]).await?;
                    }
                    player.message(cx, Some("you pull yourself up the tree"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 693, 2394)?;
                    player.message(cx, Some("to the platform above"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        GnomeAgilityCourse::LAST_OBSTACLE,
                        150,
                    )?;
                    return Ok(());
                }
                GnomeAgilityCourse::ROPE_SWING => {
                    player.message(cx, Some("you reach out and grab the rope swing"))?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("you hold on tight"))?;
                    delay(cx, 4).await?;
                    teleport(cx, player, 685, 2396)?;
                    player.message(cx, Some("and swing to the oppisite platform"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        GnomeAgilityCourse::LAST_OBSTACLE,
                        150,
                    )?;
                    return Ok(());
                }
                GnomeAgilityCourse::LANDING => {
                    player.message(cx, Some("you hang down from the tower"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 683, 506)?;
                    player.message(cx, Some("and drop to the floor"))?;
                    say(cx, Some(player), None, &["ooof"]).await?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        GnomeAgilityCourse::LAST_OBSTACLE,
                        150,
                    )?;
                    return Ok(());
                }
                GnomeAgilityCourse::SECOND_NET => {
                    // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 8 tiles, as the
                    // recordings show.
                    gnome_trainer = lowestnearvisnpc(cx, player, NpcId::GNOME_TRAINER_ENDINGNET.id(), 8)?;
                    if gnome_trainer.is_some()
                        && (!AgilityUtils::has_done_obstacle(
                            cx,
                            player,
                            GnomeAgilityCourse::SECOND_NET,
                            cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        )?)
                    {
                        npcsay(cx, Some(player), gnome_trainer, &["my granny can move faster than you"]).await?;
                    }
                    player.message(cx, Some("you take a few steps back"))?;
                    delay_none(cx).await?;
                    player.set_location(cx, point::location(cx, 683, 505)?)?;
                    player.message(cx, Some("and run towards the net"))?;
                    delay_none(cx).await?;
                    teleport(cx, player, 683, 501)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        GnomeAgilityCourse::LAST_OBSTACLE,
                        150,
                    )?;
                    return Ok(());
                }
                GnomeAgilityCourse::PIPE => {
                    mes(cx, &["you squeeze into the pipe"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["and shuffle down into it"])?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 683, 494)?;
                    // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 8 tiles, as the
                    // recordings show.
                    gnome_trainer = lowestnearvisnpc(cx, player, NpcId::GNOME_TRAINER_ENTRANCE.id(), 8)?;
                    if gnome_trainer.is_some()
                        && (!AgilityUtils::has_done_obstacle(
                            cx,
                            player,
                            GnomeAgilityCourse::PIPE,
                            cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        )?)
                    {
                        npcsay(cx, Some(player), gnome_trainer, &["that's the way, well done"]).await?;
                    }
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                    AgilityUtils::completed_obstacle(
                        cx,
                        Some(player),
                        obj.get_id(cx)?,
                        cx.statics::<GnomeAgilityCourseStatics>()?.obstacles.get(),
                        GnomeAgilityCourse::LAST_OBSTACLE,
                        150,
                    )?;
                    return Ok(());
                }
                _ => {}
            }
            Ok(())
        })
    }
}
