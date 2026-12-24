// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/obstacles/UndergroundPassObstaclesMap3.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::delayed_event::DelayedEvent;
use fastrsc_content_api::api::event::delayed_event::DelayedEventHooks;
use fastrsc_content_api::api::event::rsc::duplication_strategy::DuplicationStrategy;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::entity::update::chat_message::ChatMessage;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::world::area::Area;
use fastrsc_content_api::api::model::world::areas;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::changeloc_game_object_game_object;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::ext::org::apache::logging::log4j::log_manager;
use fastrsc_content_api::ext::org::apache::logging::log4j::logger::Logger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `UndergroundPassObstaclesMap3` that are no constants, one set per world.
pub struct UndergroundPassObstaclesMap3Statics {
    pub logger: Field<Logger>,
    pub bound_area: Field<Area>,
}
impl Statics for UndergroundPassObstaclesMap3Statics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_logger: Logger = log_manager::get_logger(cx, &"UndergroundPassObstaclesMap3".to_string())?;
        #[allow(unused_mut)]
        let mut st_bound_area: Area = Area::new(cx, 794, 800, 3467, 3471)?;
        Ok(UndergroundPassObstaclesMap3Statics { logger: Field::new(st_logger), bound_area: Field::new(st_bound_area) })
    }
}
pub struct UndergroundPassObstaclesMap3 {
    me: Weak<UndergroundPassObstaclesMap3>,
    pub base_tick: Field<i32>,
}
impl UndergroundPassObstaclesMap3 {
    /// OBJECT IDs
    pub const CAGES: &'static [i32] = &[888, 887];
    pub const ZAMORAKIAN_TEMPLE_DOOR: i32 = 869;
    pub const DEMONS_CHEST_OPEN: i32 = 911;
    pub const DEMONS_CHEST_CLOSED: i32 = 912;
    pub const PIT_COORDS: &'static [i32] = &[802, 3469];
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassObstaclesMap3>> {
        #[allow(unused_mut)]
        let mut this_base_tick: i32 = 640;
        Ok(Rc::new_cyclic(|me| UndergroundPassObstaclesMap3 { me: me.clone(), base_tick: Field::new(this_base_tick) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassObstaclesMap3> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for UndergroundPassObstaclesMap3 {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap3::CAGES)))?
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap3::DEMONS_CHEST_CLOSED))
            || (obj.get_id(cx)? == UndergroundPassObstaclesMap3::ZAMORAKIAN_TEMPLE_DOOR));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(UndergroundPassObstaclesMap3::CAGES)))? {
                if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap3::CAGES).get(1)? {
                    player.message(cx, Some("the man seems to be entranced"))?;
                    mes(cx, &["the cage is locked"])?;
                    delay(cx, 3).await?;
                    let souless: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SOULESS_HUMAN.id(), 6)?;
                    if souless.is_some() {
                        npcsay(cx, Some(player), souless, &["kuluf ali monopiate"]).await?;
                    }
                    mes(cx, &["you search through the bottom of the cage"])?;
                    delay(cx, 3).await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("cons_on_doll"))? {
                        player.message(cx, Some("but the souless bieng bites into your arm"))?;
                        if player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::KLANKS_GAUNTLETS.id())?
                        {
                            player.message(cx, Some("klanks gaunlett protects you"))?;
                        } else {
                            player.damage(
                                cx,
                                (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 10) + 5,
                            )?;
                            say(cx, Some(player), None, &["aaarrgghh"]).await?;
                        }
                    }
                    if (!player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::IBANS_CONSCIENCE.id(),
                        Some(false),
                    )?) && (!player.get_cache(cx)?.has_key(cx, Some("cons_on_doll"))?)
                    {
                        player.message(cx, Some("you find the remains of a dove"))?;
                        give(cx, Some(player), ItemId::IBANS_CONSCIENCE.id(), 1)?;
                    } else {
                        //kosher was separated lol
                        if player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::KLANKS_GAUNTLETS.id())?
                        {
                            player.message(cx, Some("but you find find nothing"))?;
                        } else {
                            player.message(cx, Some("you find nothing"))?;
                        }
                    }
                } else if obj.get_id(cx)? == Arr::of(UndergroundPassObstaclesMap3::CAGES).get(0)? {
                    player.message(cx, Some("the man seems to be entranced"))?;
                    mes(cx, &["the cage is locked"])?;
                    delay(cx, 3).await?;
                    let souless: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::SOULESS_HUMAN.id(), 6)?;
                    if souless.is_some() {
                        npcsay(cx, Some(player), souless, &["kuluf ali monopiate"]).await?;
                    }
                    mes(cx, &["you search through the bottom of the cage"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("but the souless bieng bites into your arm"))?;
                    if player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::KLANKS_GAUNTLETS.id())?
                    {
                        player.message(cx, Some("klanks gaunlett protects you"))?;
                        player.message(cx, Some("but you find find nothing"))?;
                    } else {
                        player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 10) + 5)?;
                        say(cx, Some(player), None, &["aaarrgghh"]).await?;
                        player.message(cx, Some("you find nothing"))?;
                    }
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap3::DEMONS_CHEST_CLOSED {
                mes(cx, &["you attempt to open the chest"])?;
                delay(cx, 3).await?;
                if ((player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::AMULET_OF_OTHAINIAN.id(),
                    Some(false),
                )? && player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::AMULET_OF_DOOMION.id(),
                    Some(false),
                )?) && player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::AMULET_OF_HOLTHION.id(),
                    Some(false),
                )?) && (!player.get_cache(cx)?.has_key(cx, Some("shadow_on_doll"))?)
                {
                    mes(cx, &["the three amulets glow red in your satchel"])?;
                    delay(cx, 3).await?;
                    // The amulets may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                    if ((!ifheld(cx, player, ItemId::AMULET_OF_OTHAINIAN.id(), 1)?)
                        || (!ifheld(cx, player, ItemId::AMULET_OF_DOOMION.id(), 1)?))
                        || (!ifheld(cx, player, ItemId::AMULET_OF_HOLTHION.id(), 1)?)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::AMULET_OF_OTHAINIAN.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::AMULET_OF_DOOMION.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::AMULET_OF_HOLTHION.id())?))?;
                    player.message(cx, Some("you place them on the chest and the chest opens"))?;
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            UndergroundPassObstaclesMap3::DEMONS_CHEST_OPEN,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    addloc(
                        cx,
                        obj.get_world(cx)?,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 2000)? as i32,
                    )?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("inside you find a strange dark liquid"))?;
                    give(cx, Some(player), ItemId::IBANS_SHADOW.id(), 1)?;
                } else {
                    player.message(cx, Some("but it's magically sealed"))?;
                }
            } else if obj.get_id(cx)? == UndergroundPassObstaclesMap3::ZAMORAKIAN_TEMPLE_DOOR {
                if player.get_x(cx)? <= 792 {
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                        == (-1))
                        && (!nn(&config(cx)?)?.locked_post_quest_regions_accessible(cx)?)
                    {
                        mes(cx, &["the temple is in ruins..."])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("...you cannot enter"))?;
                        return Ok(());
                    }
                    if player
                        .get_carried_items(cx)?
                        .get_equipment(cx)?
                        .has_equipped(cx, ItemId::ROBE_OF_ZAMORAK_TOP.id())?
                        && player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::ROBE_OF_ZAMORAK_BOTTOM.id())?
                    {
                        changeloc_game_object_game_object(
                            cx,
                            Some(obj),
                            Some(GameObject::new(
                                cx,
                                obj.get_world(cx)?,
                                obj.get_location(cx)?,
                                914,
                                obj.get_direction(cx)?,
                                obj.get_type(cx)?,
                            )?),
                        )?;
                        addloc(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_loc(cx)?,
                            nn(&config(cx)?)?.scaled_game_ms(cx, 3000)? as i32,
                        )?;
                        player.teleport(cx, 792, 3469)?;
                        delay_none(cx).await?;
                        player.teleport(cx, 795, 3469)?;
                        mes(cx, &["you pull open the large doors"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("and walk into the temple"))?;
                        if (player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                            == 7)
                            || (((player.get_cache(cx)?.has_key(cx, Some("poison_on_doll"))?
                                && player.get_cache(cx)?.has_key(cx, Some("cons_on_doll"))?)
                                && player.get_cache(cx)?.has_key(cx, Some("ash_on_doll"))?)
                                && player.get_cache(cx)?.has_key(cx, Some("shadow_on_doll"))?)
                        {
                            if player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                                == 6
                            {
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                    7,
                                )?;
                            }
                            player.message(cx, Some("Iban seems to sense danger"))?;
                            mes(cx, &["@yel@Iban: who dares bring the witches magic into my temple"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["his eyes fixate on you as he raises his arm"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@yel@Iban: an imposter dares desecrate this sacred place.."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@yel@Iban: ..home to the only true child of zamorak"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["@yel@Iban: join the damned, mortal"])?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("iban raises his staff to the air"))?;
                            mes(cx, &["a blast of energy comes from ibans staff"])?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("you are hit by ibans magic bolt"))?;
                            display_teleport_bubble(cx, player, player.get_x(cx)? + 1, player.get_y(cx)?, true)?;
                            player.damage(
                                cx,
                                ((((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) / 10.0)
                                    .floor() as i32)
                                    + 4)
                                    + data_conversions::random(cx, -1, 1)?,
                            )?;
                            say(cx, Some(player), None, &["aarrgh"]).await?;
                            mes(cx, &["@yel@Iban:die foolish mortal"])?;
                            delay(cx, 3).await?;
                            let start: i64 = player.get_world(cx)?.game_time(cx)?;
                            let area: Option<Area> = areas::get_area(cx, "ibans_room")?;
                            let delay_ms: i32 = self.base_tick.get();
                            player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                                cx,
                                Some(
                                    DelayedEvent::new_world_player_i64_str_duplication_strategy_with(
                                        cx,
                                        player.get_world(cx)?,
                                        player,
                                        delay_ms as i64,
                                        "Iban's chamber event",
                                        DuplicationStrategy::ONE_PER_MOB,
                                        Rc::new(UndergroundPassObstaclesMap3Anon1 {
                                            outer: self.rc(),
                                            start: start.clone(),
                                            area: area.clone(),
                                        }),
                                    )?
                                    .into(),
                                ),
                            )?;
                        } else {
                            player.message(cx, Some("inside iban stands preaching at the alter"))?;
                        }
                    } else {
                        mes(cx, &["The door refuses to open"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("only followers of zamorak may enter"))?;
                    }
                } else {
                    changeloc_game_object_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            914,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    addloc(cx, obj.get_world(cx)?, obj.get_loc(cx)?, nn(&config(cx)?)?.game_tick(cx)? * 5)?;
                    player.teleport(cx, 794, 3469)?;
                    delay_none(cx).await?;
                    player.teleport(cx, 791, 3469)?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("you pull open the large doors"))?;
                    player.message(cx, Some("and walk out of the temple"))?;
                }
            }
            Ok(())
        })
    }
}
pub struct UndergroundPassObstaclesMap3Anon1 {
    outer: Rc<UndergroundPassObstaclesMap3>,
    start: i64,
    area: Option<Area>,
}
impl DelayedEventHooks for UndergroundPassObstaclesMap3Anon1 {
    fn run(&self, cx: &Cx, this: DelayedEvent) -> Result<()> {
        /* Time-out fail, handle appropriately */
        if ((nn(&this.get_owner(cx)?)?.get_world(cx)?.game_time(cx)? - self.start) > (((1000 * 60) * 2) as i64))
            && nn(&nn(&this.get_owner(cx)?)?.get_location(cx)?)?.in_bounds(
                cx,
                cx.statics::<UndergroundPassObstaclesMap3Statics>()?.bound_area.get().get_min_x(cx)?,
                cx.statics::<UndergroundPassObstaclesMap3Statics>()?.bound_area.get().get_min_y(cx)?,
                cx.statics::<UndergroundPassObstaclesMap3Statics>()?.bound_area.get().get_max_x(cx)?,
                cx.statics::<UndergroundPassObstaclesMap3Statics>()?.bound_area.get().get_max_y(cx)?,
            )?
        {
            nn(&this.get_owner(cx)?)?.message(cx, Some("you're blasted out of the temple"))?;
            nn(&this.get_owner(cx)?)?.message(cx, Some("@yel@Iban: and stay out"))?;
            nn(&this.get_owner(cx)?)?.teleport(cx, 790, 3469)?;
            this.stop(cx)?;
        } else {
            /* If player has logged out or not region area */
            if nn(&this.get_owner(cx)?)?.is_removed(cx)?
                || (!nn(&nn(&this.get_owner(cx)?)?.get_location(cx)?)?.in_bounds(
                    cx,
                    cx.statics::<UndergroundPassObstaclesMap3Statics>()?.bound_area.get().get_min_x(cx)?,
                    cx.statics::<UndergroundPassObstaclesMap3Statics>()?.bound_area.get().get_min_y(cx)? - 3,
                    cx.statics::<UndergroundPassObstaclesMap3Statics>()?.bound_area.get().get_max_x(cx)? + 4,
                    cx.statics::<UndergroundPassObstaclesMap3Statics>()?.bound_area.get().get_max_y(cx)? + 3,
                )?)
            {
                this.stop(cx)?;
            } else {
                /* ends it */
                if nn(&nn(&this.get_owner(cx)?)?.get_attribute::<bool>(cx, "iban_bubble_show", Some(false))?)? {
                    this.stop(cx)?;
                } else {
                    /* Get random point on the area */
                    let blast_position: Point = Point::new(
                        cx,
                        data_conversions::random(
                            &cx.detached(),
                            nn(&self.area)?.get_min_x(cx)?,
                            nn(&self.area)?.get_max_x(cx)?,
                        )?,
                        data_conversions::random(
                            &cx.detached(),
                            nn(&self.area)?.get_min_y(cx)?,
                            nn(&self.area)?.get_max_y(cx)?,
                        )?,
                    )?;
                    action_sender::send_tele_bubble(
                        cx,
                        this.get_owner(cx)?,
                        blast_position.get_x(cx)?,
                        blast_position.get_y(cx)?,
                        true,
                    )?;
                    if nn(&nn(&this.get_owner(cx)?)?.get_location(cx)?)?.within_range(cx, Some(blast_position), 1)? {
                        /* Blast hit */
                        let iban_dmg: i32 =
                            ((((get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)? as f64) / 10.0)
                                .floor() as i32)
                                + 4)
                                + data_conversions::random(&cx.detached(), -1, 1)?;
                        let will_die: bool =
                            iban_dmg >= get_current_level(cx, this.get_owner(cx)?, skill::hits(cx)?.id(cx)?)?;
                        nn(&this.get_owner(cx)?)?.damage(cx, iban_dmg)?;
                        if !will_die {
                            nn(&this.get_owner(cx)?)?.teleport(cx, 795, 3469)?; // insert the coords
                            nn(&this.get_owner(cx)?)?.get_update_flags(cx)?.set_chat_message(
                                cx,
                                Some(ChatMessage::new_player_str(cx, this.get_owner(cx)?, "aarrgh")?),
                            )?;
                            nn(&this.get_owner(cx)?)?.message(cx, Some("you're blasted back to the door"))?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles.UndergroundPassObstaclesMap3$1"
    }
}
