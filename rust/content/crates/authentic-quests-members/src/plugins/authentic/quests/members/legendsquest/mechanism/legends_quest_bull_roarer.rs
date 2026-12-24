// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/mechanism/LegendsQuestBullRoarer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::event::delayed_event::DelayedEvent;
use fastrsc_content_api::api::event::delayed_event::DelayedEventHooks;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc_player_i32_i32s;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npc_walk_from_player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_api::rt::detached;

/// The static fields of `LegendsQuestBullRoarer` that are no constants, one set per world.
pub struct LegendsQuestBullRoarerStatics {
    pub logger: Field<Logger>,
}
impl Statics for LegendsQuestBullRoarerStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"LegendsQuestBullRoarer".to_string())?;
        Ok(LegendsQuestBullRoarerStatics { logger: Field::new(st_logger) })
    }
}
pub struct LegendsQuestBullRoarer {
    me: Weak<LegendsQuestBullRoarer>,
}
impl LegendsQuestBullRoarer {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestBullRoarer>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestBullRoarer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestBullRoarer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn in_kharazi_jungle(&self, cx: &Cx, player: Option<Player>) -> Result<bool> {
        return Ok(nn(&nn(&player)?.get_location(cx)?)?.in_bounds(cx, 338, 869, 477, 908)?);
    }
    pub async fn attract_natives(&self, cx: &Cx, player: Player) -> Result<()> {
        let control_random: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 4)?;
        if control_random == 0 {
            mes(cx, &["...but nothing else much seems to happen."])?;
            delay(cx, 2).await?;
        } else if (control_random >= 1) && (control_random <= 2) {
            mes(cx, &["...and a tall, dark, charismatic looking native approaches you."])?;
            delay(cx, 2).await?;
            let mut gujuo: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::GUJUO.id(), 15)?;
            if gujuo.is_none() {
                gujuo = addnpc_world_i32_i32_i32(
                    cx,
                    player.get_world(cx)?,
                    NpcId::GUJUO.id(),
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                )?;
                self.delayed_remove_gujuo(cx, Some(player), gujuo)?;
            }
            if gujuo.is_some() {
                nn(&gujuo)?.reset_path(cx)?;
                nn(&gujuo)?.teleport(cx, player.get_x(cx)?, player.get_y(cx)?)?;
                nn(&gujuo)?.initialize_talk_script(cx, player)?;
                delay_none(cx).await?;
                npc_walk_from_player(cx, player, gujuo)?;
            }
        } else if control_random == 3 {
            let native_npc: Option<Npc> = ifnearvisnpc_player_i32_i32s(
                cx,
                player,
                5,
                &[
                    NpcId::OOMLIE_BIRD.id(),
                    NpcId::KARAMJA_WOLF.id(),
                    NpcId::JUNGLE_SPIDER.id(),
                    NpcId::JUNGLE_SAVAGE.id(),
                ],
            )?;
            if native_npc.is_some() {
                mes(
                    cx,
                    &[format!(
                        "...and a nearby {} takes a sudden dislike to you.",
                        jstr(
                            &(if nn(&nn(&nn(&native_npc)?.get_def(cx)?)?.get_name(cx)?)?.contains("bird") {
                                nn(&nn(&native_npc)?.get_def(cx)?)?.get_name(cx)?
                            } else {
                                Some(format!(
                                    "Kharazi {}",
                                    fastrsc_java::string::to_lower_case(&nn(
                                        &nn(&nn(&native_npc)?.get_def(cx)?)?.get_name(cx)?
                                    )?)
                                ))
                            })
                        )
                    )
                    .as_str()],
                )?;
                delay(cx, 2).await?;
                nn(&native_npc)?.set_chasing(cx, Some(player))?;
                mes(cx, &["And attacks..."])?;
                delay_none(cx).await?;
            } else {
                Box::pin(self.attract_natives(cx, player)).await?;
            }
        }
        Ok(())
    }
    pub fn delayed_remove_gujuo(&self, cx: &Cx, player: Option<Player>, n: Option<Npc>) -> Result<()> {
        let caught1: Result<()> = (|| -> Result<()> {
            nn(&player)?.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                cx,
                Some(
                    DelayedEvent::new_with(
                        cx,
                        nn(&player)?.get_world(cx)?,
                        None,
                        (TimeUnit::SECONDS.to_millis(cx, 150)? as i32) as i64,
                        "Delayed Remove Gujuo",
                        Rc::new(LegendsQuestBullRoarerAnon1 { outer: self.rc(), player: player.clone(), n: n.clone() }),
                    )?
                    .into(),
                ),
            )?;
            Ok(())
        })();
        if let Err(e) = caught1 {
            if e.is(Throwable::Exception) {
                cx.statics::<LegendsQuestBullRoarerStatics>()?.logger.get().catching(cx, e.clone())?;
            } else {
                return Err(e);
            }
        }
        Ok(())
    }
}
impl OpInvTrigger for LegendsQuestBullRoarer {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::BULL_ROARER.id());
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::BULL_ROARER.id() {
                mes(cx, &["You start to swing the bullroarer above your head."])?;
                delay(cx, 2).await?;
                mes(cx, &["You feel a bit silly at first, but soon it makes an interesting sound."])?;
                delay(cx, 2).await?;
                if self.in_kharazi_jungle(cx, Some(player))? {
                    mes(cx, &["You see some movement in the trees..."])?;
                    delay(cx, 2).await?;
                    self.attract_natives(cx, player).await?;
                } else {
                    mes(cx, &["Nothing much seems to happen though."])?;
                    delay(cx, 2).await?;
                    let forester: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::JUNGLE_FORESTER.id(), 10)?;
                    if forester.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            forester,
                            &[
                                "You might like to use that when you get into the ",
                                "Kharazi jungle, it might attract more natives...",
                            ],
                        )
                        .await?;
                    }
                }
            }
            Ok(())
        })
    }
}
pub struct LegendsQuestBullRoarerAnon2 {
    outer: Rc<LegendsQuestBullRoarer>,
    player: Option<Player>,
    n: Option<Npc>,
}
impl SingleEventHooks for LegendsQuestBullRoarerAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        if self.player.is_some() {
            nn(&self.player)?
                .message(cx, Some("Gujuo disapears into the Kharazi jungle as swiftly as he appeared..."))?;
        }
        if self.n.is_some() {
            nn(&self.n)?.remove(cx)?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestBullRoarer$1$1"
    }
}
pub struct LegendsQuestBullRoarerAnon1 {
    outer: Rc<LegendsQuestBullRoarer>,
    player: Option<Player>,
    n: Option<Npc>,
}
impl DelayedEventHooks for LegendsQuestBullRoarerAnon1 {
    fn run(&self, cx: &Cx, this: DelayedEvent) -> Result<()> {
        if (!nn(&self.player)?.is_logged_in(cx)?) || nn(&self.player)?.is_removed(cx)? {
            nn(&self.n)?.remove(cx)?;
            this.stop(cx)?;
            return Ok(());
        }
        if nn(&self.n)?.is_removed(cx)? {
            this.stop(cx)?;
            return Ok(());
        }
        if !self.outer.in_kharazi_jungle(cx, self.player)? {
            nn(&self.n)?.remove(cx)?;
            this.stop(cx)?;
            return Ok(());
        }
        let yell: i32 = data_conversions::random(&cx.detached(), 0, 3)?;
        if yell == 0 {
            detached::npcsay(cx, self.player, self.n, &["I am tired Bwana, I must go and rest..."])?;
        }
        if yell == 1 {
            detached::npcsay(cx, self.player, self.n, &["I must visit my people now..."])?;
        } else if yell == 2 {
            detached::npcsay(cx, self.player, self.n, &["I must go and hunt now Bwana.."])?;
        } else if yell == 3 {
            detached::npcsay(cx, self.player, self.n, &["I have to collect herbs now Bwana..."])?;
        } else {
            detached::npcsay(cx, self.player, self.n, &["I have work to do Bwana, I may see you again..."])?;
        }
        this.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                SingleEvent::new_with(
                    cx,
                    nn(&self.player)?.get_world(cx)?,
                    None,
                    nn(&self.n)?.get_config(cx)?.game_tick(cx)? * 3,
                    "Legends Quest Gujuo Disappears",
                    Rc::new(LegendsQuestBullRoarerAnon2 {
                        outer: self.outer.clone(),
                        player: self.player.clone(),
                        n: self.n.clone(),
                    }),
                )?
                .into(),
            ),
        )?;
        this.stop(cx)?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestBullRoarer$1"
    }
}
