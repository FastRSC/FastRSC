// Translated from fastrsc/content/plugins/authentic/skills/woodcutting/WoodcutJungle.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WoodcutJungle {
    me: Weak<WoodcutJungle>,
}
impl WoodcutJungle {
    pub const JUNGLE_TREES: &'static [i32] = &[1086, 1100, 1099, 1092, 1091];
    pub const JUNGLE_VINE: i32 = 204;
    pub const JUNGLE_TREE_STUMP: i32 = 1087;
    pub fn new(cx: &Cx) -> Result<Rc<WoodcutJungle>> {
        Ok(Rc::new_cyclic(|me| WoodcutJungle { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WoodcutJungle> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_jungle_woodcut(&self, cx: &Cx, obj: GameObject, player: Player) -> Result<()> {
        if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
            && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
        {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You are too tired to cut the {}",
                    (if obj.get_id(cx)? == WoodcutJungle::JUNGLE_VINE {
                        "jungle vines".to_string()
                    } else {
                        "tree".to_string()
                    })
                )),
            )?;
            // Shilo side of the jungle
            if player.get_y(cx)? < 866 {
                return Ok(());
            } else if player.get_y(cx)? >= 866 {
                // Khazari side, force out.
                player.message(cx, Some("It takes you some time, but you eventually make your way"))?;
                player.message(cx, Some("out of the Khazari jungle."))?;
                self.cut_jungle(cx, 0, obj, player, true).await?;
                return Ok(());
            }
        }
        //if(!hasItem(p, 1163) && !hasItem(p, 1233) && p.getQuestStage(Quests.LEGENDS_QUEST) != -1) { // the radimus scrolls.
        //	message(p, p.getConfig().GAME_TICK * 3, "This jungle is far too thick, you'll need a special map to go further.");
        //	return;
        //}
        if get_current_level(cx, Some(player), skill::woodcutting(cx)?.id(cx)?)? < 50 {
            player.message(cx, Some("You need a woodcutting level of 50 to axe this tree"))?;
            return Ok(());
        }
        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MACHETTE.id(), Some(false))? {
            mes(cx, &["This jungle is very thick, you'll need a machette to cut through."])?;
            delay(cx, 3).await?;
            return Ok(());
        }
        let mut axe_id: i32 = -1;
        if obj.get_id(cx)? != WoodcutJungle::JUNGLE_VINE {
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
        } else {
            axe_id = ItemId::MACHETTE.id();
        }
        thinkbubble(cx, Some(Item::new(cx, axe_id)?))?;
        player.player_server_message(
            cx,
            MessageType::QUEST,
            Some(&format!(
                "You swing your {} at the {}...",
                fastrsc_java::string::to_lower_case(
                    &nn(&player.get_world(cx)?.get_server(cx)?.get_entity_handler(cx)?.get_item_def(cx, axe_id)?)?
                        .get_name(cx)?
                ),
                (if obj.get_id(cx)? == WoodcutJungle::JUNGLE_VINE {
                    "jungle vines".to_string()
                } else {
                    "tree".to_string()
                })
            )),
        )?;
        if player.get_fatigue(cx)? >= 149840 {
            if player.get_fatigue(cx)? < player.max_fatigue(cx)? {
                player.message(
                    cx,
                    Some("You are getting very tired, you may get stuck if you continue into the jungle."),
                )?;
            }
        }
        self.cut_jungle(cx, axe_id, obj, player, false).await?;
        Ok(())
    }
    pub async fn cut_jungle(&self, cx: &Cx, axe_id: i32, obj: GameObject, player: Player, force: bool) -> Result<()> {
        if force
            || self.get_log(cx, 50, player.get_skills(cx)?.get_level(cx, skill::woodcutting(cx)?.id(cx)?)?, axe_id)?
        {
            let jungle_object: Option<GameObject> =
                nn(&player.get_view_area(cx)?)?.get_game_object(cx, obj.get_id(cx)?, obj.get_x(cx)?, obj.get_y(cx)?)?;
            if jungle_object.is_some() && (nn(&jungle_object)?.get_id(cx)? == obj.get_id(cx)?) {
                if obj.get_id(cx)? == WoodcutJungle::JUNGLE_VINE {
                    player.get_world(cx)?.unregister_game_object(cx, jungle_object)?;
                    player.get_world(cx)?.delayed_spawn_object(
                        cx,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, 5500)? as i32,
                    )?; // 5.5 seconds.
                    if !force {
                        // authentic does not send to quest tab
                        mes(cx, &["You hack your way through the jungle."])?;
                    }
                    delay(cx, 2).await?;
                } else {
                    player.get_world(cx)?.replace_game_object(
                        cx,
                        Some(obj),
                        Some(GameObject::new(
                            cx,
                            obj.get_world(cx)?,
                            obj.get_location(cx)?,
                            WoodcutJungle::JUNGLE_TREE_STUMP,
                            obj.get_direction(cx)?,
                            obj.get_type(cx)?,
                        )?),
                    )?;
                    player.get_world(cx)?.delayed_spawn_object(
                        cx,
                        obj.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, (60 * 1000) as i64)? as i32,
                    )?; // 1 minute.
                }
                if !force {
                    player.inc_exp(cx, skill::woodcutting(cx)?.id(cx)?, 20, true)?;
                }
            }
            if data_conversions::random(cx, 0, 10)? == 8 {
                let log: Item = Item::new(cx, ItemId::LOGS.id())?;
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(log))?;
                player.player_server_message(cx, MessageType::QUEST, Some("You get some wood"))?;
            }
            player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)?)?;
            if player.get_y(cx)? > 871 {
                if obj.get_id(cx)? == WoodcutJungle::JUNGLE_VINE {
                    delay(cx, 6).await?;
                }
                player.message(cx, Some("You manage to hack your way into the Kharazi Jungle."))?;
            }
        } else {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You slip and fail to hit the {}",
                    (if obj.get_id(cx)? == WoodcutJungle::JUNGLE_VINE {
                        "jungle vines".to_string()
                    } else {
                        "tree".to_string()
                    })
                )),
            )?;
        }
        Ok(())
    }
    /// How much of a bonus does the woodcut axe give?
    pub fn calc_axe_bonus(&self, cx: &Cx, axe_id: i32) -> Result<i32> {
        let mut axe_bonus: i32 = 0;
        match ItemId::get_by_id(cx, axe_id)? {
            ItemId::BRONZE_AXE => {
                axe_bonus = 0;
            }
            ItemId::IRON_AXE => {
                axe_bonus = 1;
            }
            ItemId::STEEL_AXE => {
                axe_bonus = 2;
            }
            ItemId::BLACK_AXE => {
                axe_bonus = 3;
            }
            ItemId::MITHRIL_AXE => {
                axe_bonus = 4;
            }
            ItemId::ADAMANTITE_AXE => {
                axe_bonus = 8;
            }
            ItemId::RUNE_AXE => {
                axe_bonus = 16;
            }
            _ => {}
        }
        return Ok(axe_bonus);
    }
    /// Should we get a log from the tree?
    pub fn get_log(&self, cx: &Cx, req_level: i32, woodcut_level: i32, axe_id: i32) -> Result<bool> {
        return Ok(formulae::calc_gathering_successful_legacy(
            cx,
            req_level,
            woodcut_level,
            self.calc_axe_bonus(cx, axe_id)?,
        )?);
    }
}
impl OpBoundTrigger for WoodcutJungle {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(obj.get_id(cx)? == WoodcutJungle::JUNGLE_VINE);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == WoodcutJungle::JUNGLE_VINE {
                self.handle_jungle_woodcut(cx, obj, player).await?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for WoodcutJungle {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array(cx, obj.get_id(cx)?, Some(Arr::of(WoodcutJungle::JUNGLE_TREES)))?
            || (obj.get_id(cx)? == WoodcutJungle::JUNGLE_TREE_STUMP));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(WoodcutJungle::JUNGLE_TREES)))? {
                self.handle_jungle_woodcut(cx, obj, player).await?;
            }
            if obj.get_id(cx)? == WoodcutJungle::JUNGLE_TREE_STUMP {
                player.teleport(cx, obj.get_x(cx)?, obj.get_y(cx)?)?;
            }
            Ok(())
        })
    }
}
impl UseBoundTrigger for WoodcutJungle {
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, item.get_catalog_id(cx)?, Some(formulae::woodcutting_axe_ids(cx)?))?
                && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                    || (!player.get_client_limitations(cx)?.supports_click_woodcut(cx)?))
            {
                if object.get_id(cx)? == WoodcutJungle::JUNGLE_VINE {
                    self.handle_jungle_woodcut(cx, object, player).await?;
                }
            }
            Ok(())
        })
    }
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::woodcutting_axe_ids(cx)?))?
            && (obj.get_id(cx)? == WoodcutJungle::JUNGLE_VINE))
            && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                || (!player.get_client_limitations(cx)?.supports_click_woodcut(cx)?)));
    }
}
impl UseLocTrigger for WoodcutJungle {
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, object: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, item.get_catalog_id(cx)?, Some(formulae::woodcutting_axe_ids(cx)?))?
                && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                    || (!player.get_client_limitations(cx)?.supports_click_woodcut(cx)?))
            {
                if in_array(cx, object.get_id(cx)?, Some(Arr::of(WoodcutJungle::JUNGLE_TREES)))? {
                    self.handle_jungle_woodcut(cx, object, player).await?;
                }
                if object.get_id(cx)? == WoodcutJungle::JUNGLE_TREE_STUMP {
                    player.teleport(cx, object.get_x(cx)?, object.get_y(cx)?)?;
                }
            }
            Ok(())
        })
    }
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((in_array(cx, item.get_catalog_id(cx)?, Some(formulae::woodcutting_axe_ids(cx)?))?
            && (in_array(cx, obj.get_id(cx)?, Some(Arr::of(WoodcutJungle::JUNGLE_TREES)))?
                || (obj.get_id(cx)? == WoodcutJungle::JUNGLE_TREE_STUMP)))
            && (player.get_config(cx)?.gather_tool_on_scenery(cx)?
                || (!player.get_client_limitations(cx)?.supports_click_woodcut(cx)?)));
    }
}
