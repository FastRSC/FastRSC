// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/mechanism/LegendsQuestHolyWater.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::event::restartable_delayed_event::RestartableDelayedEvent;
use fastrsc_content_api::api::event::restartable_delayed_event::RestartableDelayedEventHooks;
use fastrsc_content_api::api::event::rsc::impl_::projectile::custom_projectile_event::CustomProjectileEvent;
use fastrsc_content_api::api::event::rsc::impl_::projectile::custom_projectile_event::CustomProjectileEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changenpc;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `LegendsQuestHolyWater` that are no constants, one set per world.
pub struct LegendsQuestHolyWaterStatics {
    // plugin classes are shared by every server in a JVM
    pub player_event_map: Field<Map<Player, RestartableDelayedEvent>>,
}
impl Statics for LegendsQuestHolyWaterStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_player_event_map: Map<Player, RestartableDelayedEvent> = Map::hash();
        Ok(LegendsQuestHolyWaterStatics { player_event_map: Field::new(st_player_event_map) })
    }
}
pub struct LegendsQuestHolyWater {
    me: Weak<LegendsQuestHolyWater>,
}
impl LegendsQuestHolyWater {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestHolyWater>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestHolyWater { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestHolyWater> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for LegendsQuestHolyWater {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::HOLY_WATER_VIAL.id());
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
            if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::HOLY_WATER_VIAL.id())? {
                player.message(cx, Some("You need to equip this item to throw it."))?;
            } else {
                let mut ungadulu: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::UNGADULU.id(), 4)?;
                if ungadulu.is_none()
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? > 3)
                {
                    player.message(cx, Some("You see no one suitable to throw it at."))?;
                } else {
                    player.message(cx, Some("You throw the holy watervial at Ungadulu."))?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                    player.play_sound(cx, "projectile")?;
                    player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                        cx,
                        Some(
                            CustomProjectileEvent::new_with(
                                cx,
                                player.get_world(cx)?,
                                player.into(),
                                ungadulu.map(Into::into),
                                1,
                                Rc::new(LegendsQuestHolyWaterAnon1 { outer: self.rc() }),
                            )?
                            .into(),
                        ),
                    )?;
                    let mut player_event: Option<RestartableDelayedEvent> =
                        cx.statics::<LegendsQuestHolyWaterStatics>()?.player_event_map.get().get(&player);
                    //rethrowing holy water resets the timer
                    if player_event.is_none() {
                        player_event = Some(RestartableDelayedEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            player,
                            1000,
                            "Legends Quest User Holy Water",
                            Rc::new(LegendsQuestHolyWaterAnon2 {
                                outer: self.rc(),
                                player: player.clone(),
                                times_ran: Field::new(0),
                            }),
                        )?);
                        cx.statics::<LegendsQuestHolyWaterStatics>()?
                            .player_event_map
                            .get()
                            .put(player, nn(&player_event)?);
                        if !player.get_cache(cx)?.has_key(cx, Some("holy_water_neiz"))? {
                            player.get_cache(cx)?.store(cx, Some("holy_water_neiz"), true)?;
                        }
                        player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_game_event_handler(cx)?
                            .add(cx, player_event.map(Into::into))?;
                    } else {
                        nn(&player_event)?.reset(cx)?;
                    }
                    ungadulu = changenpc(cx, ungadulu, NpcId::EVIL_UNGADULU.id(), true)?;
                    npcsay(cx, Some(player), ungadulu, &["Vile serpent...you will pay for that..."]).await?;
                    ungadulu = changenpc(cx, ungadulu, NpcId::UNGADULU.id(), true)?;
                    npcsay(cx, Some(player), ungadulu, &["What...what happened...why am I all wet?"]).await?;
                }
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for LegendsQuestHolyWater {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
            ItemId::ENCHANTED_VIAL.id(),
        )? || compare_items_ids(
            cx,
            item1,
            item2,
            ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
            ItemId::EMPTY_VIAL.id(),
        )?);
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if compare_items_ids(
                cx,
                item1,
                item2,
                ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
                ItemId::ENCHANTED_VIAL.id(),
            )? {
                // simple random for the moment
                mes(cx, &["You pour some of the sacred water into the enchanted vial."])?;
                delay_none(cx).await?;
                mes(cx, &["You now have a vial of holy water."])?;
                delay_none(cx).await?;
                // The vial or the bowl may be gone by the end of the pour, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::ENCHANTED_VIAL.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(), 1)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ENCHANTED_VIAL.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::HOLY_WATER_VIAL.id())?))?;
                if !player.get_cache(cx)?.has_key(cx, Some("remaining_blessed_bowl"))? {
                    player.get_cache(cx)?.set(cx, "remaining_blessed_bowl", data_conversions::random(cx, 1, 15)?)?;
                } else {
                    let remain: i32 = player.get_cache(cx)?.get_int(cx, "remaining_blessed_bowl")?;
                    if remain > 1 {
                        player.get_cache(cx)?.put(cx, "remaining_blessed_bowl", Obj::from(remain - 1))?;
                    } else {
                        // empty the bowl
                        player.message(cx, Some("The pure water in the golden bowl has run out..."))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
                        player.get_cache(cx)?.remove(cx, Some("remaining_blessed_bowl"))?;
                    }
                }
            } else if compare_items_ids(
                cx,
                item1,
                item2,
                ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
                ItemId::EMPTY_VIAL.id(),
            )? {
                // simple random for the moment
                mes(cx, &["You pour some of the water into the empty vial"])?;
                delay_none(cx).await?;
                mes(cx, &["The water seems to loose some of it's effervescence."])?;
                delay_none(cx).await?;
                // The vial or the bowl may be gone by the end of the pour, a deliberate deviation (design §2, U179).
                if (!ifheld(cx, player, ItemId::EMPTY_VIAL.id(), 1)?)
                    || (!ifheld(cx, player, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(), 1)?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EMPTY_VIAL.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::VIAL.id())?))?;
                if !player.get_cache(cx)?.has_key(cx, Some("remaining_blessed_bowl"))? {
                    player.get_cache(cx)?.set(cx, "remaining_blessed_bowl", data_conversions::random(cx, 1, 15)?)?;
                } else {
                    let remain: i32 = player.get_cache(cx)?.get_int(cx, "remaining_blessed_bowl")?;
                    if remain > 1 {
                        player.get_cache(cx)?.put(cx, "remaining_blessed_bowl", Obj::from(remain - 1))?;
                    } else {
                        // empty the bowl
                        player.message(cx, Some("The pure water in the golden bowl has run out..."))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
                        player.get_cache(cx)?.remove(cx, Some("remaining_blessed_bowl"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
pub struct LegendsQuestHolyWaterAnon1 {
    outer: Rc<LegendsQuestHolyWater>,
}
impl CustomProjectileEventHooks for LegendsQuestHolyWaterAnon1 {
    fn do_spell(&self, cx: &Cx, this: CustomProjectileEvent) -> Result<()> {
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestHolyWater$1"
    }
}
pub struct LegendsQuestHolyWaterAnon2 {
    outer: Rc<LegendsQuestHolyWater>,
    player: Player,
    times_ran: Field<i32>,
}
impl RestartableDelayedEventHooks for LegendsQuestHolyWaterAnon2 {
    fn run(&self, cx: &Cx, this: RestartableDelayedEvent) -> Result<()> {
        // 5 min of holy water effect tops
        if self.times_ran.get() > 300 {
            if self.player.get_cache(cx)?.has_key(cx, Some("holy_water_neiz"))? {
                self.player.get_cache(cx)?.remove(cx, Some("holy_water_neiz"))?;
            }
            this.stop(cx)?;
            cx.statics::<LegendsQuestHolyWaterStatics>()?.player_event_map.get().remove(&self.player);
        }
        self.times_ran.set(self.times_ran.get() + 1);
        Ok(())
    }
    fn reset(&self, cx: &Cx, this: RestartableDelayedEvent) -> Result<()> {
        self.times_ran.set(0);
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism.LegendsQuestHolyWater$2"
    }
}
