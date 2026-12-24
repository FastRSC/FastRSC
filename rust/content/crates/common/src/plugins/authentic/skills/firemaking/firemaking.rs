// Translated from fastrsc/content/plugins/authentic/skills/firemaking/Firemaking.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::external::firemaking_def::FiremakingDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::model::world::region::tile_value::TileValue;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::functions::updatebatchlocation;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_obj_trigger::UseObjTrigger;
use fastrsc_content_api::api::util::rsc::collision_flag;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Firemaking {
    me: Weak<Firemaking>,
}
impl Firemaking {
    pub const TINDERBOX: i32 = ItemId::TINDERBOX.id();
    /// LOG IDs
    pub const LOGS: &'static [i32] = &[
        ItemId::LOGS.id(),
        ItemId::OAK_LOGS.id(),
        ItemId::WILLOW_LOGS.id(),
        ItemId::MAPLE_LOGS.id(),
        ItemId::YEW_LOGS.id(),
        ItemId::MAGIC_LOGS.id(),
    ];
    pub fn new(cx: &Cx) -> Result<Rc<Firemaking>> {
        Ok(Rc::new_cyclic(|me| Firemaking { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Firemaking> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_firemaking(&self, cx: &Cx, g_item: GroundItem, player: Player) -> Result<()> {
        let def: Option<FiremakingDef> =
            player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_firemaking_def(cx, g_item.get_id(cx)?)?;
        if def.is_none() {
            player.message(cx, Some("Nothing interesting happens."))?;
            return Ok(());
        }
        if nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, g_item.get_location(cx)?)?.is_some() {
            player.player_server_message(cx, MessageType::QUEST, Some("You can't light a fire here"))?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::firemaking(cx)?.id(cx)?)?;
        }
        startbatch(cx, repeat)?;
        self.batch_firemaking(cx, player, g_item, def).await?;
        Ok(())
    }
    pub async fn batch_firemaking(
        &self,
        cx: &Cx,
        player: Player,
        mut g_item: GroundItem,
        def: Option<FiremakingDef>,
    ) -> Result<()> {
        thinkbubble(cx, Some(Item::new(cx, Firemaking::TINDERBOX)?))?;
        player.player_server_message(cx, MessageType::QUEST, Some("You attempt to light the logs"))?;
        delay(cx, 3).await?;
        if formulae::light_logs(cx, player.get_skills(cx)?.get_level(cx, skill::firemaking(cx)?.id(cx)?)?)? {
            if !g_item.is_removed(cx)? {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("The fire catches and the logs begin to burn"),
                )?;
                // Remove logs and add fire scenery.
                let duration: i32 = if skill_capes::should_activate(cx, player, ItemId::FIREMAKING_CAPE)? {
                    nn(&def)?.get_length(cx)? * 2
                } else {
                    nn(&def)?.get_length(cx)?
                };
                player.get_world(cx)?.unregister_item(cx, Some(g_item))?;
                let fire: GameObject = GameObject::new(cx, player.get_world(cx)?, g_item.get_location(cx)?, 97, 0, 0)?;
                player.get_world(cx)?.register_game_object(cx, Some(fire))?;
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        SingleEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            None,
                            duration,
                            "Light Logs Fire Removal",
                            Rc::new(FiremakingAnon1 { outer: self.rc(), fire: fire.clone() }),
                        )?
                        .into(),
                    ),
                )?;
                player.inc_exp(
                    cx,
                    skill::firemaking(cx)?.id(cx)?,
                    Firemaking::get_exp(
                        cx,
                        player.get_skills(cx)?.get_max_stat(cx, skill::firemaking(cx)?.id(cx)?)?,
                        25,
                    )?,
                    true,
                )?;
            }
            if nn(&config(cx)?)?.batch_progression(cx)? {
                self.firemaking_walk(cx, player)?;
                delay(cx, 2).await?;
            }
            // Repeat on success
            updatebatchlocation(cx, player.get_location(cx)?)?;
            updatebatch(cx)?;
            if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
                // Drop new log
                let log: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        g_item.get_id(cx)?,
                        Some(false),
                    )?,
                )?;
                if log.is_none() {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, log)?;
                g_item = GroundItem::new(
                    cx,
                    player.get_world(cx)?,
                    nn(&log)?.get_catalog_id(cx)?,
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                    1,
                    Some(player),
                )?;
                player.get_world(cx)?.register_item(cx, g_item)?;
                if nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, g_item.get_location(cx)?)?.is_some() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You can't light a fire here"))?;
                    return Ok(());
                }
                Box::pin(self.batch_firemaking(cx, player, g_item, def)).await?;
            }
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You fail to light a fire"))?;
            // Repeat on fail
            updatebatchlocation(cx, player.get_location(cx)?)?;
            updatebatch(cx)?;
            if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
                delay(cx, 2).await?;
                Box::pin(self.batch_firemaking(cx, player, g_item, def)).await?;
            }
        }
        Ok(())
    }
    pub async fn handle_custom_firemaking(&self, cx: &Cx, g_item: GroundItem, player: Player) -> Result<()> {
        let def: Option<FiremakingDef> =
            player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_firemaking_def(cx, g_item.get_id(cx)?)?;
        if def.is_none() {
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        if player.get_skills(cx)?.get_level(cx, skill::firemaking(cx)?.id(cx)?)? < nn(&def)?.get_required_level(cx)? {
            player.message(
                cx,
                Some(&format!(
                    "You need at least {} firemaking to light these logs",
                    nn(&def)?.get_required_level(cx)?
                )),
            )?;
            return Ok(());
        }
        if nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, g_item.get_location(cx)?)?.is_some() {
            player.player_server_message(cx, MessageType::QUEST, Some("You can't light a fire here"))?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::firemaking(cx)?.id(cx)?)?;
        }
        startbatch(cx, repeat)?;
        self.batch_custom_firemaking(cx, player, g_item, def).await?;
        Ok(())
    }
    pub async fn batch_custom_firemaking(
        &self,
        cx: &Cx,
        player: Player,
        mut g_item: GroundItem,
        def: Option<FiremakingDef>,
    ) -> Result<()> {
        thinkbubble(cx, Some(Item::new(cx, Firemaking::TINDERBOX)?))?;
        player.player_server_message(cx, MessageType::QUEST, Some("You attempt to light the logs"))?;
        delay(cx, 3).await?;
        if formulae::light_custom_logs(cx, def, player.get_skills(cx)?.get_level(cx, skill::firemaking(cx)?.id(cx)?)?)?
        {
            if !g_item.is_removed(cx)? {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("The fire catches and the logs begin to burn"),
                )?;
                player.get_world(cx)?.unregister_item(cx, Some(g_item))?;
                let fire: Option<GameObject> =
                    Some(GameObject::new(cx, player.get_world(cx)?, g_item.get_location(cx)?, 97, 0, 0)?);
                player.get_world(cx)?.register_game_object(cx, fire)?;
                let duration: i32 = if skill_capes::should_activate(cx, player, ItemId::FIREMAKING_CAPE)? {
                    (330 * 1000)
                } else {
                    nn(&def)?.get_length(cx)?
                };
                player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
                    cx,
                    Some(
                        SingleEvent::new_with(
                            cx,
                            player.get_world(cx)?,
                            None,
                            duration,
                            "Firemaking Logs Lit",
                            Rc::new(FiremakingAnon2 { outer: self.rc(), fire: fire.clone(), player: player.clone() }),
                        )?
                        .into(),
                    ),
                )?;
                player.inc_exp(cx, skill::firemaking(cx)?.id(cx)?, nn(&def)?.get_exp(cx)?, true)?;
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    self.firemaking_walk(cx, player)?;
                }
            }
            // Repeat if success
            updatebatchlocation(cx, player.get_location(cx)?)?;
            updatebatch(cx)?;
            if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
                // Drop new log
                let log: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        g_item.get_id(cx)?,
                        Some(false),
                    )?,
                )?;
                if log.is_none() {
                    return Ok(());
                }
                delay_none(cx).await?;
                // The log may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, log)? == ((-1) as i64) {
                    return Ok(());
                }
                g_item = GroundItem::new(
                    cx,
                    player.get_world(cx)?,
                    nn(&log)?.get_catalog_id(cx)?,
                    player.get_x(cx)?,
                    player.get_y(cx)?,
                    1,
                    Some(player),
                )?;
                player.get_world(cx)?.register_item(cx, g_item)?;
                delay(cx, 2).await?;
                if nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, g_item.get_location(cx)?)?.is_some() {
                    player.player_server_message(cx, MessageType::QUEST, Some("You can't light a fire here"))?;
                    return Ok(());
                }
                Box::pin(self.batch_custom_firemaking(cx, player, g_item, def)).await?;
            }
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You fail to light a fire"))?;
            updatebatchlocation(cx, player.get_location(cx)?)?;
            updatebatch(cx)?;
            if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
                delay(cx, 2).await?;
                Box::pin(self.batch_custom_firemaking(cx, player, g_item, def)).await?;
            }
        }
        Ok(())
    }
    pub fn firemaking_walk(&self, cx: &Cx, player: Player) -> Result<()> {
        let x_pos: i32 = player.get_x(cx)?;
        let y_pos: i32 = player.get_y(cx)?;
        let tile: Option<TileValue> = player.get_world(cx)?.get_tile(cx, x_pos, y_pos)?;
        let mut tile_near: Option<TileValue> = None;
        if ((nn(&tile)?.traversal_mask(cx)? as i32) & collision_flag::west_blocked(cx)?) == 0 {
            tile_near = player.get_world(cx)?.get_tile(cx, x_pos + 1, y_pos)?;
            if (tile_near.is_some()
                && (((nn(&tile_near)?.traversal_mask(cx)? as i32) & collision_flag::full_block(cx)?) == 0))
                && nn(&player.get_view_area(cx)?)?
                    .get_game_object_point(cx, Some(Point::new(cx, x_pos + 1, y_pos)?))?
                    .is_none()
            {
                player.walk(cx, player.get_x(cx)? + 1, player.get_y(cx)?)?;
                return Ok(());
            }
        }
        if ((nn(&tile)?.traversal_mask(cx)? as i32) & collision_flag::east_blocked(cx)?) == 0 {
            tile_near = player.get_world(cx)?.get_tile(cx, x_pos - 1, y_pos)?;
            if (tile_near.is_some()
                && (((nn(&tile_near)?.traversal_mask(cx)? as i32) & collision_flag::full_block(cx)?) == 0))
                && nn(&player.get_view_area(cx)?)?
                    .get_game_object_point(cx, Some(Point::new(cx, x_pos - 1, y_pos)?))?
                    .is_none()
            {
                player.walk(cx, player.get_x(cx)? - 1, player.get_y(cx)?)?;
                return Ok(());
            }
        }
        if ((nn(&tile)?.traversal_mask(cx)? as i32) & collision_flag::north_blocked(cx)?) == 0 {
            tile_near = player.get_world(cx)?.get_tile(cx, x_pos, y_pos - 1)?;
            if (tile_near.is_some()
                && (((nn(&tile_near)?.traversal_mask(cx)? as i32) & collision_flag::full_block(cx)?) == 0))
                && nn(&player.get_view_area(cx)?)?
                    .get_game_object_point(cx, Some(Point::new(cx, x_pos, y_pos - 1)?))?
                    .is_none()
            {
                player.walk(cx, player.get_x(cx)?, player.get_y(cx)? - 1)?;
                return Ok(());
            }
        }
        if ((nn(&tile)?.traversal_mask(cx)? as i32) & collision_flag::south_blocked(cx)?) == 0 {
            tile_near = player.get_world(cx)?.get_tile(cx, x_pos, y_pos + 1)?;
            if (tile_near.is_some()
                && (((nn(&tile_near)?.traversal_mask(cx)? as i32) & collision_flag::full_block(cx)?) == 0))
                && nn(&player.get_view_area(cx)?)?
                    .get_game_object_point(cx, Some(Point::new(cx, x_pos, y_pos + 1)?))?
                    .is_none()
            {
                player.walk(cx, player.get_x(cx)?, player.get_y(cx)? + 1)?;
                return Ok(());
            }
        }
        Ok(())
    }
    pub fn get_exp(cx: &Cx, level: i32, base_exp: i32) -> Result<i32> {
        return Ok((((base_exp as f64) + ((level as f64) * 1.75)) * 4.0) as i32);
    }
}
impl UseInvTrigger for Firemaking {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(compare_items_ids(cx, item1, item2, Firemaking::TINDERBOX, ItemId::LOGS.id())?
            || (player.get_config(cx)?.custom_firemaking(cx)?
                && (((item1.get_catalog_id(cx)? == Firemaking::TINDERBOX)
                    && in_array(cx, item2.get_catalog_id(cx)?, Some(Arr::of(Firemaking::LOGS)))?)
                    || ((item2.get_catalog_id(cx)? == Firemaking::TINDERBOX)
                        && in_array(cx, item1.get_catalog_id(cx)?, Some(Arr::of(Firemaking::LOGS)))?))));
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
            if ((item1.get_catalog_id(cx)? == Firemaking::TINDERBOX)
                && in_array(cx, item2.get_catalog_id(cx)?, Some(Arr::of(Firemaking::LOGS)))?)
                || ((item2.get_catalog_id(cx)? == Firemaking::TINDERBOX)
                    && in_array(cx, item1.get_catalog_id(cx)?, Some(Arr::of(Firemaking::LOGS)))?)
            {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("I think you should put the logs down before you light them!"),
                )?;
            }
            Ok(())
        })
    }
}
impl UseObjTrigger for Firemaking {
    fn block_use_obj(&self, cx: &Cx, player: Player, item: GroundItem, my_item: Item) -> Result<bool> {
        return Ok((my_item.get_catalog_id(cx)? == Firemaking::TINDERBOX)
            && in_array(cx, item.get_id(cx)?, Some(Arr::of(Firemaking::LOGS)))?);
    }
    fn on_use_obj<'a>(&'a self, cx: &'a Cx, player: Player, item: GroundItem, my_item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if nn(&config(cx)?)?.custom_firemaking(cx)? {
                match ItemId::get_by_id(cx, item.get_id(cx)?)? {
                    ItemId::LOGS
                    | ItemId::OAK_LOGS
                    | ItemId::WILLOW_LOGS
                    | ItemId::MAPLE_LOGS
                    | ItemId::YEW_LOGS
                    | ItemId::MAGIC_LOGS => {
                        self.handle_custom_firemaking(cx, item, player).await?;
                    }
                    _ => {
                        player.message(cx, Some("Nothing interesting happens"))?;
                    }
                }
            } else {
                if item.get_id(cx)? == ItemId::LOGS.id() {
                    self.handle_firemaking(cx, item, player).await?;
                } else {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
pub struct FiremakingAnon1 {
    outer: Rc<Firemaking>,
    fire: GameObject,
}
impl SingleEventHooks for FiremakingAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        this.get_world(cx)?.register_item(
            cx,
            GroundItem::new(
                cx,
                this.get_world(cx)?,
                ItemId::ASHES.id(),
                self.fire.get_x(cx)?,
                self.fire.get_y(cx)?,
                1,
                None,
            )?,
        )?;
        this.get_world(cx)?.unregister_game_object(cx, Some(self.fire))?;
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.skills.firemaking.Firemaking$1"
    }
}
pub struct FiremakingAnon2 {
    outer: Rc<Firemaking>,
    fire: Option<GameObject>,
    player: Player,
}
impl SingleEventHooks for FiremakingAnon2 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        if self.fire.is_some() {
            this.get_world(cx)?.register_item(
                cx,
                GroundItem::new(
                    cx,
                    self.player.get_world(cx)?,
                    ItemId::ASHES.id(),
                    nn(&self.fire)?.get_x(cx)?,
                    nn(&self.fire)?.get_y(cx)?,
                    1,
                    None,
                )?,
            )?;
            this.get_world(cx)?.unregister_game_object(cx, self.fire)?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.skills.firemaking.Firemaking$2"
    }
}
