// Translated from fastrsc/content/plugins/authentic/skills/woodcutting/Woodcutting.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::enchanted_crowns;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::external::object_woodcutting_def::ObjectWoodcuttingDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::stopbatch;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Woodcutting {
    me: Weak<Woodcutting>,
}
impl Woodcutting {
    pub fn new(cx: &Cx) -> Result<Rc<Woodcutting>> {
        Ok(Rc::new_cyclic(|me| Woodcutting { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Woodcutting> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_woodcutting(&self, cx: &Cx, object: GameObject, player: Player, click: i32) -> Result<()> {
        let def: Option<ObjectWoodcuttingDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_object_woodcutting_def(cx, object.get_id(cx)?)?;
        /*if (player.isBusy()) {
            return;
        }*/
        if !player.within_range(cx, object, 2)? {
            return Ok(());
        }
        if def.is_none() {
            // This shouldn't happen
            player.message(cx, Some("Nothing interesting happens"))?;
            return Ok(());
        }
        if (nn(&def)?.get_req_level(cx)? > 1) && (!nn(&config(cx)?)?.member_world(cx)?) {
            player.message(cx, Some(&player.member_message(cx)?))?;
            return Ok(());
        }
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.player_server_message(cx, MessageType::QUEST, Some("You are too tired to cut the tree"))?;
                return Ok(());
            }
        }
        if player.get_skills(cx)?.get_level(cx, skill::woodcutting(cx)?.id(cx)?)? < nn(&def)?.get_req_level(cx)? {
            player.message(
                cx,
                Some(&format!("You need a woodcutting level of {} to axe this tree", nn(&def)?.get_req_level(cx)?)),
            )?;
            return Ok(());
        }
        // determine axe, highest tier axes are authentically searched for first
        let mut axe_id: i32 = -1;
        for a in formulae::woodcutting_axe_ids(cx)?.to_vec() {
            if player.get_carried_items(cx)?.has_catalog_id(cx, a, Some(false))? {
                axe_id = a;
                break;
            }
        }
        if axe_id < 0 {
            player.player_server_message(cx, MessageType::QUEST, Some("You need an axe to chop this tree down"))?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::woodcutting(cx)?.id(cx)?)?;
        }
        startbatch(cx, repeat)?;
        self.batch_woodcutting(cx, player, object, def, axe_id).await?;
        Ok(())
    }
    pub async fn batch_woodcutting(
        &self,
        cx: &Cx,
        player: Player,
        object: GameObject,
        def: Option<ObjectWoodcuttingDef>,
        axe_id: i32,
    ) -> Result<()> {
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "You swing your {} at the tree...",
                fastrsc_java::string::to_lower_case(
                    &nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, axe_id)?)?
                        .get_name(cx)?
                )
            )),
        )?;
        thinkbubble(cx, Some(Item::new(cx, axe_id)?))?;
        delay(cx, 3).await?;
        let log: Item = Item::new(cx, nn(&def)?.get_log_id(cx)?)?;
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.player_server_message(cx, MessageType::QUEST, Some("You are too tired to cut the tree"))?;
                return Ok(());
            }
        }
        if player.get_skills(cx)?.get_level(cx, skill::woodcutting(cx)?.id(cx)?)? < nn(&def)?.get_req_level(cx)? {
            player.message(
                cx,
                Some(&format!("You need a woodcutting level of {} to axe this tree", nn(&def)?.get_req_level(cx)?)),
            )?;
            return Ok(());
        }
        // New trees update; map32 introduced new trees & made woodcut xp no longer be scaled
        let is_old_woodcut: bool = (player.get_config(cx)?.scaled_woodcut_xp(cx)?
            || (player.get_config(cx)?.based_map_data(cx)? < 32))
            && (nn(&def)?.get_log_id(cx)? == ItemId::LOGS.id());
        if ((!is_old_woodcut)
            && self.get_log(cx, def, player.get_skills(cx)?.get_level(cx, skill::woodcutting(cx)?.id(cx)?)?, axe_id)?)
            || (is_old_woodcut
                && formulae::chop_logs(cx, player.get_skills(cx)?.get_level(cx, skill::woodcutting(cx)?.id(cx)?)?)?)
        {
            //check if the tree is still up
            let obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                cx,
                object.get_id(cx)?,
                object.get_x(cx)?,
                object.get_y(cx)?,
            )?;
            if (!player.get_config(cx)?.shared_gathering_resources(cx)?) || obj.is_some() {
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(log))?;
                player.player_server_message(cx, MessageType::QUEST, Some("You get some wood"))?;
                if is_old_woodcut {
                    player.inc_exp(
                        cx,
                        skill::woodcutting(cx)?.id(cx)?,
                        Woodcutting::get_exp_retro(
                            cx,
                            player.get_skills(cx)?.get_max_stat(cx, skill::woodcutting(cx)?.id(cx)?)?,
                            25,
                        )?,
                        true,
                    )?;
                } else {
                    player.inc_exp(cx, skill::woodcutting(cx)?.id(cx)?, nn(&def)?.get_exp(cx)?, true)?;
                }
                if enchanted_crowns::should_activate(cx, player, ItemId::CROWN_OF_THE_ITEMS)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("Your crown shines and an extra item appears on the ground"),
                    )?;
                    player.get_world(cx)?.register_item_ground_item_i32(
                        cx,
                        GroundItem::new(
                            cx,
                            player.get_world(cx)?,
                            log.get_catalog_id(cx)?,
                            player.get_x(cx)?,
                            player.get_y(cx)?,
                            1,
                            Some(player),
                        )?,
                        player.get_config(cx)?.game_tick(cx)? * 50,
                    )?;
                    enchanted_crowns::use_charge(cx, player, ItemId::CROWN_OF_THE_ITEMS)?;
                }
            } else {
                player.player_server_message(cx, MessageType::QUEST, Some("You slip and fail to hit the tree"))?;
            }
            if (data_conversions::random(cx, 1, 100)? <= nn(&def)?.get_fell(cx)?)
                && (!self.woodcutting_skillcape(cx, player)?)
            {
                let mut stump_id: i32 = 0;
                if (nn(&def)?.get_log_id(cx)? == ItemId::LOGS.id())
                    || (nn(&def)?.get_log_id(cx)? == ItemId::MAGIC_LOGS.id())
                {
                    stump_id = 4; //narrow tree stump
                } else {
                    stump_id = 314; //wide tree stump
                }
                if (obj.is_some() && (nn(&obj)?.get_id(cx)? == object.get_id(cx)?))
                    && (nn(&def)?.get_respawn_time(cx)? > 0)
                {
                    let new_object: GameObject = GameObject::new(
                        cx,
                        player.get_world(cx)?,
                        object.get_location(cx)?,
                        stump_id,
                        object.get_direction(cx)?,
                        object.get_type(cx)?,
                    )?;
                    player.get_world(cx)?.replace_game_object(cx, Some(object), Some(new_object))?;
                    player.get_world(cx)?.delayed_spawn_object(
                        cx,
                        nn(&obj)?.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, (nn(&def)?.get_respawn_time(cx)? as i64) * 1000_i64)?
                            as i32,
                    )?;
                }
                return Ok(());
            }
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You slip and fail to hit the tree"))?;
            if !isbatchcomplete(cx)? {
                let check_obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                    cx,
                    object.get_id(cx)?,
                    object.get_x(cx)?,
                    object.get_y(cx)?,
                )?;
                if check_obj.is_none() {
                    return Ok(());
                }
            }
        }
        // If tree has felled, stop the batch.
        let obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
            cx,
            object.get_id(cx)?,
            object.get_x(cx)?,
            object.get_y(cx)?,
        )?;
        if obj.is_none() {
            stopbatch(cx)?;
            return Ok(());
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_woodcutting(cx, player, object, def, axe_id)).await?;
        }
        Ok(())
    }
    /// Should we get a log from the tree?
    pub fn get_log(&self, cx: &Cx, def: Option<ObjectWoodcuttingDef>, woodcut_level: i32, axe_id: i32) -> Result<bool> {
        let roll: f64 = data_conversions::random_double(cx)?;
        return Ok(nn(&def)?.get_rate(cx, woodcut_level, axe_id)? > roll);
    }
    pub fn get_exp_retro(cx: &Cx, level: i32, base_exp: i32) -> Result<i32> {
        return Ok((((base_exp as f64) + ((level as f64) * 1.75)) * 4.0) as i32);
    }
    pub fn woodcutting_skillcape(&self, cx: &Cx, player: Player) -> Result<bool> {
        if skill_capes::should_activate(cx, player, ItemId::WOODCUTTING_CAPE)? {
            mes(cx, &["@gre@Your woodcutting cape prevents the tree from falling"])?;
            return Ok(true);
        }
        return Ok(false);
    }
}
impl OpLocTrigger for Woodcutting {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        let def: Option<ObjectWoodcuttingDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_object_woodcutting_def(cx, obj.get_id(cx)?)?;
        return Ok((((command == "chop") && def.is_some()) && (obj.get_id(cx)? != 245)));
    }
    fn on_op_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        object: GameObject,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let def: Option<ObjectWoodcuttingDef> = player
                .get_world(cx)?
                .get_server(cx)?
                .get_entity_handler(cx)?
                .get_object_woodcutting_def(cx, object.get_id(cx)?)?;
            if ((command == "chop") && def.is_some()) && (object.get_id(cx)? != 245) {
                if player.get_config(cx)?.gather_tool_on_scenery(cx)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You need to use the axe on the tree to chop it"),
                    )?;
                    return Ok(());
                }
                self.handle_woodcutting(cx, object, player, player.click(cx)?).await?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for Woodcutting {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let def: Option<ObjectWoodcuttingDef> = player
                .get_world(cx)?
                .get_server(cx)?
                .get_entity_handler(cx)?
                .get_object_woodcutting_def(cx, object.get_id(cx)?)?;
            if ((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::woodcutting_axe_ids(cx)?))?
                && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                    || (!player.get_client_limitations(cx)?.supports_click_woodcut(cx)?)))
                && def.is_some())
                && (object.get_id(cx)? != 245)
            {
                self.handle_woodcutting(cx, object, player, 0).await?;
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        let def: Option<ObjectWoodcuttingDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_object_woodcutting_def(cx, obj.get_id(cx)?)?;
        return Ok((((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::woodcutting_axe_ids(cx)?))?
            && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                || (!player.get_client_limitations(cx)?.supports_click_woodcut(cx)?)))
            && def.is_some())
            && (obj.get_id(cx)? != 245)));
    }
}
