// Translated from fastrsc/content/plugins/authentic/minigames/gnomeball/GnomeBall.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::minigames::gnomeball::gnome_field::GnomeField;
use crate::plugins::authentic::minigames::gnomeball::gnome_field::Zone;
use crate::plugins::authentic::minigames::gnomeball::gnome_npcs::GnomeNpcs;
use fastrsc_content_api::api::constants::ironman_mode::IronmanMode;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::rsc::impl_::projectile::ball_projectile_event::BallProjectileEvent;
use fastrsc_content_api::api::event::rsc::impl_::projectile::ball_projectile_event::BallProjectileEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_gate;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::plugins::triggers::use_player_trigger::UsePlayerTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_api::rt::detached;

/// The static fields of `GnomeBall` that are no constants, one set per world.
pub struct GnomeBallStatics {
    pub scores_xp: Field<Arr<Arr<i32>>>,
}
impl Statics for GnomeBallStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_scores_xp: Arr<Arr<i32>> = arr![arr![20, 30, 35, 40, 220,], arr![40, 50, 60, 70, 220,],];
        Ok(GnomeBallStatics { scores_xp: Field::new(st_scores_xp) })
    }
}
pub struct GnomeBall {
    me: Weak<GnomeBall>,
}
impl GnomeBall {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeBall>> {
        Ok(Rc::new_cyclic(|me| GnomeBall { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeBall> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn cheer_leader_celebrate(&self, cx: &Cx, player: Player, n: Option<Npc>) -> Result<()> {
        match data_conversions::random(cx, 0, 2)? {
            0 => {
                npcsay(cx, Some(player), n, &["yeah", "good goal"]).await?;
            }
            1 => {
                npcsay(cx, Some(player), n, &["yahoo", "go go traveller"]).await?;
            }
            2 => {
                npcsay(cx, Some(player), n, &["yeah baby", "gimme a g, gimme an o, gimme an a, gimme an l"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub fn load_if_not_memory(&self, cx: &Cx, player: Player, cache_name: String) -> Result<()> {
        //load from player cache if not present in memory
        if (player.get_attribute::<i32>(cx, &cache_name, Some(-1))? == Some((-1)))
            && player.get_cache(cx)?.has_key(cx, Some(&cache_name))?
        {
            player.set_attribute(cx, &cache_name, Obj::from(player.get_cache(cx)?.get_int(cx, &cache_name)?))?;
        } else if player.get_attribute::<i32>(cx, &cache_name, Some(-1))? == Some((-1)) {
            player.set_attribute(cx, &cache_name, Obj::from(0))?;
        }
        Ok(())
    }
    pub fn handle_score(&self, cx: &Cx, player: Player, score_zone: i32) -> Result<()> {
        let mut total_xp: i32 = 0;
        let mut total_goals: i32 = 1;
        if player.get_cache(cx)?.has_key(cx, Some("gnomeball_total_goals"))? {
            total_goals += player.get_cache(cx)?.get_int(cx, "gnomeball_total_goals")?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("gnomeball_xp"))? {
            total_xp += player.get_cache(cx)?.get_int(cx, "gnomeball_xp")?;
        }
        self.load_if_not_memory(cx, player, "gnomeball_goals".to_string())?;
        let prev_goal_count: i32 = nn(&player.get_attribute::<i32>(cx, "gnomeball_goals", Some(0))?)?;
        player.inc_exp(
            cx,
            skill::ranged(cx)?.id(cx)?,
            cx.statics::<GnomeBallStatics>()?.scores_xp.get().get(score_zone)?.get(prev_goal_count)?,
            true,
        )?;
        player.inc_exp(
            cx,
            skill::agility(cx)?.id(cx)?,
            cx.statics::<GnomeBallStatics>()?.scores_xp.get().get(score_zone)?.get(prev_goal_count)?,
            true,
        )?;
        total_xp += cx.statics::<GnomeBallStatics>()?.scores_xp.get().get(score_zone)?.get(prev_goal_count)?;
        self.show_score_window(cx, player, prev_goal_count + 1)?;
        if (prev_goal_count + 1) == 5 {
            action_sender::send_tele_bubble(cx, Some(player), player.get_x(cx)?, player.get_y(cx)?, true)?;
        }
        player.set_attribute(cx, "gnomeball_goals", Obj::from((prev_goal_count + 1) % 5))?;
        player.get_cache(cx)?.set(cx, "gnomeball_xp", total_xp)?;
        player.get_cache(cx)?.set(cx, "gnomeball_total_goals", total_goals)?;
        Ok(())
    }
    pub fn show_score_window(&self, cx: &Cx, player: Player, goal_num: i32) -> Result<()> {
        let mut text: String = "@yel@goal".to_string();
        if goal_num > 1 {
            text = format!("{} {}", text.clone(), goal_num);
        }
        if goal_num == 5 {
            text = format!("{}{}", text.clone(), "% %Well Done% %@red@Agility Bonus".to_string());
        }
        action_sender::send_box(cx, Some(player), &text, false)?;
        Ok(())
    }
}
impl MiniGameInterface for GnomeBall {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::GNOME_BALL);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Gnome Ball (members)".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        Ok(())
        //mini-game complete handled already
    }
}
impl OpInvTrigger for GnomeBall {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let player_zone: Zone = nn(&GnomeField::get_instance(cx)?)?.resolve_position_to_zone(cx, player)?;
            if player_zone == Zone::ZONE_NO_PASS {
                player.message(cx, Some("you can't make the pass from here"))?;
            } else if player_zone == Zone::ZONE_PASS {
                let mut gnome_team: Option<Npc> = None;
                if player.get_y(cx)? <= 449 {
                    gnome_team = ifnearvisnpc(cx, Some(player), GnomeNpcs::GNOME_BALLER_NORTH, 10)?;
                } else {
                    gnome_team = ifnearvisnpc(cx, Some(player), GnomeNpcs::GNOME_BALLER_SOUTH, 10)?;
                }
                if gnome_team.is_some() {
                    GnomeNpcs::pass_to_team(cx, player, gnome_team).await?;
                }
            } else if (player_zone == Zone::ZONE_1XP_OUTER) || (player_zone == Zone::ZONE_1XP_INNER) {
                player.set_attribute(cx, "throwing_ball_game", Obj::from(true))?;
                let goalie: Option<Npc> = ifnearvisnpc(cx, Some(player), GnomeNpcs::GOALIE, 15)?;
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        BallProjectileEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            player.into(),
                            goalie.map(Into::into),
                            3,
                            Rc::new(GnomeBallAnon1 { outer: self.rc() }),
                        )?
                        .into(),
                    ),
                )?;
                //logic to try to score from 1xp
                thinkbubble(cx, Some(Item::new(cx, ItemId::GNOME_BALL.id())?))?;
                mes(cx, &["you throw the ball at the goal"])?;
                delay(cx, 3).await?;
                // The ball may be gone by the end of the throw, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GNOME_BALL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let random: i32 = data_conversions::random(cx, 0, 4)?;
                if random < (2 + (if player_zone == Zone::ZONE_1XP_INNER { 2 } else { 0 })) {
                    mes(cx, &["it flys through the net..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["into the hands of the goal catcher"])?;
                    delay(cx, 3).await?;
                    let cheerleader: Option<Npc> = ifnearvisnpc(cx, Some(player), GnomeNpcs::CHEERLEADER, 10)?;
                    if cheerleader.is_some() {
                        self.cheer_leader_celebrate(cx, player, cheerleader).await?;
                    }
                    self.handle_score(cx, player, 0)?;
                } else {
                    if (data_conversions::random(cx, 0, 2)? < 2) || (player_zone == Zone::ZONE_1XP_OUTER) {
                        mes(cx, &["the ball flys way over the net"])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["the ball just misses the net"])?;
                        delay(cx, 3).await?;
                    }
                }
            } else if (player_zone == Zone::ZONE_2XP_OUTER) || (player_zone == Zone::ZONE_2XP_INNER) {
                player.set_attribute(cx, "throwing_ball_game", Obj::from(true))?;
                let goalie: Option<Npc> = ifnearvisnpc(cx, Some(player), GnomeNpcs::GOALIE, 15)?;
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        BallProjectileEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            player.into(),
                            goalie.map(Into::into),
                            3,
                            Rc::new(GnomeBallAnon2 { outer: self.rc() }),
                        )?
                        .into(),
                    ),
                )?;
                //logic to try to score from 2xp
                thinkbubble(cx, Some(Item::new(cx, ItemId::GNOME_BALL.id())?))?;
                mes(cx, &["you throw the ball at the goal"])?;
                delay(cx, 3).await?;
                // The ball may be gone by the end of the throw, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GNOME_BALL.id())?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let random: i32 = data_conversions::random(cx, 0, 9)?;
                if random < (4 + (if player_zone == Zone::ZONE_2XP_INNER { 2 } else { 0 })) {
                    mes(cx, &["it flys through the net..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["into the hands of the goal catcher"])?;
                    delay(cx, 3).await?;
                    let cheerleader: Option<Npc> = ifnearvisnpc(cx, Some(player), GnomeNpcs::CHEERLEADER, 10)?;
                    if cheerleader.is_some() {
                        self.cheer_leader_celebrate(cx, player, cheerleader).await?;
                    }
                    self.handle_score(cx, player, 1)?;
                } else {
                    if (data_conversions::random(cx, 0, 2)? < 2) || (player_zone == Zone::ZONE_2XP_OUTER) {
                        mes(cx, &["you miss by a mile!"])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["the ball flys way over the net"])?;
                        delay(cx, 3).await?;
                    }
                }
            } else if (player_zone == Zone::ZONE_NOT_VISIBLE) || (player_zone == Zone::ZONE_OUTSIDE_THROWABLE) {
                thinkbubble(cx, Some(Item::new(cx, ItemId::GNOME_BALL.id())?))?;
                mes(cx, &["you throw the ball at the goal"])?;
                delay(cx, 3).await?;
                mes(cx, &["you miss by a mile!"])?;
                delay(cx, 3).await?;
                mes(cx, &["maybe you should try playing on the pitch!"])?;
                delay(cx, 3).await?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::GNOME_BALL.id());
    }
}
impl OpLocTrigger for GnomeBall {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 702);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 702 {
                if (player.get_y(cx)? > 456)
                    || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOME_BALL.id(), Some(false))?)
                {
                    player.message(cx, Some("you open the gate"))?;
                    player.message(cx, Some("and walk through"))?;
                    do_gate(cx, player, obj, 357).await?;
                } else {
                    player.message(cx, Some("you have to leave the ball here"))?;
                }
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for GnomeBall {
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_id(cx)? == ItemId::GNOME_BALL.id() {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GNOME_BALL.id(), Some(false))? {
                    mes(cx, &["you can only carry one ball at a time"])?;
                    delay(cx, 2).await?;
                    mes(cx, &["otherwise it would be too easy"])?;
                    delay(cx, 2).await?;
                } else {
                    player.get_world(cx)?.unregister_item(cx, Some(item))?;
                    give(cx, Some(player), ItemId::GNOME_BALL.id(), 1)?;
                }
            }
            Ok(())
        })
    }
    fn block_take_obj(&self, cx: &Cx, player: Player, item: GroundItem) -> Result<bool> {
        return Ok(item.get_id(cx)? == ItemId::GNOME_BALL.id());
    }
}
impl UsePlayerTrigger for GnomeBall {
    fn on_use_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        other_player: Player,
        item: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::GNOME_BALL.id() {
                if ((other_player.is_iron_man(cx, IronmanMode::Ironman.id())?
                    || other_player.is_iron_man(cx, IronmanMode::Ultimate.id())?)
                    || other_player.is_iron_man(cx, IronmanMode::Hardcore.id())?)
                    || other_player.is_iron_man(cx, IronmanMode::Transfer.id())?
                {
                    player.message(
                        cx,
                        Some(&format!(
                            "{} is an Ironman. {} stands alone.",
                            other_player.get_username(cx)?,
                            (if other_player.is_male(cx)? { "He".to_string() } else { "She".to_string() })
                        )),
                    )?;
                } else {
                    // does not matter where the players are at, neither in the field or wild,
                    // nor if they have free inventory space
                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            BallProjectileEvent::new_with(
                                cx,
                                player.get_world(cx)?,
                                player.into(),
                                Some(other_player.into()),
                                3,
                                Rc::new(GnomeBallAnon3 {
                                    outer: self.rc(),
                                    other_player: other_player.clone(),
                                    item: item.clone(),
                                    player: player.clone(),
                                }),
                            )?
                            .into(),
                        ),
                    )?;
                }
            }
            Ok(())
        })
    }
    fn block_use_player(&self, cx: &Cx, player: Player, other_player: Player, item: Item) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::GNOME_BALL.id());
    }
}
pub struct GnomeBallAnon1 {
    outer: Rc<GnomeBall>,
}
impl BallProjectileEventHooks for GnomeBallAnon1 {
    fn do_spell(&self, cx: &Cx, this: BallProjectileEvent) -> Result<()> {
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeBall$2"
    }
}
pub struct GnomeBallAnon2 {
    outer: Rc<GnomeBall>,
}
impl BallProjectileEventHooks for GnomeBallAnon2 {
    fn do_spell(&self, cx: &Cx, this: BallProjectileEvent) -> Result<()> {
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeBall$3"
    }
}
pub struct GnomeBallAnon3 {
    outer: Rc<GnomeBall>,
    other_player: Player,
    item: Item,
    player: Player,
}
impl BallProjectileEventHooks for GnomeBallAnon3 {
    fn do_spell(&self, cx: &Cx, this: BallProjectileEvent) -> Result<()> {
        if self.other_player.is_player(cx)? {
            // The catcher may have left the world before the ball lands, a deliberate deviation (design §2, U180).
            if self.other_player.is_removed(cx)? {
                return Ok(());
            }
            // The ball may be gone by the time it lands, a deliberate deviation (design §2, U179).
            if self.player.get_carried_items(cx)?.remove(cx, Some(self.item))? == ((-1) as i64) {
                return Ok(());
            }
            self.player.message(cx, Some("you throw the ball"))?;
            // only the shops interface is reset is closed if they are accessing it
            if self.other_player.accessing_shop(cx)? {
                self.other_player.reset_shop(cx)?;
            }
            let _ = self.other_player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(self.item))?;
            self.other_player
                .message(cx, Some(&format!("Warning! {} is shooting at you!", self.player.get_username(cx)?)))?;
            self.other_player.message(cx, Some("you catch the ball"))?;
            detached::say(cx, self.player, "good catch")?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeBall$1"
    }
}
