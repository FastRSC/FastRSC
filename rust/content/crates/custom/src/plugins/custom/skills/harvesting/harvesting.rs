// Translated from fastrsc/content/plugins/custom/skills/harvesting/Harvesting.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::scenery_id::SceneryId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::enchanted_crowns;
use fastrsc_content_api::api::content::skill_capes;
use fastrsc_content_api::api::external::object_harvesting_def::ObjectHarvestingDef;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::time_point::TimePoint;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::starts_with_vowel;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
use fastrsc_content_api::ext::java::util::concurrent::atomic::atomic_integer::AtomicInteger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::a_bone_to_pick::ABoneToPick;

pub struct Harvesting {
    me: Weak<Harvesting>,
    pub items_fruit_tree: Field<Arr<i32>>,
    pub items_reg_palm: Field<Arr<i32>>,
    pub items_other_palm: Field<Arr<i32>>,
    pub items_bush: Field<Arr<i32>>,
    pub items_allotments: Field<Arr<i32>>,
    pub chance_ask_soil: Field<i32>,
    pub chance_ask_watering: Field<i32>,
}
impl Harvesting {
    pub fn new(cx: &Cx) -> Result<Rc<Harvesting>> {
        #[allow(unused_mut)]
        let mut this_items_fruit_tree: Arr<i32> = arr![
            ItemId::LEMON.id(),
            ItemId::LIME.id(),
            ItemId::RED_APPLE.id(),
            ItemId::ORANGE.id(),
            ItemId::GRAPEFRUIT.id(),
        ];
        #[allow(unused_mut)]
        let mut this_items_reg_palm: Arr<i32> = arr![ItemId::BANANA.id(), ItemId::COCONUT.id(),];
        #[allow(unused_mut)]
        let mut this_items_other_palm: Arr<i32> = arr![ItemId::PAPAYA.id(),];
        #[allow(unused_mut)]
        let mut this_items_bush: Arr<i32> = arr![
            ItemId::REDBERRIES.id(),
            ItemId::CADAVABERRIES.id(),
            ItemId::DWELLBERRIES.id(),
            ItemId::JANGERBERRIES.id(),
            ItemId::WHITE_BERRIES.id(),
        ];
        #[allow(unused_mut)]
        let mut this_items_allotments: Arr<i32> = arr![
            ItemId::CABBAGE.id(),
            ItemId::RED_CABBAGE.id(),
            ItemId::WHITE_PUMPKIN.id(),
            ItemId::POTATO.id(),
            ItemId::ONION.id(),
            ItemId::GARLIC.id(),
        ];
        #[allow(unused_mut)]
        let mut this_chance_ask_soil: i32 = 5;
        #[allow(unused_mut)]
        let mut this_chance_ask_watering: i32 = 7;
        Ok(Rc::new_cyclic(|me| Harvesting {
            me: me.clone(),
            items_fruit_tree: Field::new(this_items_fruit_tree),
            items_reg_palm: Field::new(this_items_reg_palm),
            items_other_palm: Field::new(this_items_other_palm),
            items_bush: Field::new(this_items_bush),
            items_allotments: Field::new(this_items_allotments),
            chance_ask_soil: Field::new(this_chance_ask_soil),
            chance_ask_watering: Field::new(this_chance_ask_watering),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Harvesting> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_tool(cx: &Cx, player: Player, obj: GameObject) -> Result<i32> {
        let obj_name: Option<String> = nn(&obj.get_game_object_def(cx)?)?.get_name(cx)?;
        let mut expected_tool: i32 = 0;
        if (fastrsc_java::string::to_lower_case(&nn(&obj_name)?).contains("tree")
            || fastrsc_java::string::to_lower_case(&nn(&obj_name)?).contains("palm"))
            || fastrsc_java::string::to_lower_case(&nn(&obj_name)?).contains("pineapple")
        {
            expected_tool = ItemId::FRUIT_PICKER.id();
        } else {
            expected_tool = ItemId::HAND_SHOVEL.id();
        }
        return Ok(if player.get_carried_items(cx)?.has_catalog_id(cx, expected_tool, Some(false))? {
            expected_tool
        } else {
            ItemId::NOTHING.id()
        });
    }
    pub async fn handle_xmas_harvesting(&self, cx: &Cx, player: Player, object: GameObject) -> Result<()> {
        player.player_server_message(cx, MessageType::QUEST, Some("You attempt to grab a present..."))?;
        delay(cx, 4).await?;
        let present: Item = Item::new(cx, ItemId::PRESENT.id())?;
        if self.get_produce(cx, 1, 99)? {
            //check if the tree still has gifts
            let mut obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                cx,
                object.get_id(cx)?,
                object.get_x(cx)?,
                object.get_y(cx)?,
            )?;
            if obj.is_none() {
                player.player_server_message(cx, MessageType::QUEST, Some("You fail to take from the tree"))?;
                return Ok(());
            } else {
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(present))?;
                player.player_server_message(cx, MessageType::QUEST, Some("You get a nice looking present"))?;
            }
            if data_conversions::random(cx, 1, 1000)? <= 100 {
                obj = nn(&player.get_view_area(cx)?)?.get_game_object(
                    cx,
                    object.get_id(cx)?,
                    object.get_x(cx)?,
                    object.get_y(cx)?,
                )?;
                let depleted_id: i32 = 1239;
                if obj.is_some() && (nn(&obj)?.get_id(cx)? == object.get_id(cx)?) {
                    let new_object: GameObject = GameObject::new(
                        cx,
                        player.get_world(cx)?,
                        object.get_location(cx)?,
                        depleted_id,
                        object.get_direction(cx)?,
                        object.get_type(cx)?,
                    )?;
                    player.get_world(cx)?.replace_game_object(cx, Some(object), Some(new_object))?;
                    player.get_world(cx)?.delayed_spawn_object(
                        cx,
                        nn(&obj)?.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, (300 * 1000) as i64)? as i32,
                    )?;
                }
                return Ok(());
            }
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You fail to take from the tree"))?;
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
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.handle_xmas_harvesting(cx, player, object)).await?;
        }
        Ok(())
    }
    pub async fn handle_clip_harvesting(&self, cx: &Cx, object: GameObject, player: Player, click: i32) -> Result<()> {
        if !self.harvesting_checks(cx, object, player)? {
            return Ok(());
        }
        let obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
            cx,
            object.get_id(cx)?,
            object.get_x(cx)?,
            object.get_y(cx)?,
        )?;
        let obj_name: String =
            fastrsc_java::string::to_lower_case(&nn(&nn(&nn(&obj)?.get_game_object_def(cx)?)?.get_name(cx)?)?);
        let prod_enum: Option<HerbsProduce> = HerbsProduce::find(cx, object.get_id(cx)?)?;
        let req_level: i32 = if prod_enum.is_some() {
            nn(&nn(&prod_enum)?.d(cx)?.produce_table.get())?.get(0)?.get_level(cx)?
        } else {
            1
        };
        if (!obj_name.contains("herb"))
            && (player.get_skills(cx)?.get_level(cx, skill::harvesting(cx)?.id(cx)?)? < req_level)
        {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You need at least level {} harvesting to clip from the {}", req_level, obj_name)),
            )?;
            return Ok(());
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id(cx, ItemId::HERB_CLIPPERS.id(), Some(false))? <= 0
        {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need some {} to clip from this havesting spot",
                    fastrsc_java::string::to_lower_case(
                        &nn(&player
                            .get_world(cx)?
                            .get_server(cx)?
                            .get_entity_handler(cx)?
                            .get_item_def(cx, ItemId::HERB_CLIPPERS.id())?)?
                        .get_name(cx)?
                    )
                )),
            )?;
            return Ok(());
        }
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::harvesting(cx)?.id(cx)?)?;
        }
        startbatch(cx, repeat)?;
        self.batch_clipping(cx, player, object, obj_name.clone(), prod_enum).await?;
        Ok(())
    }
    pub async fn batch_clipping(
        &self,
        cx: &Cx,
        player: Player,
        object: GameObject,
        obj_name: String,
        prod_enum: Option<HerbsProduce>,
    ) -> Result<()> {
        thinkbubble(cx, Some(Item::new(cx, ItemId::HERB_CLIPPERS.id())?))?;
        player.player_server_message(cx, MessageType::QUEST, Some("You attempt to clip from the spot..."))?;
        delay(cx, 4).await?;
        // herb uses herb drop table
        // seaweed 1/4 chance to be edible
        let prod_id: i32 = if !obj_name.contains("herb") {
            if obj_name.contains("sea weed") && (data_conversions::random(cx, 1, 4)? == 1) {
                nn(&nn(&prod_enum)?.d(cx)?.produce_table.get())?.get(1)?.get_item_id(cx)?
            } else {
                nn(&nn(&prod_enum)?.d(cx)?.produce_table.get())?.get(0)?.get_item_id(cx)?
            }
        } else {
            formulae::calculate_herb_drop(cx)?
        };
        let req_level: i32 = nn(&nn(&prod_enum)?.d(cx)?.produce_table.get())?.get(0)?.get_level(cx)?;
        let produce: Item = Item::new(cx, prod_id)?;
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.player_server_message(cx, MessageType::QUEST, Some("You are too tired to get produce"))?;
                return Ok(());
            }
        }
        if (!obj_name.contains("herb"))
            && (player.get_skills(cx)?.get_level(cx, skill::harvesting(cx)?.id(cx)?)? < req_level)
        {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("You need at least level {} harvesting to clip from the {}", req_level, obj_name)),
            )?;
            return Ok(());
        }
        if self.get_produce(
            cx,
            nn(&nn(&prod_enum)?.get(cx, prod_id)?)?.get_level(cx)?,
            player.get_skills(cx)?.get_level(cx, skill::harvesting(cx)?.id(cx)?)?,
        )? {
            //check if the object is still up
            let mut obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                cx,
                object.get_id(cx)?,
                object.get_x(cx)?,
                object.get_y(cx)?,
            )?;
            if obj.is_none() {
                player.player_server_message(cx, MessageType::QUEST, Some("You fail to clip the plant"))?;
                return Ok(());
            } else {
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(produce))?;
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "You get {}",
                        (if obj_name.contains("herb") {
                            "a herb".to_string()
                        } else {
                            format!(
                                "some {}",
                                (if obj_name.contains(" ") {
                                    text::substring_from(&obj_name, text::last_index_of(&obj_name, " ") + 1)?
                                } else {
                                    "produce".to_string()
                                })
                            )
                        })
                    )),
                )?;
                if skill_capes::should_activate(cx, player, ItemId::HARVESTING_CAPE)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@or2@Your Harvesting cape activates, yielding double produce"),
                    )?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(produce))?;
                }
                player.inc_exp(
                    cx,
                    skill::harvesting(cx)?.id(cx)?,
                    nn(&nn(&prod_enum)?.get(cx, prod_id)?)?.get_xp(cx)?,
                    true,
                )?;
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
                            produce.get_catalog_id(cx)?,
                            player.get_x(cx)?,
                            player.get_y(cx)?,
                            1,
                            Some(player),
                        )?,
                        player.get_config(cx)?.game_tick(cx)? * 50,
                    )?;
                    enchanted_crowns::use_charge(cx, player, ItemId::CROWN_OF_THE_ITEMS)?;
                }
            }
            if data_conversions::random(cx, 1, 100)? <= (if !obj_name.contains("herb") { 20 } else { 10 }) {
                obj = nn(&player.get_view_area(cx)?)?.get_game_object(
                    cx,
                    object.get_id(cx)?,
                    object.get_x(cx)?,
                    object.get_y(cx)?,
                )?;
                let dep_id: i32 = 1270;
                if obj.is_some() && (nn(&obj)?.get_id(cx)? == object.get_id(cx)?) {
                    let new_object: GameObject = GameObject::new(
                        cx,
                        player.get_world(cx)?,
                        object.get_location(cx)?,
                        dep_id,
                        object.get_direction(cx)?,
                        object.get_type(cx)?,
                    )?;
                    player.get_world(cx)?.replace_game_object(cx, Some(object), Some(new_object))?;
                    player.get_world(cx)?.delayed_spawn_object(
                        cx,
                        nn(&obj)?.get_loc(cx)?,
                        nn(&config(cx)?)?.scaled_game_ms(cx, (data_conversions::random(cx, 60, 240)? * 1000) as i64)?
                            as i32,
                    )?;
                }
                return Ok(());
            }
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You fail to clip the plant"))?;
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
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_clipping(cx, player, object, obj_name.clone(), prod_enum)).await?;
        }
        Ok(())
    }
    pub async fn handle_harvesting(&self, cx: &Cx, object: GameObject, player: Player, click: i32) -> Result<()> {
        if !self.harvesting_checks(cx, object, player)? {
            player.message(cx, Some("I can't get close enough."))?;
            return Ok(());
        }
        let def: Option<ObjectHarvestingDef> = player
            .get_world(cx)?
            .get_server(cx)?
            .get_entity_handler(cx)?
            .get_object_harvesting_def(cx, object.get_id(cx)?)?;
        let tool_id: i32 = Harvesting::get_tool(cx, player, object)?;
        let mut repeat: i32 = 1;
        if nn(&config(cx)?)?.batch_progression(cx)? {
            repeat = formulae::get_repeat_times(cx, player, skill::harvesting(cx)?.id(cx)?)?;
        }
        startbatch(cx, repeat)?;
        self.batch_harvest(cx, player, tool_id, Some(object), def).await?;
        Ok(())
    }
    pub async fn batch_harvest(
        &self,
        cx: &Cx,
        player: Player,
        tool_id: i32,
        object: Option<GameObject>,
        def: Option<ObjectHarvestingDef>,
    ) -> Result<()> {
        let evt: AtomicInteger = AtomicInteger::new(cx, self.check_care(cx, object, player)?)?;
        if tool_id != ItemId::NOTHING.id() {
            thinkbubble(cx, Some(Item::new(cx, tool_id)?))?;
        }
        player.player_server_message(cx, MessageType::QUEST, Some("You attempt to get some produce..."))?;
        delay(cx, 4).await?;
        // Player is on Death Island
        if (((player.get_config(cx)?.death_island(cx)? && (player.get_x(cx)? > 957)) && (player.get_x(cx)? < 1000))
            && (player.get_y(cx)? > 153))
            && (player.get_y(cx)? < 190)
        {
            action_sender::send_remove_progress_bar(cx, player)?;
            match nn(&object)?.get_id(cx)? {
                1264 => {
                    // Pumpkin
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@whi@Death: Hey, those are my pumpkins!"),
                    )?;
                }
                1266 => {
                    // Onion
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@whi@Death: Hey, those are my onions!"),
                    )?;
                }
                1256 => {
                    // Redberry bush
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@whi@Death: Hey, those are my redberries!"),
                    )?;
                }
                _ => {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("@whi@Death: Hey, that's my produce!"),
                    )?;
                }
            }
            delay(cx, 3).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@whi@Death: Don't you know how rude it is to just harvest someone else's crops?"),
            )?;
            delay(cx, 5).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("@yel@{}: Why are you growing White Pumpkins?", player.get_username(cx)?)),
            )?;
            delay(cx, 3).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!("@yel@{}: The pies won't be orange if you use those.", player.get_username(cx)?)),
            )?;
            delay(cx, 3).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@whi@Death: I can't actually figure out how to grow the orange ones"),
            )?;
            delay(cx, 3).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@whi@Death: But I can get the right colour by dyeing it."),
            )?;
            delay(cx, 3).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "@yel@{}: Please tell me you don't put onions and redberries in your pumpkin pies.",
                    player.get_username(cx)?
                )),
            )?;
            delay(cx, 3).await?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("@whi@Death: Haven't got a complaint yet! You only need a little to dye it."),
            )?;
            return Ok(());
        }
        let produce: Item = Item::new(cx, nn(&def)?.get_prod_id(cx)?)?;
        if nn(&config(cx)?)?.want_fatigue(cx)? {
            if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.player_server_message(cx, MessageType::QUEST, Some("You are too tired to get produce"))?;
                return Ok(());
            }
        }
        if player.get_skills(cx)?.get_level(cx, skill::harvesting(cx)?.id(cx)?)? < nn(&def)?.get_req_level(cx)? {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some(&format!(
                    "You need a harvesting level of {} to get produce from here",
                    nn(&def)?.get_req_level(cx)?
                )),
            )?;
            return Ok(());
        }
        if (tool_id == ItemId::NOTHING.id()) && (data_conversions::random(cx, 0, 1)? == 1) {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You accidentally damage the produce and throw it away"),
            )?;
        } else if evt.get(cx)? == HarvestingEvents::NEGLECTED.get_id() {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("But the spot seems weak, you decide to wait"),
            )?;
        } else if self.get_produce(
            cx,
            nn(&def)?.get_req_level(cx)?,
            player.get_skills(cx)?.get_level(cx, skill::harvesting(cx)?.id(cx)?)?,
        )? {
            //check if the object is still up
            let mut obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                cx,
                nn(&object)?.get_id(cx)?,
                nn(&object)?.get_x(cx)?,
                nn(&object)?.get_y(cx)?,
            )?;
            if obj.is_none() {
                player.player_server_message(cx, MessageType::QUEST, Some("You fail to obtain some usable produce"))?;
                return Ok(());
            } else {
                let item_name: String = fastrsc_java::string::to_lower_case(
                    &nn(&produce.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                );
                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(produce))?;
                // if player did soil (or have an active one) they get small chance for another produce
                if (data_conversions::random(cx, 1, self.chance_ask_soil.get() * 3)? == 1)
                    && (evt.get(cx)? == HarvestingEvents::SOIL.get_id())
                {
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(produce))?;
                }
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some(&format!(
                        "You get {}{}",
                        (if item_name.ends_with("s") {
                            "some ".to_string()
                        } else {
                            if starts_with_vowel(cx, &item_name)? { "an ".to_string() } else { "a ".to_string() }
                        }),
                        item_name
                    )),
                )?;
                if skill_capes::should_activate(cx, player, ItemId::HARVESTING_CAPE)? {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some(&format!("@or2@Your Harvesting cape activates, yielding a second {}", item_name)),
                    )?;
                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(produce))?;
                }
                player.inc_exp(cx, skill::harvesting(cx)?.id(cx)?, nn(&def)?.get_exp(cx)?, true)?;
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
                            produce.get_catalog_id(cx)?,
                            player.get_x(cx)?,
                            player.get_y(cx)?,
                            1,
                            Some(player),
                        )?,
                        player.get_config(cx)?.game_tick(cx)? * 50,
                    )?;
                    enchanted_crowns::use_charge(cx, player, ItemId::CROWN_OF_THE_ITEMS)?;
                }
            }
            if data_conversions::random(cx, 1, 100)? <= nn(&def)?.get_exhaust(cx)? {
                obj = nn(&player.get_view_area(cx)?)?.get_game_object(
                    cx,
                    nn(&object)?.get_id(cx)?,
                    nn(&object)?.get_x(cx)?,
                    nn(&object)?.get_y(cx)?,
                )?;
                let mut dep_id: i32 = 1270;
                let prod_id: i32 = nn(&def)?.get_prod_id(cx)?;
                if data_conversions::in_array(cx, Some(self.items_fruit_tree.get()), prod_id)? {
                    dep_id = 1252; //exhausted tree
                } else if data_conversions::in_array(cx, Some(self.items_reg_palm.get()), prod_id)? {
                    dep_id = 1253; //exhausted palm
                } else if data_conversions::in_array(cx, Some(self.items_other_palm.get()), prod_id)? {
                    dep_id = 1254; //exhausted palm2
                } else if prod_id == ItemId::FRESH_PINEAPPLE.id() {
                    dep_id = 1255; //exhausted pineapple
                } else if data_conversions::in_array(cx, Some(self.items_bush.get()), prod_id)? {
                    dep_id = 1261; //depleted bush
                } else if prod_id == ItemId::TOMATO.id() {
                    dep_id = 1271; //depleted tomato
                } else if prod_id == ItemId::CORN.id() {
                    dep_id = 1272; //depleted corn
                } else if prod_id == ItemId::DRAGONFRUIT.id() {
                    dep_id = 1294; //depleted dragonfruit
                }
                if obj.is_some() && (nn(&obj)?.get_id(cx)? == nn(&object)?.get_id(cx)?) {
                    // if player did water (or have an active one) they get small chance not to deplete node
                    if (data_conversions::random(cx, 1, self.chance_ask_watering.get() * 3)? == 1)
                        && (evt.get(cx)? == HarvestingEvents::WATER.get_id())
                    {
                    } else if nn(&def)?.get_respawn_time(cx)? > 0 {
                        let new_object: GameObject = GameObject::new(
                            cx,
                            player.get_world(cx)?,
                            nn(&object)?.get_location(cx)?,
                            dep_id,
                            nn(&object)?.get_direction(cx)?,
                            nn(&object)?.get_type(cx)?,
                        )?;
                        player.get_world(cx)?.replace_game_object(cx, object, Some(new_object))?;
                        player.get_world(cx)?.delayed_spawn_object(
                            cx,
                            nn(&obj)?.get_loc(cx)?,
                            nn(&config(cx)?)?.scaled_game_ms(cx, (nn(&def)?.get_respawn_time(cx)? as i64) * 1000_i64)?
                                as i32,
                        )?;
                    }
                }
                return Ok(());
            }
        } else {
            player.player_server_message(cx, MessageType::QUEST, Some("You fail to obtain some usable produce"))?;
            if !isbatchcomplete(cx)? {
                let check_obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                    cx,
                    nn(&object)?.get_id(cx)?,
                    nn(&object)?.get_x(cx)?,
                    nn(&object)?.get_y(cx)?,
                )?;
                if check_obj.is_none() {
                    return Ok(());
                }
            }
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            let mut obj: Option<GameObject> = nn(&player.get_view_area(cx)?)?.get_game_object(
                cx,
                nn(&object)?.get_id(cx)?,
                nn(&object)?.get_x(cx)?,
                nn(&object)?.get_y(cx)?,
            )?;
            Box::pin(self.batch_harvest(cx, player, tool_id, obj, def)).await?;
        }
        Ok(())
    }
    pub fn harvesting_checks(&self, cx: &Cx, obj: GameObject, player: Player) -> Result<bool> {
        let can_reach: bool = player.within_range(cx, obj, 1)?;
        return Ok(can_reach);
    }
    pub fn check_care(&self, cx: &Cx, obj: Option<GameObject>, player: Player) -> Result<i32> {
        let timestamp: i64 = player.get_world(cx)?.game_time(cx)? + ((3 * 60000) as i64);
        if data_conversions::random(cx, 1, self.chance_ask_watering.get())? == 1 {
            if player.get_attribute::<Obj>(cx, "watered", None)?.is_none()
                || self.expired_action(cx, obj, player, "watered".to_string())?
            {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WATERING_CAN.id(), Some(false))? {
                    return Ok(HarvestingEvents::NEGLECTED.get_id());
                }
                player.player_server_message(cx, MessageType::QUEST, Some("You water the harvesting spot"))?;
                player.set_attribute(
                    cx,
                    "watered",
                    Obj::from(TimePoint::new(cx, nn(&obj)?.get_x(cx)?, nn(&obj)?.get_y(cx)?, timestamp)?),
                )?;
                self.update_uses_watering_can(cx, player)?;
            }
            return Ok(HarvestingEvents::WATER.get_id());
        } else if data_conversions::random(cx, 1, self.chance_ask_soil.get())? == 1 {
            if player.get_attribute::<Obj>(cx, "soiled", None)?.is_none()
                || self.expired_action(cx, obj, player, "soiled".to_string())?
            {
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SOIL.id(), Some(false))? {
                    return Ok(HarvestingEvents::NEGLECTED.get_id());
                }
                player.player_server_message(cx, MessageType::QUEST, Some("You add soil to the spot"))?;
                player.set_attribute(
                    cx,
                    "soiled",
                    Obj::from(TimePoint::new(cx, nn(&obj)?.get_x(cx)?, nn(&obj)?.get_y(cx)?, timestamp)?),
                )?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SOIL.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BUCKET.id())?))?;
            }
            return Ok(HarvestingEvents::SOIL.get_id());
        }
        return Ok(HarvestingEvents::NONE.get_id());
    }
    pub fn update_uses_watering_can(&self, cx: &Cx, player: Player) -> Result<()> {
        if !player.get_cache(cx)?.has_key(cx, Some("uses_wcan"))? {
            player.get_cache(cx)?.set(cx, "uses_wcan", 1)?;
        } else {
            let uses: i32 = player.get_cache(cx)?.get_int(cx, "uses_wcan")?;
            if uses >= 4 {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WATERING_CAN.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::EMPTY_WATERING_CAN.id())?))?;
                player.get_cache(cx)?.remove(cx, Some("uses_wcan"))?;
            } else {
                player.get_cache(cx)?.put(cx, "uses_wcan", Obj::from(uses + 1))?;
            }
        }
        Ok(())
    }
    pub fn expired_action(&self, cx: &Cx, obj: Option<GameObject>, player: Player, key: String) -> Result<bool> {
        let test_obj: Option<Obj> = player.get_attribute_str::<_>(cx, &key)?;
        if !(test_obj.as_ref().is_some_and(|x| cx.instance_of::<TimePoint>(x.clone()))) {
            return Ok(true);
        } else {
            let tp: Option<TimePoint> = match test_obj.clone() {
                Some(x) => Some(cx.cast::<TimePoint>(x)?),
                None => None,
            };
            //expired or from distinct place
            return Ok(((player.get_world(cx)?.game_time(cx)? - nn(&tp)?.get_timestamp(cx)?) > 0)
                || (!nn(&nn(&obj)?.get_location(cx)?)?.equals(cx, Obj::from(nn(&tp)?.get_location(cx)?))?));
        }
    }
    pub fn get_produce(&self, cx: &Cx, req_level: i32, harvesting_level: i32) -> Result<bool> {
        return Ok(formulae::calc_gathering_successful_legacy(cx, req_level, harvesting_level, 0)?);
    }
}
impl OpLocTrigger for Harvesting {
    fn on_op_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        object: GameObject,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // Harvest of Xmas Tree
            if object.get_id(cx)? == 1238 {
                startbatch(cx, 10)?;
                self.handle_xmas_harvesting(cx, player, object).await?;
            } else if object.get_id(cx)? == SceneryId::PUMPKIN.id() {
                if ABoneToPick::get_stage(cx, player)? != ABoneToPick::COMPLETED {
                    if !nn(&config(cx)?)?.a_bone_to_pick(cx)? {
                        mes(cx, &["These aren't yours; you should probably leave them be"])?;
                    } else {
                        ABoneToPick::pumpkin_patch_dialogue(cx, player).await?;
                    }
                } else {
                    self.handle_harvesting(cx, object, player, player.click(cx)?).await?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "clip") {
                self.handle_clip_harvesting(cx, object, player, player.click(cx)?).await?;
            } else {
                self.handle_harvesting(cx, object, player, player.click(cx)?).await?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((fastrsc_java::string::equals_ignore_case(&command, "harvest")
            || fastrsc_java::string::equals_ignore_case(&command, "clip"))
            || ((command == "collect") && (obj.get_id(cx)? == 1238)));
    }
}
java_enum!(HarvestingEvents { NEGLECTED, NONE, WATER, SOIL });
impl HarvestingEvents {
    pub const fn id(self) -> i32 {
        match self {
            HarvestingEvents::NEGLECTED => -1,
            HarvestingEvents::NONE => 0,
            HarvestingEvents::WATER => 1,
            HarvestingEvents::SOIL => 2,
        }
    }
    pub const fn get_id(self) -> i32 {
        self.id()
    }
}
pub struct ItemLevelXPTrio {
    me: Weak<ItemLevelXPTrio>,
    pub item_id: Field<i32>,
    pub level: Field<i32>,
    pub xp: Field<i32>,
}
impl ItemLevelXPTrio {
    pub fn new(cx: &Cx, item_id: i32, level: i32, xp: i32) -> Result<Rc<ItemLevelXPTrio>> {
        #[allow(unused_mut)]
        let mut this_item_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_level: i32 = 0;
        #[allow(unused_mut)]
        let mut this_xp: i32 = 0;
        this_item_id = item_id;
        this_level = level;
        this_xp = xp;
        Ok(Rc::new_cyclic(|me| ItemLevelXPTrio {
            me: me.clone(),
            item_id: Field::new(this_item_id),
            level: Field::new(this_level),
            xp: Field::new(this_xp),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ItemLevelXPTrio> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_item_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.item_id.get());
    }
    pub fn get_level(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.level.get());
    }
    pub fn get_xp(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.xp.get());
    }
}
java_enum!(HerbsProduce { HERB, SEAWEED, LIMPWURTROOT, SNAPEGRASS });
/// The fields of a constant of `HerbsProduce`.
pub struct HerbsProduceData {
    pub obj_id: Field<i32>,
    pub produce_table: Field<Option<List<Rc<ItemLevelXPTrio>>>>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct HerbsProduceConstants(Vec<Rc<HerbsProduceData>>);
impl Statics for HerbsProduceConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(HerbsProduceConstants(vec![
            HerbsProduce::make(
                cx,
                1274,
                arr![
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_GUAM_LEAF.id(), 9, 50)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_MARRENTILL.id(), 14, 60)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_TARROMIN.id(), 19, 72)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_HARRALANDER.id(), 26, 96)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_RANARR_WEED.id(), 32, 122)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_IRIT_LEAF.id(), 44, 194)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_AVANTOE.id(), 50, 246)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_KWUARM.id(), 56, 312)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_CADANTINE.id(), 67, 480)?,
                    ItemLevelXPTrio::new(cx, ItemId::UNIDENTIFIED_DWARF_WEED.id(), 79, 768)?,
                ],
            )?,
            HerbsProduce::make(
                cx,
                1280,
                arr![
                    ItemLevelXPTrio::new(cx, ItemId::SEAWEED.id(), 23, 84)?,
                    ItemLevelXPTrio::new(cx, ItemId::EDIBLE_SEAWEED.id(), 23, 84)?,
                ],
            )?,
            HerbsProduce::make(cx, 1281, arr![ItemLevelXPTrio::new(cx, ItemId::LIMPWURT_ROOT.id(), 42, 144)?,])?,
            HerbsProduce::make(cx, 1273, arr![ItemLevelXPTrio::new(cx, ItemId::SNAPE_GRASS.id(), 61, 328)?,])?,
        ]))
    }
}
impl HerbsProduce {
    fn make(cx: &Cx, obj_id: i32, produce: Arr<Rc<ItemLevelXPTrio>>) -> Result<Rc<HerbsProduceData>> {
        #[allow(unused_mut)]
        let mut this_obj_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_produce_table: Option<List<Rc<ItemLevelXPTrio>>> = None;
        this_obj_id = obj_id;
        this_produce_table = Some(List::new());
        nn(&this_produce_table)?.add_all(&produce.as_list());
        Ok(Rc::new(HerbsProduceData { obj_id: Field::new(this_obj_id), produce_table: Field::new(this_produce_table) }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<HerbsProduceData>> {
        Ok(cx.statics::<HerbsProduceConstants>()?.0[self as usize].clone())
    }
    pub fn find(cx: &Cx, obj_id: i32) -> Result<Option<HerbsProduce>> {
        for h in HerbsProduce::values().to_vec() {
            if h.d(cx)?.obj_id.get() == obj_id {
                return Ok(Some(h));
            }
        }
        return Ok(None);
    }
    pub fn get(self, cx: &Cx, item_id: i32) -> Result<Option<Rc<ItemLevelXPTrio>>> {
        for i in nn(&self.d(cx)?.produce_table.get())?.to_vec() {
            if i.item_id.get() == item_id {
                return Ok(Some(i.clone()));
            }
        }
        return Ok(None);
    }
}
